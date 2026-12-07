//! Range-safe kernels for the component types owned by the scalar provider.

use core::{
    any::Any,
    ops::{Add, Mul, Neg, Sub},
};

use crate::{
    impls::complex_integer, Bf16, Bf4, Bf8, FloatElement, NumericElement, F16, F32, F4, F64, F8,
    I16, I32, I8,
};

use super::{ops::scalar_product, Complex};

/// Safe dispatch for the generic operators. Each type check is a constant
/// comparison after monomorphization. Unknown components keep scalar arithmetic.
#[inline(always)]
fn for_component<T: Any + Clone, C: Any + Copy>(
    left: &Complex<T>,
    right: &Complex<T>,
    op: impl FnOnce(Complex<C>, Complex<C>) -> Complex<C>,
) -> Option<Complex<T>> {
    let left = *(left as &dyn Any).downcast_ref::<Complex<C>>()?;
    let right = *(right as &dyn Any).downcast_ref::<Complex<C>>()?;
    let result = op(left, right);
    (&result as &dyn Any).downcast_ref::<Complex<T>>().cloned()
}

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
pub(super) fn product<T: Any + Clone>(left: &Complex<T>, right: &Complex<T>) -> Option<Complex<T>> {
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

#[inline]
pub(super) fn integer_quotient<T: Any + Clone>(
    left: &Complex<T>,
    right: &Complex<T>,
) -> Option<Complex<T>> {
    for_component(left, right, complex_integer::signed_div::<i8>)
        .or_else(|| for_component(left, right, complex_integer::signed_div::<i16>))
        .or_else(|| for_component(left, right, complex_integer::signed_div::<i32>))
        .or_else(|| for_component(left, right, complex_integer::signed_div::<i64>))
        .or_else(|| for_component(left, right, complex_integer::signed_div_i128))
        .or_else(|| for_component(left, right, complex_integer::signed_div::<isize>))
        .or_else(|| for_component(left, right, complex_integer::unsigned_div::<u8>))
        .or_else(|| for_component(left, right, complex_integer::unsigned_div::<u16>))
        .or_else(|| for_component(left, right, complex_integer::unsigned_div::<u32>))
        .or_else(|| for_component(left, right, complex_integer::unsigned_div::<u64>))
        .or_else(|| for_component(left, right, complex_integer::unsigned_div::<u128>))
        .or_else(|| for_component(left, right, complex_integer::unsigned_div::<usize>))
        .or_else(|| {
            for_component(left, right, |a, b| {
                complex_integer::wrapping_div(a, b, |q| I8(q as i8))
            })
        })
        .or_else(|| {
            for_component(left, right, |a, b| {
                complex_integer::wrapping_div(a, b, |q| I16(q as i16))
            })
        })
        .or_else(|| {
            for_component(left, right, |a, b| {
                complex_integer::wrapping_div(a, b, |q| I32(q as i32))
            })
        })
}
