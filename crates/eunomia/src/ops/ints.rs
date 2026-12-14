//! Operators of the integer wrappers `I8`, `I16` and `I32`.
//!
//! `+`, `-`, `*`, `/`, `%` and unary `-` are modular (two's-complement
//! wrapping) in every build profile, so `MIN / -1` is `MIN` and `MIN % -1` is
//! `0`. A zero divisor panics, exactly as for the primitive integers.

use crate::types::{I16, I32, I8};

macro_rules! impl_integer_arithmetic {
    ($t:ident, $inner:ty) => {
        impl core::ops::Add for $t {
            type Output = Self;
            #[inline(always)]
            fn add(self, rhs: Self) -> Self {
                Self(self.0.wrapping_add(rhs.0))
            }
        }
        impl core::ops::AddAssign for $t {
            #[inline(always)]
            fn add_assign(&mut self, rhs: Self) {
                self.0 = self.0.wrapping_add(rhs.0);
            }
        }
        impl core::ops::Sub for $t {
            type Output = Self;
            #[inline(always)]
            fn sub(self, rhs: Self) -> Self {
                Self(self.0.wrapping_sub(rhs.0))
            }
        }
        impl core::ops::SubAssign for $t {
            #[inline(always)]
            fn sub_assign(&mut self, rhs: Self) {
                self.0 = self.0.wrapping_sub(rhs.0);
            }
        }
        impl core::ops::Mul for $t {
            type Output = Self;
            #[inline(always)]
            fn mul(self, rhs: Self) -> Self {
                Self(self.0.wrapping_mul(rhs.0))
            }
        }
        impl core::ops::MulAssign for $t {
            #[inline(always)]
            fn mul_assign(&mut self, rhs: Self) {
                self.0 = self.0.wrapping_mul(rhs.0);
            }
        }
        impl core::ops::Div for $t {
            type Output = Self;
            /// Wrapping quotient, the same modular contract as `+`, `-` and
            /// `*`: `MIN / -1` wraps to `MIN`.
            ///
            /// # Panics
            ///
            /// Panics when `rhs` is zero, in every build profile, as the
            /// primitive integers do. A zero divisor has no quotient and an
            /// integer has no NaN to carry the error, so a fabricated value
            /// would be indistinguishable from a real result. Use
            /// [`NumericElement::checked_div`](crate::NumericElement::checked_div)
            /// for a total form.
            #[inline(always)]
            fn div(self, rhs: Self) -> Self {
                Self(self.0.wrapping_div(rhs.0))
            }
        }
        impl core::ops::DivAssign for $t {
            /// Wrapping quotient in place; see [`Div`](core::ops::Div).
            ///
            /// # Panics
            ///
            /// Panics when `rhs` is zero.
            #[inline(always)]
            fn div_assign(&mut self, rhs: Self) {
                self.0 = self.0.wrapping_div(rhs.0);
            }
        }
        impl core::ops::Rem for $t {
            type Output = Self;
            /// Wrapping remainder: `MIN % -1` is `0`, consistent with the
            /// wrapping quotient.
            ///
            /// # Panics
            ///
            /// Panics when `rhs` is zero, in every build profile.
            #[inline(always)]
            fn rem(self, rhs: Self) -> Self {
                Self(self.0.wrapping_rem(rhs.0))
            }
        }
        impl core::ops::RemAssign for $t {
            /// Wrapping remainder in place; see [`Rem`](core::ops::Rem).
            ///
            /// # Panics
            ///
            /// Panics when `rhs` is zero.
            #[inline(always)]
            fn rem_assign(&mut self, rhs: Self) {
                self.0 = self.0.wrapping_rem(rhs.0);
            }
        }
        impl core::ops::Neg for $t {
            type Output = Self;
            #[inline(always)]
            fn neg(self) -> Self {
                Self(self.0.wrapping_neg())
            }
        }
    };
}

impl_integer_arithmetic!(I8, i8);
impl_integer_arithmetic!(I16, i16);
impl_integer_arithmetic!(I32, i32);
