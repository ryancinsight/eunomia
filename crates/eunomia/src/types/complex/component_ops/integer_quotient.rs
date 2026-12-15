//! Primitive and wrapping integer complex quotients.

use core::any::Any;

use crate::{impls::complex_integer, I16, I32, I8};

use super::super::Complex;
use super::dispatch::first_component;

/// The quotient of `operands`, into `operands[0]`, when the component type
/// is a primitive or wrapping integer; `false` otherwise.
#[inline]
pub(in crate::types::complex) fn integer_quotient<T: Any>(operands: &mut [Complex<T>; 2]) -> bool {
    first_component!(
        operands,
        complex_integer::signed_div::<i8>,
        complex_integer::signed_div::<i16>,
        complex_integer::signed_div::<i32>,
        complex_integer::signed_div::<i64>,
        complex_integer::signed_div_i128,
        complex_integer::signed_div::<isize>,
        complex_integer::unsigned_div::<u8>,
        complex_integer::unsigned_div::<u16>,
        complex_integer::unsigned_div::<u32>,
        complex_integer::unsigned_div::<u64>,
        complex_integer::unsigned_div::<u128>,
        complex_integer::unsigned_div::<usize>,
        wrapping_quotient8,
        wrapping_quotient16,
        wrapping_quotient32,
    )
}

// Narrow each `i128` quotient lane with two's-complement wrapping: `rem_euclid`
// keeps the same low bits exactly, so the narrowed value fits by construction.
// Named functions, not closures: a closure coerced to a `fn` pointer is called
// through a shim.

fn wrapping_quotient8(a: Complex<I8>, b: Complex<I8>) -> Complex<I8> {
    complex_integer::wrapping_div(a, b, |q| {
        let low = q.rem_euclid(256);
        I8(i8::try_from(if low < 128 { low } else { low - 256 })
            .expect("invariant: value reduced modulo 256 into i8 range"))
    })
}

fn wrapping_quotient16(a: Complex<I16>, b: Complex<I16>) -> Complex<I16> {
    complex_integer::wrapping_div(a, b, |q| {
        let low = q.rem_euclid(65_536);
        I16(i16::try_from(if low < 32_768 { low } else { low - 65_536 })
            .expect("invariant: value reduced modulo 65536 into i16 range"))
    })
}

fn wrapping_quotient32(a: Complex<I32>, b: Complex<I32>) -> Complex<I32> {
    complex_integer::wrapping_div(a, b, |q| {
        let low = q.rem_euclid(4_294_967_296);
        I32(i32::try_from(if low < 2_147_483_648 {
            low
        } else {
            low - 4_294_967_296
        })
        .expect("invariant: value reduced modulo 2^32 into i32 range"))
    })
}
