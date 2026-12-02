//! Single-rounding reciprocals for native and reduced float formats.

use crate::traits::NumericElement;
use crate::types::{F32, F64};

const F32_EXPONENT_BIAS: u32 = 127;
const F32_FRACTION_BITS: u32 = 23;
const F64_EXPONENT_BIAS: u32 = 1023;
const F64_FRACTION_BITS: u32 = 52;

/// Native-format operations needed to round a count reciprocal once.
pub(super) trait ReciprocalFormat {
    /// Significand precision of the format.
    const MANTISSA_DIGITS: u32;

    /// Converts a count that is exactly representable in the format.
    fn from_exact_count(count: usize) -> Self;

    /// Converts the rounded significand `q * 2^-scale`.
    fn from_significand(significand: u64, scale: u32) -> Self;

    /// Divides one by the value.
    fn reciprocal(self) -> Self;
}

impl ReciprocalFormat for f32 {
    const MANTISSA_DIGITS: u32 = f32::MANTISSA_DIGITS;

    #[inline]
    fn from_exact_count(count: usize) -> Self {
        F32::from_count(count).0
    }

    #[inline]
    fn from_significand(significand: u64, scale: u32) -> Self {
        // The 24-bit significand is exact in binary32 and fits in usize on
        // every supported pointer width.
        let count =
            usize::try_from(significand).expect("invariant: the 24-bit significand fits in usize");
        F32::from_count(count).0 * f32::from_bits((F32_EXPONENT_BIAS - scale) << F32_FRACTION_BITS)
    }

    #[inline]
    fn reciprocal(self) -> Self {
        1.0 / self
    }
}

impl ReciprocalFormat for f64 {
    const MANTISSA_DIGITS: u32 = f64::MANTISSA_DIGITS;

    #[inline]
    fn from_exact_count(count: usize) -> Self {
        F64::from_count(count).0
    }

    #[inline]
    fn from_significand(significand: u64, scale: u32) -> Self {
        // The significand is at most 2^53, so the binary64 conversion is
        // exact and the power-of-two scaling adds no rounding.
        significand.to_f64()
            * f64::from_bits(u64::from(F64_EXPONENT_BIAS - scale) << F64_FRACTION_BITS)
    }

    #[inline]
    fn reciprocal(self) -> Self {
        1.0 / self
    }
}

/// Returns the correctly rounded reciprocal of `count` in the requested format.
#[inline]
pub(super) fn nearest<T: ReciprocalFormat>(count: usize) -> T {
    let wide_count =
        u64::try_from(count).expect("invariant: usize is at most 64 bits on supported targets");
    if wide_count <= 1_u64 << T::MANTISSA_DIGITS {
        // A zero count divides by zero, which is the IEEE positive infinity.
        return T::from_exact_count(count).reciprocal();
    }
    let (significand, scale) = significand::<false>(count, T::MANTISSA_DIGITS);
    T::from_significand(significand, scale)
}

/// Forms the 24-bit round-to-odd intermediate for narrower formats.
/// For nonzero counts it is normal in f32, preserving the single-rounding
/// argument of the integer-to-float round-to-odd conversion.
#[inline]
pub(crate) fn odd_rounded_count_reciprocal(n: usize) -> f32 {
    to_f32::<true>(n)
}

#[inline]
fn to_f32<const ROUND_TO_ODD: bool>(n: usize) -> f32 {
    if n == 0 {
        return f32::INFINITY;
    }
    let (q, scale) = significand::<ROUND_TO_ODD>(n, f32::MANTISSA_DIGITS);
    // q <= 2^24 is exact in f32, and 2^-scale is normal.
    <f32 as ReciprocalFormat>::from_significand(q, scale)
}

/// Returns (q, scale) representing the rounded q * 2^-scale of a nonzero count.
///
/// For a count of width w, scale = w - 1 + precision places the scaled
/// quotient in (2^(precision-1), 2^precision]. A midpoint would require
/// n * (2q + 1) = 2^(scale+1), impossible since 2q + 1 > 1 is odd.
/// On supported pointer widths the largest scale is 63 + 53. Use a
/// 64-bit division when the shifted numerator fits.
#[inline]
fn significand<const ROUND_TO_ODD: bool>(n: usize, precision: u32) -> (u64, u32) {
    let width = usize::BITS - n.leading_zeros();
    let scale = width - 1 + precision;
    let (divisor, quotient, remainder) = if scale < u64::BITS {
        let divisor = n as u64;
        let numerator = 1_u64 << scale;
        (
            u128::from(divisor),
            u128::from(numerator / divisor),
            u128::from(numerator % divisor),
        )
    } else {
        let divisor = n as u128;
        let numerator = 1_u128 << scale;
        (divisor, numerator / divisor, numerator % divisor)
    };

    let rounded = if ROUND_TO_ODD {
        quotient | u128::from(remainder != 0)
    } else {
        quotient + u128::from(2 * remainder > divisor)
    };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the rounded significand is at most 2^53"
    )]
    let rounded = rounded as u64;
    (rounded, scale)
}
