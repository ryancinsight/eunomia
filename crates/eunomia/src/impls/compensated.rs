//! [`RealField::compensated_dot`](crate::RealField::compensated_dot) for the
//! native formats: the certified kernel's first pass where it applies, the
//! exact accumulator for the value and its remainder otherwise.

use super::native_dot::{binary32, binary64};
use crate::convert::Ieee;
use crate::ops::{dot_digits, dot_pieces, exact_dot, exact_dot_remainder, window_digits};

/// `Σ left[i]·right[i]`, exact, rounded once to `f64`: the accumulator
/// directly, as the certified pass has already failed.
fn exact64(left: &[f64], right: &[f64]) -> f64 {
    f64::from_bits(exact_dot::<
        Ieee,
        11,
        52,
        { dot_digits(11, 52) },
        { dot_pieces(52) },
        { window_digits(dot_digits(11, 52), dot_pieces(52)) },
        f64,
    >(left, right, f64::to_bits))
}

/// `Σ left[i]·right[i]`, exact, rounded once to `f32`.
fn exact32(left: &[f32], right: &[f32]) -> f32 {
    let bits = exact_dot::<
        Ieee,
        8,
        23,
        { dot_digits(8, 23) },
        { dot_pieces(23) },
        { window_digits(dot_digits(8, 23), dot_pieces(23)) },
        f32,
    >(left, right, |value: f32| u64::from(value.to_bits()));
    f32::from_bits(u32::try_from(bits).expect("invariant: encoding fits storage"))
}

/// `Σ left[i]·right[i] - value`, exact, rounded once to `f64`.
fn remainder64(left: &[f64], right: &[f64], value: f64) -> f64 {
    f64::from_bits(exact_dot_remainder::<
        Ieee,
        11,
        52,
        { dot_digits(11, 52) },
        { dot_pieces(52) },
        { window_digits(dot_digits(11, 52), dot_pieces(52)) },
        f64,
    >(left, right, value.to_bits(), f64::to_bits))
}

/// `Σ left[i]·right[i] - value`, exact, rounded once to `f32`.
fn remainder32(left: &[f32], right: &[f32], value: f32) -> f32 {
    let bits = exact_dot_remainder::<
        Ieee,
        8,
        23,
        { dot_digits(8, 23) },
        { dot_pieces(23) },
        { window_digits(dot_digits(8, 23), dot_pieces(23)) },
        f32,
    >(left, right, u64::from(value.to_bits()), |value: f32| {
        u64::from(value.to_bits())
    });
    f32::from_bits(u32::try_from(bits).expect("invariant: encoding fits storage"))
}

/// `(value, tail, bound)` for `f64`. Equal lengths.
#[inline]
pub(super) fn dot64(left: &[f64], right: &[f64]) -> (f64, f64, f64) {
    if left.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    if let Some(parts) = binary64::compensated_dot(left, right) {
        return parts;
    }
    let value = exact64(left, right);
    if !value.is_finite() {
        return (value, 0.0, f64::INFINITY);
    }
    // The remainder rounded once: within half an ulp of `tail` (2^-53 of
    // it) or half the least subnormal.
    let tail = remainder64(left, right, value);
    (value, tail, tail.abs() * f64::EPSILON + f64::from_bits(1))
}

/// `(value, tail, bound)` for `f32`. Equal lengths.
#[inline]
pub(super) fn dot32(left: &[f32], right: &[f32]) -> (f32, f32, f32) {
    if left.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    if let Some(parts) = binary32::compensated_dot(left, right) {
        return parts;
    }
    let value = exact32(left, right);
    if !value.is_finite() {
        return (value, 0.0, f32::INFINITY);
    }
    let tail = remainder32(left, right, value);
    (value, tail, tail.abs() * f32::EPSILON + f32::from_bits(1))
}
