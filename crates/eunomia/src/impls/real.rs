//! `RealElement` impls for every shipped element type except `Complex`.

use super::native_fused::{certified_fmadd, certified_product};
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
                impl_float_component!(@exact $ty, $policy, $exponent, $fraction, $encode, $decode)(
                    left, right, addend,
                )
            }
        }
    };
    // The native formats try the certified error-free path first and take the
    // exact accumulator only when it cannot certify the rounding (#349).
    (@native $ty:ty, $exponent:literal, $fraction:literal) => {
        impl RealElement for $ty {}

        impl ComplexComponent for $ty {
            #[inline]
            fn component_fmadd<const SUBTRACT: bool>(
                left: [Self; 2],
                right: [Self; 2],
                addend: Self,
            ) -> Self {
                /// The exact kernel, kept out of line so the certified path
                /// stays small at every call site.
                #[cold]
                #[inline(never)]
                fn exact<const SUBTRACT: bool>(left: [$ty; 2], right: [$ty; 2], addend: $ty) -> $ty {
                    impl_float_component!(
                        @exact $ty, Ieee, $exponent, $fraction, <$ty>::to_bits, <$ty>::from_bits
                    )(left, right, addend)
                }
                certified_fmadd::<Self, SUBTRACT>(left, right, addend)
                    .unwrap_or_else(|| exact::<SUBTRACT>(left, right, addend))
            }

            /// The whole-product kernel, and the per-component path for a
            /// component it cannot certify (#353). Matches rather than
            /// closures, which are calls in an unoptimized build. Always
            /// inlined: called out of line, the `[f64; 2]` operands go
            /// through memory and their 16-byte loads miss store forwarding
            /// of the caller's 8-byte stores, which tripled an `f64` product.
            #[inline(always)]
            fn component_product(
                left: [Self; 2],
                right: [Self; 2],
                negative_zero: Self,
            ) -> [Self; 2] {
                let [re, im] = certified_product(left, right);
                let re = match re {
                    Some(re) => re,
                    None => Self::component_fmadd::<true>(left, right, negative_zero),
                };
                let im = match im {
                    Some(im) => im,
                    None => Self::component_fmadd::<false>(left, [right[1], right[0]], negative_zero),
                };
                [re, im]
            }
        }
    };
    (@exact $ty:ty, $policy:ty, $exponent:literal, $fraction:literal, $encode:expr, $decode:expr) => {
        |left: [$ty; 2], right: [$ty; 2], addend: $ty| -> $ty {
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
    };
    // A storage wrapper shares its native format's body bit for bit.
    (@wrapper $ty:ident, $native:ty) => {
        impl RealElement for $ty {}

        impl ComplexComponent for $ty {
            #[inline]
            fn component_fmadd<const SUBTRACT: bool>(
                left: [Self; 2],
                right: [Self; 2],
                addend: Self,
            ) -> Self {
                $ty(<$native>::component_fmadd::<SUBTRACT>(
                    left.map(|value| value.0),
                    right.map(|value| value.0),
                    addend.0,
                ))
            }

            #[inline(always)]
            fn component_product(
                [a0, a1]: [Self; 2],
                [b0, b1]: [Self; 2],
                negative_zero: Self,
            ) -> [Self; 2] {
                let [re, im] =
                    <$native>::component_product([a0.0, a1.0], [b0.0, b1.0], negative_zero.0);
                [$ty(re), $ty(im)]
            }
        }
    };
}

impl_float_component!(@native f32, 8, 23);
impl_float_component!(@native f64, 11, 52);
impl_float_component!(@wrapper F32, f32);
impl_float_component!(@wrapper F64, f64);
impl_float_component!(F16, Ieee, 5, 10, |value: F16| value.0, F16);
impl_float_component!(Bf16, Ieee, 8, 7, |value: Bf16| value.0, Bf16);
impl_float_component!(Bf8, Ieee, 5, 2, |value: Bf8| value.0, Bf8);
impl_float_component!(Bf4, Finite, 2, 1, |value: Bf4| value.0, Bf4);
impl_float_component!(F8, Finite, 4, 3, |value: F8| value.0, F8);
impl_float_component!(F4, Finite, 3, 0, |value: F4| value.0, F4);
