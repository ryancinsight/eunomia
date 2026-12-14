//! The real `n`th root behind [`FloatElement::nth_root`](super::FloatElement::nth_root).
//!
//! # Why `pow(|x|, 1/n)` is not enough
//!
//! The exponent is rounded before the power: `fl(1/n) = (1 + δ)/n` with `|δ| ≤ u`, the unit
//! roundoff, so `pow(x, fl(1/n)) = r^(1+δ) = r·e^(δ·ln r)` for the exact root `r`. The
//! relative error `δ·ln r` grows with the magnitude of the root, on top of the power's own
//! (at most one ulp): 118 ulp for the binary64 root `r = 2^340` (#282).
//!
//! # Binary64: one Newton step on a double-word residual
//!
//! For `n ≥ 4` and a positive finite `x`, the estimate `y = pow(x, fl(1/n)) = r(1 + ε)` has
//! `|ε| ≤ (|ln r| + 2)·u` with `u = 2^-53`, and `|ln r| = |ln x|/n ≤ 745/n`. The step
//! `y' = y + y·ρ/n` with `ρ = x/yⁿ − 1` leaves `y'/r − 1 = (n − 1)ε²/2 + O(n²ε³)`, at most
//! `ε·(nε)/2 ≤ (745/n + 2)(745 + 2n)·u²/2 < 2^-72` for every `4 ≤ n < 2^32`.
//!
//! The residual must not reintroduce what the step removes: `ρ` is about `−nε`, so `yⁿ` is
//! formed as a double word `(hi + lo)·2^e`. The significand of `y`, in `[1, 2)`, is raised by
//! the squaring schedule of [`nth_power`](super::power::nth_power); each double-word product
//! (Dekker's exact product of the high words plus the two cross terms) errs by at most `8u²`
//! relative and is renormalized into `[1, 2]` by an exact halving, so the power is
//! `yⁿ(1 + η)` with `|η| ≤ (1 + 8u²)^(n−1) − 1 < 2^-70`. The exponent is carried in an `i64`,
//! so neither `yⁿ` nor any partial product leaves the range of binary64. With `x` aligned to the
//! binade of `hi`, `x − hi` is exact (Sterbenz), and `ρ` follows to within `3u·|ρ| + 1.01·|η|`.
//! Divided by `n`, that perturbs the step by at most `y·(3u·|ε|·1.01 + 1.01·|η|/n)`, below
//! `2^-95·y` since `|ε| ≤ 190u` and `|η|/n ≤ 8u²`.
//!
//! The sum `y + y·ρ/n` is therefore within `2^-71` of `r` relatively, and its rounding gives a
//! result within `1/2 + 2^-18` ulp of `r`: faithfully rounded, and exact whenever `r` is
//! representable. Every operand of the step lies in a fixed range (`y` and `r` are normal, as
//! `2^-269 < r < 2^256`), so no scaling is needed at either end of the range or for subnormal
//! `x`.
//!
//! # Narrower formats: the binary64 estimate alone
//!
//! A format no wider than binary32 has `x` in `[2^-149, 2^128)`, so `|ln r| < 26` for `n ≥ 4`
//! and the binary64 estimate is within `28·2^-53 < 2^-48` of `r`. One rounding to at most 24
//! bits then lands within `1/2 + 2^-24` ulp, faithful and exact on representable roots, without
//! the correction.

use super::power::square_and_multiply;

/// Real `n`th root of `x` in binary64, with the contract of
/// [`FloatElement::nth_root`](super::FloatElement::nth_root).
///
/// `REFINE` applies the Newton correction that makes the binary64 result faithful; without it,
/// the result is the estimate, accurate enough for formats of at most 24 significand bits whose
/// range is within binary32's (see the module documentation).
#[inline]
pub(crate) fn nth_root<const REFINE: bool>(x: f64, n: u32) -> f64 {
    if n == 0 {
        return f64::NAN;
    }
    if x.is_nan() {
        return x + x;
    }
    let even = n.is_multiple_of(2);
    if x == 0.0 {
        // `-0` has the even root `+0` and keeps its sign for an odd one.
        return if even { 0.0 } else { x };
    }
    if even && x < 0.0 {
        return f64::NAN;
    }
    if n == 1 || x.is_infinite() {
        return x;
    }
    match n {
        2 => libm::sqrt(x),
        3 => libm::cbrt(x),
        _ => {
            let magnitude = libm::fabs(x);
            let estimate = libm::pow(magnitude, 1.0 / f64::from(n));
            let root = if REFINE {
                refine(magnitude, n, estimate)
            } else {
                estimate
            };
            libm::copysign(root, x)
        }
    }
}

/// One Newton step from `estimate` toward the `n`th root of the positive finite `magnitude`,
/// for `n ≥ 4`.
#[inline]
fn refine(magnitude: f64, n: u32, estimate: f64) -> f64 {
    let (estimate_significand, estimate_exponent) = significand_exponent(estimate);
    let power = square_and_multiply(
        DoubleWord::exact(estimate_significand),
        n,
        DoubleWord::exact(1.0),
        DoubleWord::multiply,
    );
    let power_exponent = i64::from(estimate_exponent) * i64::from(n) + power.exponent;
    let (significand, exponent) = significand_exponent(magnitude);
    // `x / yⁿ` is within a hair of one, so the two binades differ by at most one.
    let aligned = match i64::from(exponent) - power_exponent {
        -1 => 0.5 * significand,
        0 => significand,
        1 => 2.0 * significand,
        // Unreachable for an estimate within a factor `2^(1/n)` of the root; keep it.
        _ => return estimate,
    };
    // `aligned` and `hi` are within a factor of two: the difference is exact.
    let residual = ((aligned - power.hi) - power.lo) / power.hi;
    estimate + estimate * (residual / f64::from(n))
}

/// `(m, e)` with `value = m·2^e` and `m` in `[1, 2)`, exactly, for a positive finite `value`.
#[inline(always)]
fn significand_exponent(value: f64) -> (f64, i32) {
    let (fraction, exponent) = libm::frexp(value);
    (2.0 * fraction, exponent - 1)
}

/// `(hi + lo)·2^exponent`, with `hi` in `[1, 2]` and `|lo| ≤ ulp(hi)/2`.
#[derive(Clone, Copy)]
struct DoubleWord {
    hi: f64,
    lo: f64,
    exponent: i64,
}

impl DoubleWord {
    #[inline(always)]
    const fn exact(significand: f64) -> Self {
        Self {
            hi: significand,
            lo: 0.0,
            exponent: 0,
        }
    }

    /// The product within `8u²` relative, renormalized by an exact halving.
    #[inline(always)]
    fn multiply(self, other: Self) -> Self {
        let (product, error) = two_product(self.hi, other.hi);
        let error = error + (self.hi * other.lo + self.lo * other.hi);
        // Fast two-sum: `|error| ≤ 3u·|product|`.
        let hi = product + error;
        let lo = error - (hi - product);
        let exponent = self.exponent + other.exponent;
        if hi >= 2.0 {
            Self {
                hi: 0.5 * hi,
                lo: 0.5 * lo,
                exponent: exponent + 1,
            }
        } else {
            Self { hi, lo, exponent }
        }
    }
}

/// Dekker's product: `a·b = product + error` exactly, for `a` and `b` far inside the range.
#[inline(always)]
fn two_product(a: f64, b: f64) -> (f64, f64) {
    let product = a * b;
    let (a_hi, a_lo) = split(a);
    let (b_hi, b_lo) = split(b);
    let error = (((a_hi * b_hi - product) + a_hi * b_lo) + a_lo * b_hi) + a_lo * b_lo;
    (product, error)
}

/// Veltkamp's split of `a` into two halves of at most 26 significant bits each.
#[inline(always)]
fn split(a: f64) -> (f64, f64) {
    const SPLITTER: f64 = 134_217_729.0; // 2^27 + 1
    let scaled = SPLITTER * a;
    let hi = scaled - (scaled - a);
    (hi, a - hi)
}
