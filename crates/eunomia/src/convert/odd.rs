//! Round-to-odd narrowing of `f64` to `f32`: the intermediate that lets a
//! reduced format round a 53-bit significand once instead of twice.
//!
//! [`odd_product`] and [`odd_quotient`] supply the step before it: an exact
//! `f64` product or quotient rounded to odd at 53 bits, so a storage format
//! can narrow it with one rounding.

use crate::traits::NumericElement;

/// `f64` fraction field width.
const F64_FRAC_BITS: i32 = 52;
/// All-ones `f64` exponent field (infinity and NaN).
const F64_EXP_ALL_ONES: u64 = 0x7FF;
/// Exponent `e` of `value = significand * 2^e` for the `f64` with exponent
/// field 1, the smallest normal exponent field, whose significand includes the
/// implicit bit: `1 - 1023 - 52`. A subnormal shares it.
const F64_SMALLEST_SCALE: i32 = -1074;
/// `f64` exponent bias plus fraction width: `scale = field - 1075` for a normal.
const F64_NORMAL_SCALE_OFFSET: i32 = 1075;
/// `f32` fraction field width.
const F32_FRAC_BITS: i32 = 23;
/// `f32` exponent bias.
const F32_EXP_BIAS: i32 = 127;
/// Largest unbiased `f32` exponent.
const F32_MAX_EXP: i32 = 127;
/// Smallest unbiased `f32` normal exponent.
const F32_MIN_EXP: i32 = -126;
/// Exponent of the `f32` subnormal quantum, `2^-149`.
const F32_QUANTUM_EXP: i32 = -149;
/// The `f32` quiet-NaN bit.
const F32_QUIET_BIT: u32 = 1 << (F32_FRAC_BITS - 1);
/// Bits the `f64` fraction loses becoming an `f32` fraction.
const FRAC_NARROWING: i32 = F64_FRAC_BITS - F32_FRAC_BITS;

/// `value >> shift`, with the last bit set when any shifted-out bit is set:
/// the round-to-odd truncation both float narrowing and count conversion
/// share. A `shift` of 64 or more discards every bit.
#[inline]
pub(crate) fn odd_truncated(value: u64, shift: u32) -> u64 {
    match 1_u64.checked_shl(shift) {
        Some(unit) => (value >> shift) | u64::from(value & (unit - 1) != 0),
        None => u64::from(value != 0),
    }
}

/// Rounds `value` to 24 significant bits with round-to-odd: the leading 24
/// bits are truncated toward zero and the last kept bit is set when any
/// discarded bit is nonzero. The result is an exactly representable `f32`.
///
/// Results below `2^-126` keep as many bits as the `f32` subnormal grid
/// `2^-149` holds, so every nonzero input yields a nonzero output; a
/// magnitude of `2^128` or more yields infinity. Infinity, NaN (payload
/// quieted as the hardware narrowing does) and signed zero pass through.
///
/// Narrowing the result with round-to-nearest-even into a format of precision
/// `p <= 22` whose exponent range lies inside `f32`'s equals rounding `value`
/// directly, for the reason given at [`odd_rounded_magnitude`](super::count::odd_rounded_magnitude):
/// every point and midpoint of such a format is an even multiple of the
/// quantum at the result's scale, and an inexact result is odd. In the `f32`
/// subnormal range the quantum is `2^-149`, so the same holds while the
/// format's smallest subnormal is at least `2^-147`; both hold for every
/// reduced format eunomia ships. A round-to-nearest intermediate fails: a
/// value just above a midpoint rounds onto it, and the tie then goes to the
/// even neighbour, which may be the wrong one.
#[inline]
pub(crate) fn odd_rounded(value: f64) -> f32 {
    let bits = value.to_bits();
    let sign = u32::from(bits >> 63 != 0) << 31;
    let field = (bits >> F64_FRAC_BITS) & F64_EXP_ALL_ONES;
    let fraction = bits & ((1 << F64_FRAC_BITS) - 1);

    if field == F64_EXP_ALL_ONES {
        let payload = if fraction == 0 {
            0
        } else {
            F32_QUIET_BIT
                | u32::try_from(fraction >> FRAC_NARROWING)
                    .expect("invariant: the shifted fraction has 23 bits")
        };
        return f32::from_bits(sign | (0xFF << F32_FRAC_BITS) | payload);
    }

    let (significand, scale) = if field == 0 {
        (fraction, F64_SMALLEST_SCALE)
    } else {
        (
            fraction | (1 << F64_FRAC_BITS),
            i32::try_from(field).expect("invariant: the exponent field has 11 bits")
                - F64_NORMAL_SCALE_OFFSET,
        )
    };
    if significand == 0 {
        return f32::from_bits(sign);
    }

    let width = i32::try_from(u64::BITS - significand.leading_zeros())
        .expect("invariant: a significand width is at most 64");
    let exponent = width - 1 + scale;
    if exponent > F32_MAX_EXP {
        return f32::from_bits(sign | (0xFF << F32_FRAC_BITS));
    }

    let quantum = (exponent - F32_FRAC_BITS).max(F32_QUANTUM_EXP);
    let shift = u32::try_from(quantum - scale)
        .expect("invariant: an f64 significand is at least 29 bits wider than an f32 one");
    let odd = u32::try_from(odd_truncated(significand, shift))
        .expect("invariant: at most 24 significant bits are kept");

    if exponent >= F32_MIN_EXP {
        let field = u32::try_from(exponent + F32_EXP_BIAS)
            .expect("invariant: a normal f32 exponent field is positive");
        // `odd` is `1.xxx` with its leading bit at 23: that bit carries into
        // the exponent field, so the field written is one below its value.
        f32::from_bits(sign | (((field - 1) << F32_FRAC_BITS) + odd))
    } else {
        f32::from_bits(sign | odd)
    }
}

/// The exact product `a * b`, rounded to odd at the 53 bits of `f64`.
///
/// Narrowing the result with [`FloatElement::from_f64`](crate::FloatElement::from_f64)
/// into a format of precision at most 51 bits rounds the exact product once:
/// see [`odd_adjusted`].
#[inline]
pub(crate) fn odd_product(a: f64, b: f64) -> f64 {
    let nearest = a * b;
    // `a * b - nearest`, exact whenever the product is at least
    // `2^(-1022 + 53)`; below that every format eunomia narrows to rounds the
    // result to zero whatever its last bit is.
    let error = a.scalar_fmadd(b, -nearest);
    odd_adjusted(nearest, error)
}

/// The exact sum `a + b`, rounded to odd at the 53 bits of `f64`.
///
/// Knuth's two-sum gives the error of the rounded sum exactly whenever the sum
/// does not overflow, so the single-rounding argument of [`odd_product`]
/// applies to the narrowing. `Complex<f32>` products form both component
/// products exactly in `f64` and narrow this sum once.
#[inline]
pub(crate) fn odd_sum(a: f64, b: f64) -> f64 {
    let nearest = a + b;
    let b_virtual = nearest - a;
    let a_virtual = nearest - b_virtual;
    let error = (a - a_virtual) + (b - b_virtual);
    odd_adjusted(nearest, error)
}

/// The exact quotient `a / b`, rounded to odd at the 53 bits of `f64`.
///
/// The quotient is formed directly, never as `a * (1 / b)`, so a divisor
/// whose reciprocal overflows is still applied exactly. Narrowing follows the
/// same single-rounding argument as [`odd_product`].
#[inline]
pub(crate) fn odd_quotient(a: f64, b: f64) -> f64 {
    let nearest = a / b;
    // The remainder `a - nearest * b` is exact for every `a` of at least
    // `2^(-1022 + 53)` (every nonzero value of a format no wider than `f32`),
    // and `a / b - nearest = remainder / b`, so the error's sign is the
    // remainder's sign times the divisor's.
    let remainder = (-nearest).scalar_fmadd(b, a);
    let error = if b.is_sign_negative() {
        -remainder
    } else {
        remainder
    };
    odd_adjusted(nearest, error)
}

/// Turns the round-to-nearest `nearest` of an exact real `x` into the
/// round-to-odd of `x`, given the sign of `error = x - nearest`.
///
/// An exact result (`error == 0`) is returned unchanged. Otherwise `x` lies
/// strictly between `nearest` and one neighbour; the neighbour nearer zero is
/// the truncation of `x`, and setting its last bit gives the round-to-odd
/// value. As at [`odd_rounded`], every point and midpoint of a format of
/// precision `p <= 51` is an even multiple of the `f64` quantum, so an odd
/// result rounds onto the same neighbour as `x` itself: one correct rounding.
///
/// Zero, infinite and NaN `nearest` pass through: zero only arises below the
/// range every narrower format can represent, and an infinite `nearest` means
/// the exact result already exceeds every format's range.
#[inline]
fn odd_adjusted(nearest: f64, error: f64) -> f64 {
    if error == 0.0 || error.is_nan() || nearest == 0.0 || !nearest.is_finite() {
        return nearest;
    }
    let bits = nearest.to_bits();
    // `|x| < |nearest|` exactly when the error points toward zero; the
    // magnitude bits then step down by one ulp (crossing a binade boundary
    // correctly, since the encoding is monotonic in magnitude).
    let truncated = if (error < 0.0) == (nearest > 0.0) {
        bits - 1
    } else {
        bits
    };
    f64::from_bits(truncated | 1)
}

#[cfg(test)]
mod tests;
