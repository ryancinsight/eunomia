//! Certified fast paths for fused operations on two-word operands.
use super::{DoubleWord, NumericElement};

/// Certify an exactly representable two-word result for promoted inputs.
/// Nonzero factors in [2^-450, 2^450] have products on the 2^-1004
/// lattice and below 2^901. Even Dekker's split intermediates are safe.
/// Require each correction addition to be exact. Then the last `TwoSum`
/// rounds the exact total and supplies its exact residual. A zero head
/// delegates logical signed-zero handling to the accumulator.
#[inline]
pub(super) fn exact_short(
    [a, c]: [DoubleWord; 2],
    [b, d]: [DoubleWord; 2],
    e: DoubleWord,
) -> Option<DoubleWord> {
    if ![a, b, c, d, e].iter().all(|x| x.lo == 0.0) {
        return None;
    }
    promoted(a.hi, b.hi, c.hi, d.hi, e.hi)
}

#[inline]
fn promoted(a: f64, b: f64, c: f64, d: f64, e: f64) -> Option<DoubleWord> {
    use crate::ops::eft::{two_prod, two_sum};
    if ![a, b, c, d, e].into_iter().all(bounded) {
        return None;
    }
    let (p, r) = two_prod(a, b);
    let (q, s) = two_prod(c, d);
    let (h, t) = two_sum(p, q);
    let (head, u) = two_sum(h, e);
    let (v, x) = two_sum(r, s);
    let (w, y) = two_sum(t, u);
    let (tail, z) = two_sum(v, w);
    if x != 0.0 || y != 0.0 || z != 0.0 {
        return None;
    }
    split(head, tail)
}

#[inline]
fn bounded(x: f64) -> bool {
    const MIN: f64 = f64::from_bits((1023 - 450) << 52);
    const MAX: f64 = f64::from_bits((1023 + 450) << 52);
    x == 0.0 || (MIN..=MAX).contains(&x.abs())
}

/// Try to collapse the four dyadic product groups exactly. This also
/// covers ordinary interpolation with nonzero correction words. A lost
/// correction in any group makes the whole certificate fail.
#[inline]
fn exact_groups(
    a: DoubleWord,
    b: DoubleWord,
    c: DoubleWord,
    d: DoubleWord,
    e: DoubleWord,
) -> Option<DoubleWord> {
    use crate::ops::eft::{two_prod, two_sum};
    if ![a, b, c, d, e]
        .iter()
        .all(|x| bounded(x.hi) && bounded(x.lo))
    {
        return None;
    }
    let exact_add = |x, y| {
        let (v, r) = two_sum(x, y);
        (r == 0.0).then_some(v)
    };
    let group = |x, y, z, w| {
        let (p, r) = two_prod(x, y);
        let (q, s) = two_prod(z, w);
        let (sum, t) = two_sum(p, q);
        let tail = exact_add(exact_add(r, s)?, t)?;
        exact_add(sum, tail)
    };
    let high = group(a.hi, b.hi, c.hi, d.hi)?;
    let low = group(a.lo, b.lo, c.lo, d.lo)?;
    let left = group(a.hi, b.lo, c.hi, d.lo)?;
    let right = group(a.lo, b.hi, c.lo, d.hi)?;
    let (h, r) = two_sum(high, e.hi);
    let tail = exact_add(
        exact_add(left, right)?,
        exact_add(low, exact_add(e.lo, r)?)?,
    )?;
    split(h, tail)
}

#[inline]
fn split(head: f64, tail: f64) -> Option<DoubleWord> {
    let (hi, lo) = crate::ops::eft::two_sum(head, tail);
    (hi != 0.0).then(|| DoubleWord::from_raw(hi, if lo == 0.0 { 0.0 } else { lo }))
}

/// Exact reductions for opposite products and common-weight interpolation.
/// Sign-sensitive exact zeros and special operands go to the accumulator.
#[inline]
pub(super) fn reduce_pair(
    [a, c]: [DoubleWord; 2],
    [b, d]: [DoubleWord; 2],
    e: DoubleWord,
) -> Option<DoubleWord> {
    if a.hi == -c.hi && b.hi == d.hi {
        // Opposite finite products cancel even outside binary64 range.
        if a.lo == -c.lo
            && b.lo == d.lo
            && a.is_finite()
            && b.is_finite()
            && e.is_finite()
            && e.hi != -e.lo
        {
            let pair = DoubleWord::from_sum(e.hi, e.lo);
            return Some(if !pair.hi.is_finite() || pair.lo == 0.0 {
                DoubleWord::from_f64(pair.hi)
            } else {
                pair
            });
        }
        // (h+x)(k+y) - (h-x)(k-y) = 2hy + 2xk.
        // Doubling finite tails is exact unless it overflows, which
        // the bounded product certificate rejects.
        if a.lo == c.lo && b.lo == -d.lo && e.lo == 0.0 {
            return promoted(a.hi, 2.0 * b.lo, 2.0 * a.lo, b.hi, e.hi);
        }
    }
    if [a, b, c, d, e].iter().all(|x| x.lo == 0.0) {
        if b == d {
            return tiny_weighted(a.hi, c.hi, b.hi, e.hi);
        }
        // Normal factors with equal exponent sums may cancel even
        // when their rounded products would both be infinite.
        if e.hi.is_finite() && e.hi != 0.0 && [a, b, c, d].iter().all(|x| x.hi.is_normal()) {
            let parts = |x: DoubleWord, y: DoubleWord| {
                let sig = |v: f64| u128::from((v.to_bits() & ((1 << 52) - 1)) | (1 << 52));
                (
                    (x.hi.abs().to_bits() >> 52) + (y.hi.abs().to_bits() >> 52),
                    sig(x.hi) * sig(y.hi),
                )
            };
            if (a.hi.to_bits() ^ b.hi.to_bits() ^ c.hi.to_bits() ^ d.hi.to_bits()) >> 63 != 0
                && parts(a, b) == parts(c, d)
            {
                return Some(DoubleWord::from_f64(e.hi));
            }
        }
        return None;
    }
    exact_groups(a, b, c, d, e)
}

/// For inputs up to the first normal binade, bits are integer ticks
/// of 2^-1074. A shared weight in [2^-16, 1) has at most 68 fractional
/// bits, so the exact numerator fits in 124 signed bits. Only return
/// a result when one binary64 word suffices, including the zero sign.
#[inline]
fn tiny_weighted(a: f64, c: f64, w: f64, e: f64) -> Option<DoubleWord> {
    const LIMIT: u64 = 1 << 53;
    if !(1.0 / 65536.0..1.0).contains(&w) || [a, c, e].iter().any(|x| x.abs().to_bits() >= LIMIT) {
        return None;
    }
    let ticks = |x: f64| {
        let n = i128::from(x.abs().to_bits());
        if x.is_sign_negative() {
            -n
        } else {
            n
        }
    };
    let bits = w.to_bits();
    let shift = 1075 - (bits >> 52);
    let sig = i128::from((bits & ((1 << 52) - 1)) | (1 << 52));
    let total = (ticks(a) + ticks(c)) * sig + (ticks(e) << shift);
    if total == 0 {
        return None;
    }
    let n = total.unsigned_abs();
    let q = n >> shift;
    let half = 1_u128 << (shift - 1);
    let rem = n & ((half << 1) - 1);
    let rounded = q + u128::from(rem > half || (rem == half && q & 1 != 0));
    if rounded >= u128::from(LIMIT) {
        return None;
    }
    let sign = u64::from(total < 0) << 63;
    Some(DoubleWord::from_f64(f64::from_bits(sign | rounded as u64)))
}
