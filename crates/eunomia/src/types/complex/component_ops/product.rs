//! Complex products: exact fused products for floating components and
//! widened checked products for primitive integers.

use core::{
    any::Any,
    ops::{Add, Mul, Sub},
};

use crate::traits::private::ComplexComponent;
use crate::{
    impls::complex_integer, Bf16, Bf4, Bf8, FloatElement, NumericElement, F16, F32, F4, F64, F8,
};

use super::super::{ops::scalar_product, Complex};
use super::dispatch::first_component;

/// The correctly rounded product through the component kernel. Adding a
/// negative zero preserves the sign of an exact sum of two negative-zero
/// products without changing any nonzero result.
#[inline(always)]
fn rounded_product<T: ComplexComponent + Copy>(
    a: Complex<T>,
    b: Complex<T>,
    negative_zero: T,
) -> Complex<T> {
    let [re, im] = T::component_product([a.re, a.im], [b.re, b.im], negative_zero);
    Complex::new(re, im)
}

#[inline]
fn exact_product<T: FloatElement>(a: Complex<T>, b: Complex<T>) -> Complex<T> {
    rounded_product(a, b, T::from_f32(-0.0))
}

// The native formats name their signed zero as a literal, a constant in every
// build where `from_f32` is a call in an unoptimized one. Named functions, not
// closures: a closure coerced to a `fn` pointer is called through a shim.

fn product_f64(a: Complex<f64>, b: Complex<f64>) -> Complex<f64> {
    rounded_product(a, b, -0.0)
}

fn product_f32(a: Complex<f32>, b: Complex<f32>) -> Complex<f32> {
    rounded_product(a, b, -0.0)
}

fn product_wrapped_f64(a: Complex<F64>, b: Complex<F64>) -> Complex<F64> {
    rounded_product(a, b, F64(-0.0))
}

fn product_wrapped_f32(a: Complex<F32>, b: Complex<F32>) -> Complex<F32> {
    rounded_product(a, b, F32(-0.0))
}

fn product_i128(a: Complex<i128>, b: Complex<i128>) -> Complex<i128> {
    complex_integer::checked_mul_i128(a, b).unwrap_or_else(|| scalar_product(a, b))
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

/// The product of `operands`, into `operands[0]`, when the component type has
/// a kernel here; `false` otherwise.
#[inline]
pub(in crate::types::complex) fn product<T: Any>(operands: &mut [Complex<T>; 2]) -> bool {
    // `f64` first: the most common component pays a single type check.
    first_component!(
        operands,
        product_f64,
        product_f32,
        product_wrapped_f64,
        product_wrapped_f32,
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
        product_i128,
        unsigned_product::<u8>,
        unsigned_product::<u16>,
        unsigned_product::<u32>,
        unsigned_product::<u64>,
        unsigned_product::<u128>,
        unsigned_product::<usize>,
    )
}
