//! Floating-point complex quotients: the native binary32/binary64 kernels and
//! the per-format dispatch, including the reduced storage formats.

use core::any::Any;

use crate::convert::{Finite, Ieee};
use crate::ops::{finite_complex_quotient, fused_limbs};
use crate::{Bf16, Bf4, Bf8, F16, F32, F4, F64, F8};

use super::super::Complex;
use super::dispatch::first_component;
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
///
/// Writes the quotient of `operands` into `operands[0]` when the component
/// type is floating; returns `false` otherwise. `f64` first, as for the
/// product.
#[inline]
pub(in crate::types::complex) fn float_quotient<T: Any>(operands: &mut [Complex<T>; 2]) -> bool {
    first_component!(
        operands,
        quotient64,
        quotient32,
        wrapped_quotient64,
        wrapped_quotient32,
        |num: Complex<F16>, den: Complex<F16>| reduced_quotient!(num, den, F16, Ieee, 5, 10),
        |num: Complex<Bf16>, den: Complex<Bf16>| reduced_quotient!(num, den, Bf16, Ieee, 8, 7),
        |num: Complex<Bf8>, den: Complex<Bf8>| reduced_quotient!(num, den, Bf8, Ieee, 5, 2),
        |num: Complex<F8>, den: Complex<F8>| reduced_quotient!(num, den, F8, Finite, 4, 3),
        |num: Complex<Bf4>, den: Complex<Bf4>| reduced_quotient!(num, den, Bf4, Finite, 2, 1),
        |num: Complex<F4>, den: Complex<F4>| reduced_quotient!(num, den, F4, Finite, 3, 0),
    )
}

// Named functions, not closures: a closure coerced to a `fn` pointer is
// called through a shim.

fn wrapped_quotient64(num: Complex<F64>, den: Complex<F64>) -> Complex<F64> {
    let q = quotient64(
        Complex::new(num.re.0, num.im.0),
        Complex::new(den.re.0, den.im.0),
    );
    Complex::new(F64(q.re), F64(q.im))
}

fn wrapped_quotient32(num: Complex<F32>, den: Complex<F32>) -> Complex<F32> {
    let q = quotient32(
        Complex::new(num.re.0, num.im.0),
        Complex::new(den.re.0, den.im.0),
    );
    Complex::new(F32(q.re), F32(q.im))
}

/// The native quotient on one concrete format. Every arithmetic operator,
/// magnitude and comparison in its fast paths is then a primitive
/// instruction in every build: on a generic component each is a trait-method
/// call that an unoptimized build does not inline, with an iterator and two
/// closures besides, which was most of a debug-built `Complex<f64>` quotient.
macro_rules! native_quotient {
    (
        $name:ident: $float:ty, $exponent:literal, $fraction:literal,
        ordinary($minimum:literal, $maximum:literal, $threshold:literal),
        $ilogb:path, $scalbn:path
    ) => {
        #[inline]
        fn $name(num: Complex<$float>, den: Complex<$float>) -> Complex<$float> {
            type T = $float;

            /// `|value|`, a primitive comparison and negation; it keeps `-0`,
            /// which every use below compares or adds to a nonzero magnitude.
            #[inline(always)]
            fn magnitude(value: T) -> T {
                if value < 0.0 {
                    -value
                } else {
                    value
                }
            }

            /// Zero or inside the ordinary range; a NaN fails. Not
            /// `RangeInclusive::contains`, which is calls when unoptimized.
            #[inline(always)]
            fn ordinary_component(value: T) -> bool {
                let magnitude = magnitude(value);
                let above_minimum = magnitude >= $minimum;
                magnitude == 0.0 || (above_minimum && magnitude <= $maximum)
            }

            /// The sum of a nonzero product pair nearly cancels.
            #[inline(always)]
            fn cancels(x: T, y: T, sum: T) -> bool {
                x != 0.0 && y != 0.0 && magnitude(sum) <= (magnitude(x) + magnitude(y)) * $threshold
            }

            /// `|x| < ∞`: `is_finite` is a call when unoptimized.
            #[inline(always)]
            fn finite(value: T) -> bool {
                magnitude(value) < T::INFINITY
            }

            /// Conservative native fast-path domain. Bounds ensure that even
            /// the smallest nonzero cross product remains normal. The
            /// cancellation check sends nearly cancelling product pairs to
            /// the exact accumulator.
            #[inline(always)]
            fn ordinary(num: Complex<T>, den: Complex<T>) -> Option<Complex<T>> {
                if !(ordinary_component(num.re)
                    && ordinary_component(num.im)
                    && ordinary_component(den.re)
                    && ordinary_component(den.im))
                {
                    return None;
                }
                let real = (num.re * den.re, num.im * den.im);
                let imag = (num.im * den.re, -(num.re * den.im));
                let real_sum = real.0 + real.1;
                let imag_sum = imag.0 + imag.1;
                let denominator = den.re * den.re + den.im * den.im;
                if denominator == 0.0
                    || cancels(real.0, real.1, real_sum)
                    || cancels(imag.0, imag.1, imag_sum)
                {
                    return None;
                }
                Some(Complex::new(real_sum / denominator, imag_sum / denominator))
            }

            /// A finite nonzero numerator on both axes and an axis-aligned
            /// divisor need only two correctly rounded scalar divisions. Zero
            /// components use the general kernel to retain the cross-product
            /// signed-zero contract.
            #[inline(always)]
            fn axis_quotient(num: Complex<T>, den: Complex<T>) -> Option<Complex<T>> {
                if num.re == 0.0 || num.im == 0.0 || !finite(num.re) || !finite(num.im) {
                    return None;
                }
                if den.im == 0.0 && den.re != 0.0 && finite(den.re) {
                    Some(Complex::new(num.re / den.re, num.im / den.re))
                } else if den.re == 0.0 && den.im != 0.0 && finite(den.im) {
                    Some(Complex::new(num.im / den.im, -(num.re / den.im)))
                } else {
                    None
                }
            }

            if let Some(q) = ordinary(num, den) {
                return q;
            }
            if let Some(q) = axis_quotient(num, den) {
                return q;
            }
            if let Some([re, im]) = finite_complex_quotient::<
                Ieee,
                $exponent,
                $fraction,
                { fused_limbs($exponent, $fraction) + 1 },
                _,
            >([
                num.re.to_bits(),
                num.im.to_bits(),
                den.re.to_bits(),
                den.im.to_bits(),
            ]) {
                return Complex::new(T::from_bits(re), T::from_bits(im));
            }
            quotient_or_naive(num, den, $ilogb, $scalbn)
        }
    };
}

native_quotient!(
    quotient32: f32, 8, 23,
    ordinary(1e-6, 1e6, 1e-3),
    libm::ilogbf, libm::scalbnf
);
native_quotient!(
    quotient64: f64, 11, 52,
    ordinary(1e-30, 1e30, 1e-6),
    libm::ilogb, libm::scalbn
);
