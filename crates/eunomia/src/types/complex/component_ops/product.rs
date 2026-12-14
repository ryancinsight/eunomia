//! Complex products: the ordinary formula for floating components, widened
//! checked products for primitive integers, and the correctly rounded kernel
//! behind [`Complex::mul_correctly_rounded`].

use core::{
    any::Any,
    ops::{Add, Mul, Neg, Sub},
};

use crate::{impls::complex_integer, FloatElement, NumericElement, F32, F64};

use super::super::{ops::scalar_product, Complex};
use super::dispatch::first_component;

/// Each component of `a · b` rounded once from its exact value. The native
/// formats take their whole-product kernel through `component_product`,
/// monomorphized with no type dispatch.
#[inline]
pub(in crate::types::complex) fn exact_product<T: FloatElement + Neg<Output = T>>(
    a: Complex<T>,
    b: Complex<T>,
) -> Complex<T> {
    // The `-0` addend preserves the sign of an exact sum of two negative-zero
    // products without changing any nonzero result.
    let [re, im] = T::component_product([a.re, a.im], [b.re, b.im], T::from_f32(-0.0));
    Complex::new(re, im)
}

#[inline]
fn signed_product<T: NumericElement>(left: Complex<T>, right: Complex<T>) -> Complex<T> {
    complex_integer::checked_mul(left, right).unwrap_or_else(|| scalar_product(left, right))
}

#[inline]
fn unsigned_product<T>(left: Complex<T>, right: Complex<T>) -> Complex<T>
where
    T: Copy + TryInto<u128> + TryFrom<u128> + Add<Output = T> + Sub<Output = T> + Mul<Output = T>,
{
    complex_integer::checked_mul_unsigned(left, right)
        .unwrap_or_else(|| scalar_product(left, right))
}

#[inline]
pub(in crate::types::complex) fn product<T: Any + Clone>(
    left: &Complex<T>,
    right: &Complex<T>,
) -> Option<Complex<T>> {
    // Floating components take the ordinary formula, as `num_complex`,
    // rustfft, FFTW and NumPy do; their arms come first so an `f64` product
    // pays a single type check before it. The integer arms widen so that an
    // intermediate product cannot overflow when the result fits.
    first_component!(
        left,
        right,
        scalar_product::<f64>,
        scalar_product::<f32>,
        scalar_product::<F64>,
        scalar_product::<F32>,
        signed_product::<i8>,
        signed_product::<i16>,
        signed_product::<i32>,
        signed_product::<i64>,
        signed_product::<isize>,
        |a, b| complex_integer::checked_mul_i128(a, b).unwrap_or_else(|| scalar_product(a, b)),
        unsigned_product::<u8>,
        unsigned_product::<u16>,
        unsigned_product::<u32>,
        unsigned_product::<u64>,
        unsigned_product::<u128>,
        unsigned_product::<usize>,
    )
}
