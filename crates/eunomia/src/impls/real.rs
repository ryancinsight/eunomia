//! `RealElement` impls for every shipped element type except `Complex`.

use super::native_dot;
use super::native_fused::{binary32, binary64, product};
use crate::convert::{Finite, Ieee};
use crate::layout::cast_slice;
use crate::ops::{
    dot_digits, dot_pieces, exact_dot, exact_sum, fused_limbs, fused_sum, sum_pieces, window_digits,
};
use crate::traits::{private::ComplexComponent, FloatElement, NumericElement, RealElement};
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

                #[inline]
                fn component_dot(left: &[Self], right: &[Self]) -> Self {
                    left.iter()
                        .zip(right)
                        .fold(<Self as NumericElement>::ZERO, |sum, (&a, &b)| {
                            sum.wrapping_add(a.wrapping_mul(b))
                        })
                }

                #[inline]
                fn component_sum(values: &[Self]) -> Self {
                    values
                        .iter()
                        .fold(<Self as NumericElement>::ZERO, |sum, &value| sum.wrapping_add(value))
                }

                fn component_narrow(_: f64) -> Self {
                    unreachable!("integer complex roots are exact")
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

            #[inline]
            fn component_dot(left: &[Self], right: &[Self]) -> Self {
                impl_float_component!(@dot $ty, $policy, $exponent, $fraction, $encode, $decode)(
                    left, right,
                )
            }

            #[inline]
            fn component_sum(values: &[Self]) -> Self {
                impl_float_component!(@sum $ty, $policy, $exponent, $fraction, $encode, $decode)(
                    values,
                )
            }

            #[inline(always)]
            fn component_narrow(value: f64) -> Self {
                <Self as FloatElement>::from_f64(value)
            }
        }
    };
    // The native formats try the certified error-free path first and take the
    // exact accumulator only when it cannot certify the rounding (#349). The
    // anonymous constant scopes each format's out-of-line exact kernel.
    (@native $ty:ty, $kernel:ident, $exponent:literal, $fraction:literal) => {
        const _: () = {
            impl RealElement for $ty {}

            impl ComplexComponent for $ty {
                #[inline]
                fn component_fmadd<const SUBTRACT: bool>(
                    left: [Self; 2],
                    right: [Self; 2],
                    addend: Self,
                ) -> Self {
                    // A `match`, not `unwrap_or_else`: the combinator and its
                    // closure are two calls in an unoptimized build.
                    match $kernel::certified_fmadd::<SUBTRACT>(left, right, addend) {
                        Some(result) => result,
                        None => exact_kernel::<SUBTRACT>(left, right, addend),
                    }
                }

                // The certified error-free kernel first, the long accumulator
                // when it cannot place the rounding (#316). An empty input is
                // `+0` without either.
                #[inline]
                fn component_dot(left: &[Self], right: &[Self]) -> Self {
                    if left.is_empty() {
                        return 0.0;
                    }
                    match native_dot::$kernel::certified_dot(left, right) {
                        Some(result) => result,
                        None => impl_float_component!(
                            @dot $ty, Ieee, $exponent, $fraction, <$ty>::to_bits, <$ty>::from_bits
                        )(left, right),
                    }
                }

                #[inline]
                fn component_sum(values: &[Self]) -> Self {
                    if values.is_empty() {
                        return 0.0;
                    }
                    match native_dot::$kernel::sum(values) {
                        Some(result) => result,
                        None => impl_float_component!(
                            @sum $ty, Ieee, $exponent, $fraction, <$ty>::to_bits, <$ty>::from_bits
                        )(values),
                    }
                }

                #[inline(always)]
                fn component_narrow(value: f64) -> Self {
                    <Self as FloatElement>::from_f64(value)
                }

                // Always inlined: its one caller per format is the correctly
                // rounded product kernel behind `mul_correctly_rounded`, and a
                // call here would
                // copy the operands again in an unoptimized build and reload
                // the kernel's constants on every product in an optimized one.
                #[inline(always)]
                fn component_product(
                    left: [Self; 2],
                    right: [Self; 2],
                    zero: Self,
                ) -> [Self; 2] {
                    let [first, second] = right;
                    // A product's addend is `-0` (#353): the whole-product
                    // kernel certifies both components at once and marks a
                    // component it cannot place as NaN, never a certified
                    // value. Only that component takes the per-component
                    // path; the other keeps the kernel's work. Unoptimized
                    // builds keep the shared-split kernel below, whose
                    // statement macros cost about 30% less there than the
                    // whole-product kernel's calls; both give the same bits.
                    // Unit tests take it in every build, so the debug sweeps
                    // check this dispatch too.
                    let whole = cfg!(test) || !cfg!(debug_assertions);
                    if whole && zero.to_bits() == (-0.0 as $ty).to_bits() {
                        let [re, im] = product::$kernel(left, right);
                        let re = if re == re {
                            re
                        } else {
                            uncertified::<true>(left, right, zero)
                        };
                        let im = if im == im {
                            im
                        } else {
                            uncertified::<false>(left, [second, first], zero)
                        };
                        return [re, im];
                    }
                    let [re, im] = $kernel::certified_product(left, right, zero);
                    [
                        match re {
                            Some(re) => re,
                            None => exact_kernel::<true>(left, right, zero),
                        },
                        match im {
                            Some(im) => im,
                            None => exact_kernel::<false>(left, [second, first], zero),
                        },
                    ]
                }
            }

            /// A product component the whole-product kernel left uncertified:
            /// the per-component certificate, then the exact kernel. Out of
            /// line, so the whole-product path stays small in a product loop.
            #[cold]
            #[inline(never)]
            fn uncertified<const SUBTRACT: bool>(
                left: [$ty; 2],
                right: [$ty; 2],
                zero: $ty,
            ) -> $ty {
                <$ty as ComplexComponent>::component_fmadd::<SUBTRACT>(left, right, zero)
            }

            /// The exact kernel, kept out of line so the certified path stays
            /// small at every call site.
            #[cold]
            #[inline(never)]
            fn exact_kernel<const SUBTRACT: bool>(
                left: [$ty; 2],
                right: [$ty; 2],
                addend: $ty,
            ) -> $ty {
                impl_float_component!(
                    @exact $ty, Ieee, $exponent, $fraction, <$ty>::to_bits, <$ty>::from_bits
                )(left, right, addend)
            }
        };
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
    (@dot $ty:ty, $policy:ty, $exponent:literal, $fraction:literal, $encode:expr, $decode:expr) => {
        |left: &[$ty], right: &[$ty]| -> $ty {
            $decode(
                exact_dot::<
                    $policy,
                    $exponent,
                    $fraction,
                    { dot_digits($exponent, $fraction) },
                    { dot_pieces($fraction) },
                    { window_digits(dot_digits($exponent, $fraction), dot_pieces($fraction)) },
                    $ty,
                >(left, right, |value: $ty| u64::from($encode(value)))
                .try_into()
                .expect("invariant: encoding fits storage"),
            )
        }
    };
    (@sum $ty:ty, $policy:ty, $exponent:literal, $fraction:literal, $encode:expr, $decode:expr) => {
        |values: &[$ty]| -> $ty {
            $decode(
                exact_sum::<
                    $policy,
                    $exponent,
                    $fraction,
                    { dot_digits($exponent, $fraction) },
                    { sum_pieces($fraction) },
                    { window_digits(dot_digits($exponent, $fraction), sum_pieces($fraction)) },
                    $ty,
                >(values, |value: $ty| u64::from($encode(value)))
                .try_into()
                .expect("invariant: encoding fits storage"),
            )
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
                // Destructured, not `array::map`: the map and its closure are
                // calls in an unoptimized build.
                let ([a0, a1], [b0, b1]) = (left, right);
                $ty(<$native>::component_fmadd::<SUBTRACT>(
                    [a0.0, a1.0],
                    [b0.0, b1.0],
                    addend.0,
                ))
            }

            #[inline(always)]
            fn component_product(left: [Self; 2], right: [Self; 2], zero: Self) -> [Self; 2] {
                let ([a0, a1], [b0, b1]) = (left, right);
                let [re, im] = <$native>::component_product([a0.0, a1.0], [b0.0, b1.0], zero.0);
                [$ty(re), $ty(im)]
            }

            #[inline]
            fn component_dot(left: &[Self], right: &[Self]) -> Self {
                // `#[repr(transparent)]`: the same slice of native values.
                $ty(<$native>::component_dot(cast_slice(left), cast_slice(right)))
            }

            #[inline]
            fn component_sum(values: &[Self]) -> Self {
                $ty(<$native>::component_sum(cast_slice(values)))
            }

            #[inline(always)]
            fn component_narrow(value: f64) -> Self {
                <Self as FloatElement>::from_f64(value)
            }
        }
    };
}

impl_float_component!(@native f32, binary32, 8, 23);
impl_float_component!(@native f64, binary64, 11, 52);
impl_float_component!(@wrapper F32, f32);
impl_float_component!(@wrapper F64, f64);
impl_float_component!(F16, Ieee, 5, 10, |value: F16| value.0, F16);
impl_float_component!(Bf16, Ieee, 8, 7, |value: Bf16| value.0, Bf16);
impl_float_component!(Bf8, Ieee, 5, 2, |value: Bf8| value.0, Bf8);
impl_float_component!(Bf4, Finite, 2, 1, |value: Bf4| value.0, Bf4);
impl_float_component!(F8, Finite, 4, 3, |value: F8| value.0, F8);
impl_float_component!(F4, Finite, 3, 0, |value: F4| value.0, F4);
