//! Floating-point complex quotients: the native binary32/binary64 kernels and
//! the per-format dispatch, including the reduced storage formats.

use core::{any::Any, ops::Neg};

use crate::convert::{Finite, Ieee};
use crate::ops::{finite_complex_quotient, fused_limbs};
use crate::{Bf16, Bf4, Bf8, NumericElement, F16, F32, F4, F64, F8};

use super::super::Complex;
use super::dispatch::for_component;
use super::reduced::{narrow_quotient, reduced_fast};
use super::smith::quotient_or_naive;

/// Reduced formats round directly to their own encoding; nonfinite and
/// zero-divisor operands retain the historical widened fallback.
macro_rules! reduced_quotient {
    ($num:expr, $den:expr, $ty:ident, $policy:ty, $e:literal, $m:literal) => {{
        let (num, den) = ($num, $den);
        reduced_fast::<$ty, $e, $m>(num, den, $ty::to_f32, $ty::from_f32).unwrap_or_else(|| {
            finite_complex_quotient::<$policy, $e, $m, { fused_limbs($e, $m) + 1 }, _>([
                num.re.0, num.im.0, den.re.0, den.im.0,
            ])
            .map_or_else(
                || narrow_quotient(num, den, $ty::to_f32, $ty::from_f32),
                |[re, im]| Complex::new($ty(re), $ty(im)),
            )
        })
    }};
}

/// Shared component-preserving quotient dispatch. The native ordinary-range
/// path uses bounded cross products; mixed scales and cancellation use exact cross products
/// and a remainder-aware final rounding. Reduced formats round directly.
#[inline]
pub(in crate::types::complex) fn float_quotient<T: Any + Clone>(
    left: &Complex<T>,
    right: &Complex<T>,
) -> Option<Complex<T>> {
    for_component(left, right, quotient32)
        .or_else(|| for_component(left, right, quotient64))
        .or_else(|| {
            for_component(left, right, |num: Complex<F32>, den: Complex<F32>| {
                let q = quotient32(
                    Complex::new(num.re.0, num.im.0),
                    Complex::new(den.re.0, den.im.0),
                );
                Complex::new(F32(q.re), F32(q.im))
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<F64>, den: Complex<F64>| {
                let q = quotient64(
                    Complex::new(num.re.0, num.im.0),
                    Complex::new(den.re.0, den.im.0),
                );
                Complex::new(F64(q.re), F64(q.im))
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<F16>, den: Complex<F16>| {
                reduced_quotient!(num, den, F16, Ieee, 5, 10)
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<Bf16>, den: Complex<Bf16>| {
                reduced_quotient!(num, den, Bf16, Ieee, 8, 7)
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<Bf8>, den: Complex<Bf8>| {
                reduced_quotient!(num, den, Bf8, Ieee, 5, 2)
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<F8>, den: Complex<F8>| {
                reduced_quotient!(num, den, F8, Finite, 4, 3)
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<Bf4>, den: Complex<Bf4>| {
                reduced_quotient!(num, den, Bf4, Finite, 2, 1)
            })
        })
        .or_else(|| {
            for_component(left, right, |num: Complex<F4>, den: Complex<F4>| {
                reduced_quotient!(num, den, F4, Finite, 3, 0)
            })
        })
}

/// Conservative native fast-path domain. Bounds ensure that even the
/// smallest nonzero cross product remains normal. The cancellation check
/// sends nearly cancelling product pairs to the exact accumulator.
#[inline]
fn ordinary<T: NumericElement + Neg<Output = T>>(
    num: Complex<T>,
    den: Complex<T>,
    minimum: T,
    maximum: T,
    threshold: T,
) -> Option<Complex<T>> {
    let components = [num.re, num.im, den.re, den.im];
    if !components.iter().all(|x| {
        let magnitude = x.abs();
        magnitude == T::ZERO || (magnitude >= minimum && magnitude <= maximum)
    }) {
        return None;
    }
    let real = (num.re * den.re, num.im * den.im);
    let imag = (num.im * den.re, -(num.re * den.im));
    let real_sum = real.0 + real.1;
    let imag_sum = imag.0 + imag.1;
    let cancellation = |(x, y): (T, T), sum: T| {
        x != T::ZERO && y != T::ZERO && sum.abs() <= (x.abs() + y.abs()) * threshold
    };
    let denominator = den.re * den.re + den.im * den.im;
    if denominator == T::ZERO || cancellation(real, real_sum) || cancellation(imag, imag_sum) {
        return None;
    }
    Some(Complex::new(real_sum / denominator, imag_sum / denominator))
}

#[inline]
fn quotient32(num: Complex<f32>, den: Complex<f32>) -> Complex<f32> {
    if let Some(q) = ordinary(num, den, 1e-6, 1e6, 1e-3) {
        return q;
    }
    if let Some(q) = axis_quotient(num, den) {
        return q;
    }
    if let Some([re, im]) = finite_complex_quotient::<Ieee, 8, 23, { fused_limbs(8, 23) + 1 }, _>([
        num.re.to_bits(),
        num.im.to_bits(),
        den.re.to_bits(),
        den.im.to_bits(),
    ]) {
        return Complex::new(f32::from_bits(re), f32::from_bits(im));
    }
    quotient_or_naive(num, den, libm::ilogbf, libm::scalbnf)
}

#[inline]
fn quotient64(num: Complex<f64>, den: Complex<f64>) -> Complex<f64> {
    if let Some(q) = ordinary(num, den, 1e-30, 1e30, 1e-6) {
        return q;
    }
    if let Some(q) = axis_quotient(num, den) {
        return q;
    }
    if let Some([re, im]) =
        finite_complex_quotient::<Ieee, 11, 52, { fused_limbs(11, 52) + 1 }, _>([
            num.re.to_bits(),
            num.im.to_bits(),
            den.re.to_bits(),
            den.im.to_bits(),
        ])
    {
        return Complex::new(f64::from_bits(re), f64::from_bits(im));
    }
    quotient_or_naive(num, den, libm::ilogb, libm::scalbn)
}

/// A finite nonzero numerator on both axes and an axis-aligned divisor
/// need only two correctly rounded scalar divisions. Zero components use the
/// general kernel to retain the cross-product signed-zero contract.
#[inline]
fn axis_quotient<T: NumericElement + Neg<Output = T>>(
    num: Complex<T>,
    den: Complex<T>,
) -> Option<Complex<T>> {
    if num.re == T::ZERO || num.im == T::ZERO || !num.re.is_finite() || !num.im.is_finite() {
        return None;
    }
    if den.im == T::ZERO && den.re != T::ZERO && den.re.is_finite() {
        Some(Complex::new(num.re / den.re, num.im / den.re))
    } else if den.re == T::ZERO && den.im != T::ZERO && den.im.is_finite() {
        Some(Complex::new(num.im / den.im, -(num.re / den.im)))
    } else {
        None
    }
}
