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
use super::dispatch::first_component;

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
    // `f64` first: the most common component pays a single type check.
    first_component!(
        left,
        right,
        exact_product::<f64>,
        exact_product::<f32>,
        exact_product::<F64>,
        exact_product::<F32>,
        exact_product::<F16>,
        exact_product::<Bf16>,
        exact_product::<Bf8>,
        exact_product::<F8>,
        exact_product::<Bf4>,
        exact_product::<F4>,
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
