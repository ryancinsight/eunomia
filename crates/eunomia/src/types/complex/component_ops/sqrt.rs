//! The principal complex square root.

use core::ops::Neg;

use crate::{NumericElement, RealElement};

use super::super::Complex;

/// Halve an exact power-of-two step down. A named step rather than inline
/// division: `RealElement` provides no `DivAssign`, so the scaling loops
/// below cannot use the compound form.
#[inline]
fn halve<T: NumericElement>(x: T, two: T) -> T {
    x / two
}

/// Double an exact power-of-two step up; see [`halve`].
#[inline]
fn double<T: NumericElement>(x: T, two: T) -> T {
    x * two
}

/// Single principal-square-root strategy shared by the inherent,
/// `ComplexField`, and `NumericElement` routes: the scaled rectangular form
/// with an explicit signed-zero branch on the imaginary component's sign bit.
///
/// Both components are loop-scaled by exact powers of two into `[1, 2)` (an
/// extra halving keeps the count even so the rescaling is exact), so neither
/// the squared magnitude nor the rectangular assembly can overflow or
/// underflow. The `(mag ± re)` arguments are mathematically non-negative; a
/// rounding step that pushes one below zero is clamped so a borderline
/// cancellation yields `+0`, never `NaN`. Non-finite inputs follow the C99
/// Annex G classes.
#[inline]
pub(crate) fn principal_sqrt<T>(z: Complex<T>) -> Complex<T>
where
    T: RealElement + Neg<Output = T>,
{
    // The mask keeps only the sign bit, so a nonzero population count means
    // a negative sign — a plain `==` comparison cannot do this, since
    // `+0 == -0` in every component format.
    let im_negative = z.im.bitand(T::SIGN_MASK).count_ones() != 0;
    if z.re.is_nan() || z.im.is_nan() {
        return Complex::new(T::NAN, T::NAN);
    }
    if !z.im.is_finite() {
        // `x ± i∞` → `+∞ ± i∞`.
        return Complex::new(
            T::INFINITY,
            if im_negative {
                -T::INFINITY
            } else {
                T::INFINITY
            },
        );
    }
    if !z.re.is_finite() {
        if z.re < T::ZERO {
            // `-∞ ± iy` → `+0 ± i∞`.
            return Complex::new(
                T::ZERO,
                if im_negative {
                    -T::INFINITY
                } else {
                    T::INFINITY
                },
            );
        }
        // `+∞ ± iy` → `+∞ ± i0`.
        return Complex::new(T::INFINITY, if im_negative { -T::ZERO } else { T::ZERO });
    }
    if z.re == T::ZERO && z.im == T::ZERO {
        // `±0 ± i0` → `+0 ± i0`, keeping the imaginary zero's sign.
        return Complex::new(T::ZERO, if im_negative { -T::ZERO } else { T::ZERO });
    }
    let two = T::ONE + T::ONE;
    let mut re = z.re;
    let mut im = z.im;
    let abs_re = re.abs();
    let abs_im = im.abs();
    let mut magnitude = if abs_re > abs_im { abs_re } else { abs_im };
    let mut scale = 0i32;
    while magnitude >= two {
        re = halve(re, two);
        im = halve(im, two);
        magnitude = halve(magnitude, two);
        scale += 1;
    }
    while magnitude < T::ONE {
        re = double(re, two);
        im = double(im, two);
        magnitude = double(magnitude, two);
        scale -= 1;
    }
    if scale % 2 != 0 {
        re = halve(re, two);
        im = halve(im, two);
        scale += 1;
    }
    let mag = (re * re + im * im).sqrt();
    let half = T::ONE / two;
    let up = mag + re;
    let down = mag - re;
    let up = if up < T::ZERO { T::ZERO } else { up };
    let down = if down < T::ZERO { T::ZERO } else { down };
    let u = (up * half).sqrt();
    let v_mag = (down * half).sqrt();
    let v = if im_negative { -v_mag } else { v_mag };
    let mut result = Complex::new(u, v);
    let mut shift = scale / 2;
    while shift > 0 {
        result.re = double(result.re, two);
        result.im = double(result.im, two);
        shift -= 1;
    }
    while shift < 0 {
        result.re = halve(result.re, two);
        result.im = halve(result.im, two);
        shift += 1;
    }
    result
}
