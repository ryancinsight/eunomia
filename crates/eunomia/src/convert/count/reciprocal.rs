//! Single-rounding reciprocals for native and reduced float formats.

#![expect(
    clippy::cast_precision_loss,
    reason = "each rounded integer significand fits exactly in the destination float"
)]

use crate::types::{F32, F64};

const F32_EXPONENT_BIAS: u32 = 127;
const F32_FRACTION_BITS: u32 = 23;
const F64_EXPONENT_BIAS: u32 = 1023;
const F64_FRACTION_BITS: u32 = 52;

#[inline]
pub(super) fn nearest_f32(n: usize) -> f32 {
    if n as u64 <= 1_u64 << f32::MANTISSA_DIGITS {
        return 1.0 / F32::from_count(n).0;
    }
    to_f32::<false>(n)
}

#[inline]
pub(super) fn nearest_f64(n: usize) -> f64 {
    if n as u64 <= 1_u64 << f64::MANTISSA_DIGITS {
        return 1.0 / F64::from_count(n).0;
    }
    match significand::<false>(n, f64::MANTISSA_DIGITS) {
        // q <= 2^53 is exact in f64, and 2^-scale is normal.
        Some((q, scale)) => {
            q as f64 * f64::from_bits(u64::from(F64_EXPONENT_BIAS - scale) << F64_FRACTION_BITS)
        }
        None => f64::INFINITY,
    }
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
    match significand::<ROUND_TO_ODD>(n, f32::MANTISSA_DIGITS) {
        // q <= 2^24 is exact in f32, and 2^-scale is normal.
        Some((q, scale)) => {
            q as f32 * f32::from_bits((F32_EXPONENT_BIAS - scale) << F32_FRACTION_BITS)
        }
        None => f32::INFINITY,
    }
}

/// Returns (q, scale) representing the rounded q * 2^-scale, or None for zero.
///
/// For a count of width w, scale = w - 1 + precision places the scaled
/// quotient in (2^(precision-1), 2^precision]. A midpoint would require
/// n * (2q + 1) = 2^(scale+1), impossible since 2q + 1 > 1 is odd.
/// On supported pointer widths the largest scale is 63 + 53. Use a
/// 64-bit division when the shifted numerator fits.
#[inline]
fn significand<const ROUND_TO_ODD: bool>(n: usize, precision: u32) -> Option<(u64, u32)> {
    if n == 0 {
        return None;
    }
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
    Some((rounded, scale))
}
