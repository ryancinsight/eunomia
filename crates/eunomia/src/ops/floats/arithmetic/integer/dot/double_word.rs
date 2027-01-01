//! One exact integer total for a two-word result. The narrow window and
//! the full spill both retain all digits until the correction is rounded.
use super::{dot_digits, dot_pieces, fields, window_digits, Accumulator, Class, Term, UNPLACED};
use crate::convert::Ieee;
use crate::ops::eft::DoubleWord as Dw;

const DIGITS: usize = dot_digits(11, 52);
const PIECES: usize = dot_pieces(52);
const WINDOW: usize = window_digits(DIGITS, PIECES);

/// Classify a logical operand before expanding it. In particular, infinity
/// times (1,+0) must not manufacture an invalid infinity times zero.
/// For raw cancelling words the exact zero is positive. For two zero
/// words the head carries the sign, as in Dw::from_f64(-0.0).
fn classify(x: Dw) -> (bool, Class) {
    if !x.hi.is_finite() || !x.lo.is_finite() {
        let value = x.hi + x.lo;
        return (
            value.is_sign_negative(),
            if value.is_nan() {
                Class::Nan
            } else {
                Class::Infinity
            },
        );
    }
    if x.hi == -x.lo {
        return (x.hi == 0.0 && x.hi.is_sign_negative(), Class::Zero);
    }
    let dominant = if x.hi.abs() >= x.lo.abs() { x.hi } else { x.lo };
    (dominant.is_sign_negative(), Class::Finite)
}

#[inline]
fn piece(a: Dw, b: Dw, part: usize) -> Term {
    if !a.hi.is_finite()
        || !a.lo.is_finite()
        || !b.hi.is_finite()
        || !b.lo.is_finite()
        || a.hi == -a.lo
        || b.hi == -b.lo
    {
        let (x, left) = classify(a);
        let (y, right) = classify(b);
        // Repeat the logical sign on all four zero pieces. Special flags
        // are idempotent and no finite nonzero term enters this branch.
        let negative = x ^ y;
        if matches!(left, Class::Zero | Class::Finite)
            && matches!(right, Class::Zero | Class::Finite)
        {
            return Term::Finite {
                negative,
                magnitude: 0,
                offset: 0,
            };
        }
        return Term::Special {
            negative,
            left,
            right,
        };
    }
    let x = fields::<11, 52>([a.hi, a.lo][part >> 1].to_bits());
    let y = fields::<11, 52>([b.hi, b.lo][part & 1].to_bits());
    Term::Finite {
        negative: x.negative ^ y.negative,
        offset: x.exponent.max(1) + y.exponent.max(1) - 2,
        magnitude: u128::from(x.significand) * u128::from(y.significand),
    }
}

impl<const N: usize> Accumulator<N> {
    fn pair(&mut self, negative_zero: bool) -> Dw {
        let bits = self.finish::<Ieee, 11, 52>(negative_zero);
        let hi = f64::from_bits(bits);
        if !hi.is_finite() || hi == 0.0 {
            return Dw::from_f64(hi);
        }
        // finish leaves |total| in the positive bank. Subtract |hi| in
        // units of 2^-2148. Even if cancellation put the nominal quantum
        // below the window, the corresponding significand bits are zero:
        // |total|, and hence its rounded head, are multiples of the base.
        let head = fields::<11, 52>(bits);
        let offset = 1074 + head.exponent.max(1) as usize - 1;
        let digit = offset / 32;
        let shifted = u128::from(head.significand) << (offset % 32);
        for i in 0..3 {
            let limb = (shifted >> (32 * i)) as u32;
            if limb != 0 {
                // At most 4 * isize::MAX / 16 pieces. The three carry
                // digits above the highest product include any round-up.
                let k = digit + i - self.base;
                self.banks[1][k] = i64::from(limb);
                self.low = self.low.min(k);
                self.high = self.high.max(k + 1);
            }
        }
        let residual = f64::from_bits(self.finish::<Ieee, 11, 52>(false));
        let lo = if residual == 0.0 {
            0.0
        } else if head.negative {
            -residual
        } else {
            residual
        };
        Dw::from_raw(hi, lo)
    }
}

/// Expand each product into its four dyadic pieces. A sum is a dot
/// with implicit ones. Slice length is bounded by `isize::MAX` / 16.
#[inline(never)]
pub(crate) fn double_word_total(left: &[Dw], right: Option<&[Dw]>) -> Dw {
    let count = 4 * left.len();
    let term = |i: usize| {
        let j = i / 4;
        piece(left[j], right.map_or(Dw::from_f64(1.0), |r| r[j]), i % 4)
    };
    let mut all_negative = count != 0;
    let mut narrow = Accumulator::<WINDOW>::new(UNPLACED);
    let stop = narrow.run::<PIECES, DIGITS>(0, count, &term, &mut all_negative);
    if stop == count {
        return narrow.pair(all_negative);
    }
    let mut full = narrow.spill::<DIGITS>();
    let end = full.run::<PIECES, DIGITS>(stop, count, &term, &mut all_negative);
    debug_assert_eq!(end, count);
    full.pair(all_negative)
}
