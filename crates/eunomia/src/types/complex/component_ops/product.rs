//! Complex products: exact fused products for floating components and
//! widened checked products for primitive integers.

use core::{
    any::Any,
    ops::{Add, Mul, Neg, Sub},
};

use crate::{
    impls::complex_integer, Bf16, Bf4, Bf8, FloatElement, NumericElement, F16, F32, F4, F64, F8,
};

use super::super::{ops::scalar_product, Complex};
use super::dispatch::for_component;

#[inline]
fn exact_product<T: FloatElement + Neg<Output = T>>(a: Complex<T>, b: Complex<T>) -> Complex<T> {
    // Adding negative zero preserves the sign of an exact sum of two
    // negative-zero products without changing any nonzero result.
    let negative_zero = T::from_f32(-0.0);
    a.scalar_fmadd(b, Complex::new(negative_zero, negative_zero))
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
    for_component(left, right, exact_product::<f32>)
        .or_else(|| for_component(left, right, exact_product::<f64>))
        .or_else(|| for_component(left, right, exact_product::<F32>))
        .or_else(|| for_component(left, right, exact_product::<F64>))
        .or_else(|| for_component(left, right, exact_product::<F16>))
        .or_else(|| for_component(left, right, exact_product::<Bf16>))
        .or_else(|| for_component(left, right, exact_product::<Bf8>))
        .or_else(|| for_component(left, right, exact_product::<F8>))
        .or_else(|| for_component(left, right, exact_product::<Bf4>))
        .or_else(|| for_component(left, right, exact_product::<F4>))
        .or_else(|| for_component(left, right, signed_product::<i8>))
        .or_else(|| for_component(left, right, signed_product::<i16>))
        .or_else(|| for_component(left, right, signed_product::<i32>))
        .or_else(|| for_component(left, right, signed_product::<i64>))
        .or_else(|| for_component(left, right, signed_product::<isize>))
        .or_else(|| {
            for_component(left, right, |a, b| {
                complex_integer::checked_mul_i128(a, b).unwrap_or_else(|| scalar_product(a, b))
            })
        })
        .or_else(|| for_component(left, right, unsigned_product::<u8>))
        .or_else(|| for_component(left, right, unsigned_product::<u16>))
        .or_else(|| for_component(left, right, unsigned_product::<u32>))
        .or_else(|| for_component(left, right, unsigned_product::<u64>))
        .or_else(|| for_component(left, right, unsigned_product::<u128>))
        .or_else(|| for_component(left, right, unsigned_product::<usize>))
}
