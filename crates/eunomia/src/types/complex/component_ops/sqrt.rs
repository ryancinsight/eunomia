//! The principal complex square root.

use core::ops::Neg;

use crate::{NumericElement, RealElement};

use super::super::Complex;

/// Below `2^-500` or from `2^510` upward the squares lose digits or overflow.
const SMALL: f64 = f64::from_bits((1023 - 500) << 52);
const LARGE: f64 = f64::from_bits((1023 + 510) << 52);
/// Even powers of two that bring such a magnitude into range, and their roots.
const UP: (f64, f64) = (
    f64::from_bits((1023 + 600) << 52),
    f64::from_bits((1023 - 300) << 52),
);
const DOWN: (f64, f64) = (
    f64::from_bits((1023 - 600) << 52),
    f64::from_bits((1023 + 300) << 52),
);

/// `sqrt((|z| + |re|) / 2)` of the magnitudes of a finite nonzero number.
#[inline]
fn larger_component(re: f64, im: f64) -> f64 {
    let largest = re.max(im);
    let (scale, root) = if largest < SMALL {
        UP
    } else if largest >= LARGE {
        DOWN
    } else {
        (1.0, 1.0)
    };
    let (re, im) = (re * scale, im * scale);
    let magnitude = NumericElement::sqrt(re * re + im * im);
    NumericElement::sqrt(0.5 * (magnitude + re)) * root
}

/// Single principal-square-root strategy shared by the inherent,
/// `ComplexField`, and `NumericElement` routes.
///
/// The component with the larger magnitude is `sqrt((|z| + |re|) / 2)`, a sum
/// of nonnegative terms. The other is `|im|` over twice that value, since
/// `2 re(w) im(w) = im(z)`. The textbook `sqrt((|z| - |re|) / 2)` cancels: it
/// returns zero once `|im|` is below about `sqrt(epsilon) |re|`.
///
/// Every component format converts to `f64` exactly, so the work happens there
/// and narrows once. Non-finite inputs follow the C99 Annex G classes.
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
    let (re, im) = (z.re.abs().to_f64(), z.im.abs().to_f64());
    let large = larger_component(re, im);
    // A purely imaginary number has two equal components.
    let small = if re == 0.0 { large } else { im / (2.0 * large) };
    let (u, v) = if z.re < T::ZERO {
        (small, large)
    } else {
        (large, small)
    };
    let (u, v) = (T::component_narrow(u), T::component_narrow(v));
    Complex::new(u, if im_negative { -v } else { v })
}
