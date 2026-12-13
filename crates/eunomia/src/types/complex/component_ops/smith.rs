//! Smith's scaled ratio method and the historical naive formula it falls
//! back to for nonfinite operands and zero divisors.

use core::ops::Neg;

use crate::NumericElement;

use super::super::Complex;

/// Smith's ratio method unless an operand is non-finite or the denominator is
/// zero, in which case the naive formula preserves the historical classes.
#[inline]
pub(super) fn quotient_or_naive<T, F, G>(
    num: Complex<T>,
    den: Complex<T>,
    ilogb: F,
    scalbn: G,
) -> Complex<T>
where
    T: NumericElement + Neg<Output = T>,
    F: Fn(T) -> i32,
    G: Fn(T, i32) -> T,
{
    if !num.re.is_finite() || !num.im.is_finite() || !den.re.is_finite() || !den.im.is_finite() {
        return naive_quotient(num, den);
    }
    if den.re == T::ZERO && den.im == T::ZERO {
        return naive_quotient(num, den);
    }
    smith(num, den, ilogb, scalbn)
}

/// The historical quotient formula, kept for the non-finite and zero-divisor
/// classes.
#[inline]
fn naive_quotient<T: NumericElement>(num: Complex<T>, den: Complex<T>) -> Complex<T> {
    let denom = den.re * den.re + den.im * den.im;
    Complex::new(
        (num.re * den.re + num.im * den.im) / denom,
        (num.im * den.re - num.re * den.im) / denom,
    )
}

/// Smith's ratio method over pre-checked finite operands with a nonzero
/// denominator. Each side is scaled by its own binary exponent
/// (`ilogb`/`scalbn` are the component's native decomposition and exact
/// power-of-two scaling), so the larger component of each side lands in
/// `[0.5, 1)`: with `|r| <= 1` the denominator `big + small·r` stays in
/// `[0.5, 2)` and no intermediate exceeds a few units. The numerator is
/// assembled grouped with its `TwoSum` error folded back into the division, so
/// a large-but-representable numerator needs no second pass. Rescaling by
/// the exponent difference is exact unless the true quotient itself
/// overflows or underflows.
#[inline]
fn smith<T, F, G>(num: Complex<T>, den: Complex<T>, ilogb: F, scalbn: G) -> Complex<T>
where
    T: NumericElement + Neg<Output = T>,
    F: Fn(T) -> i32,
    G: Fn(T, i32) -> T,
{
    let (a, b) = (num.re, num.im);
    let (c, d) = (den.re, den.im);
    let (abs_a, abs_b) = (a.abs(), b.abs());
    let (abs_c, abs_d) = (c.abs(), d.abs());
    // The denominator is nonzero, so its larger component has a defined
    // exponent. A zero numerator (`ilogb` is undefined at zero) skips scaling.
    // Both scales land the larger component in `[0.5, 1)`: the scaled sums
    // then stay exactly representable on the overflow boundary itself, where
    // `[1, 2)` would round a unit in the last place that the rescale below
    // amplifies past `MAX`.
    let den_max = if abs_d > abs_c { abs_d } else { abs_c };
    let den_exponent = ilogb(den_max) + 1;
    let (c, d) = (
        scalbn(c, den_exponent.saturating_neg()),
        scalbn(d, den_exponent.saturating_neg()),
    );
    let num_max = if abs_b > abs_a { abs_b } else { abs_a };
    let num_exponent = if num_max == T::ZERO {
        0
    } else {
        ilogb(num_max) + 1
    };
    let (a, b) = (
        scalbn(a, num_exponent.saturating_neg()),
        scalbn(b, num_exponent.saturating_neg()),
    );
    // `(x + y)/denom` with the summation error folded back in (Knuth's
    // `TwoSum` needs no branch and is exact here): the rescale below amplifies
    // any scaled-space rounding, so the assembly must not lose a unit in the
    // last place when the true quotient sits on the overflow boundary.
    let divide_sum = |x: T, y: T, denom: T| {
        let sum = x + y;
        let correction = sum - x;
        let error = (x - (sum - correction)) + (y - correction);
        sum / denom + error / denom
    };
    let (re, im) = if abs_d > abs_c {
        // `|d| > |c|`: divide through by `d` (`r = c/d`, `|r| < 1`).
        let r = c / d;
        let denom = d + c * r;
        (divide_sum(a * r, b, denom), divide_sum(b * r, -a, denom))
    } else {
        // `|c| >= |d|`: divide through by `c` (`r = d/c`, `|r| <= 1`).
        let r = d / c;
        let denom = c + d * r;
        (divide_sum(a, b * r, denom), divide_sum(b, -(a * r), denom))
    };
    let rescale = num_exponent - den_exponent;
    Complex::new(scalbn(re, rescale), scalbn(im, rescale))
}
