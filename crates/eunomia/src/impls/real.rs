//! `RealElement` impls for every shipped element type except `Complex`.

use crate::convert::{Finite, Ieee};
use crate::ops::{fused_limbs, fused_sum};
use crate::traits::{private::ComplexComponent, NumericElement, RealElement};
use crate::types::{Bf16, Bf4, Bf8, F16, F32, F4, F64, F8, I16, I32, I8};

macro_rules! impl_integer_components {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl RealElement for $ty {}

            impl ComplexComponent for $ty {
                #[inline]
                fn component_fmadd<const SUBTRACT: bool>(
                    [first, second]: [Self; 2],
                    [first_factor, second_factor]: [Self; 2],
                    addend: Self,
                ) -> Self {
                    let second = if SUBTRACT {
                        <Self as NumericElement>::ZERO.wrapping_sub(second)
                    } else {
                        second
                    };
                    second.scalar_fmadd(second_factor, first.scalar_fmadd(first_factor, addend))
                }
            }
        )+
    };
}

impl_integer_components!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, I8, I16, I32);

macro_rules! impl_float_component {
    ($ty:ty, $policy:ty, $exponent:literal, $fraction:literal, $encode:expr, $decode:expr) => {
        impl RealElement for $ty {}

        impl ComplexComponent for $ty {
            #[inline]
            fn component_fmadd<const SUBTRACT: bool>(
                left: [Self; 2],
                right: [Self; 2],
                addend: Self,
            ) -> Self {
                $decode(fused_sum::<
                    $policy,
                    $exponent,
                    $fraction,
                    { fused_limbs($exponent, $fraction) },
                    SUBTRACT,
                    _,
                >(
                    left.map($encode), right.map($encode), $encode(addend)
                ))
            }
        }
    };
}

impl_float_component!(f32, Ieee, 8, 23, f32::to_bits, f32::from_bits);
impl_float_component!(f64, Ieee, 11, 52, f64::to_bits, f64::from_bits);
impl_float_component!(
    F32,
    Ieee,
    8,
    23,
    |value: F32| value.0.to_bits(),
    |bits| F32(f32::from_bits(bits))
);
impl_float_component!(F64, Ieee, 11, 52, |value: F64| value.0.to_bits(), |bits| {
    F64(f64::from_bits(bits))
});
impl_float_component!(F16, Ieee, 5, 10, |value: F16| value.0, F16);
impl_float_component!(Bf16, Ieee, 8, 7, |value: Bf16| value.0, Bf16);
impl_float_component!(Bf8, Ieee, 5, 2, |value: Bf8| value.0, Bf8);
impl_float_component!(Bf4, Finite, 2, 1, |value: Bf4| value.0, Bf4);
impl_float_component!(F8, Finite, 4, 3, |value: F8| value.0, F8);
impl_float_component!(F4, Finite, 3, 0, |value: F4| value.0, F4);
