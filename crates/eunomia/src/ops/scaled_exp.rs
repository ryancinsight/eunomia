//! Range-preserving evaluation of a scaled exponential.

use crate::FloatElement;

/// Evaluate `scale * e^exponent` without first rounding an out-of-range exponential.
///
/// Native binary32/64 retain the ordinary multiply/exponential path while
/// the exponential is safely normal. Other formats evaluate in binary64 and
/// narrow through [`FloatElement::from_f64`] only at the end. The wide
/// binary64 tail uses the shared double-word, exponent-carried kernel.
///
/// This is a range-safe approximation, not a correctly rounded transcendental;
/// boundary rounding (overflow or gradual underflow) can still differ.
/// For finite exponents signed zeros and infinities retain their sign; for
/// non-finite exponents IEEE product rules apply. Final overflow saturates
/// in finite-only formats according to their existing conversion rules.
///
/// # Examples
///
/// ```
/// use eunomia::scaled_exp;
///
/// let recovered = scaled_exp(1e-300_f64, 720.0);
/// assert!((recovered / 4_920_700_930_263.815 - 1.0).abs() < 1e-14);
/// ```
#[inline]
#[must_use]
pub fn scaled_exp<T: FloatElement>(scale: T, exponent: T) -> T {
    if (T::BYTE_WIDTH == 8 && exponent.abs() <= T::from_f64(700.0))
        || (T::BYTE_WIDTH == 4 && exponent.abs() <= T::from_f64(80.0))
    {
        return scale * exponent.exp();
    }
    if T::BYTE_WIDTH >= 4 {
        // Keep the native ordinary path free of the wider fallback's
        // stack/register pressure.
        return T::from_f64(scaled_exp_native_tail(scale.to_f64(), exponent.to_f64()));
    }
    T::from_f64(scaled_exp_wide(scale.to_f64(), exponent.to_f64()))
}

#[cold]
#[inline(never)]
fn scaled_exp_native_tail(scale: f64, exponent: f64) -> f64 {
    scaled_exp_wide(scale, exponent)
}

#[inline]
fn scaled_exp_wide(scale: f64, exponent: f64) -> f64 {
    if exponent.abs() <= 700.0 {
        return scale * libm::exp(exponent);
    }
    if !exponent.is_finite() || scale.is_nan() {
        return scale * libm::exp(exponent);
    }
    if scale == 0.0 || !scale.is_finite() {
        return scale;
    }
    // Even MIN_SUBNORMAL * exp(1500) overflows, and MAX * exp(-1500)
    // rounds to zero. Keep all integer range reduction bounded.
    if exponent > 1500.0 {
        return f64::INFINITY.copysign(scale);
    }
    if exponent < -1500.0 {
        return 0.0_f64.copysign(scale);
    }
    crate::traits::special::positive_scaled_exp_tail(scale.abs(), exponent).copysign(scale)
}
