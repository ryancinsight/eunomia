//! Element trait surface: numeric, float, field, count, and unit capabilities.
//!
//! One trait family per leaf module ([`numeric`], [`float`], [`count`]); the
//! `private::Sealed` supertrait stays here so `crate::traits::private` remains
//! the single sealing point for the whole crate.

pub(crate) mod private {
    pub trait Sealed: Sized {
        fn to_signed_integer(self) -> Option<i128> {
            None
        }

        fn from_signed_integer(_value: i128) -> Option<Self> {
            None
        }
    }

    pub trait ComplexComponent: Sized {
        fn component_fmadd<const SUBTRACT: bool>(
            left: [Self; 2],
            right: [Self; 2],
            addend: Self,
        ) -> Self;

        /// `Σ left[i]·right[i]` rounded once, for slices of equal length:
        /// the kernel behind `RealElement::fused_dot`.
        fn component_dot(left: &[Self], right: &[Self]) -> Self;

        /// `Σ values[i]` rounded once: the kernel behind
        /// `RealElement::fused_sum`.
        fn component_sum(values: &[Self]) -> Self;

        /// Nearest component of a result computed in `f64`, for the complex
        /// square root. Integer components have an exact root of their own
        /// and never reach it.
        fn component_narrow(value: f64) -> Self;

        /// The complex product `[l₀·r₀ - l₁·r₁, l₀·r₁ + l₁·r₀]`, each
        /// component `component_fmadd` with the signed-zero addend `zero`.
        /// The native formats override it to share work between the two.
        #[inline]
        fn component_product(left: [Self; 2], right: [Self; 2], zero: Self) -> [Self; 2]
        where
            Self: Copy,
        {
            let [first, second] = right;
            [
                Self::component_fmadd::<true>(left, right, zero),
                Self::component_fmadd::<false>(left, [second, first], zero),
            ]
        }
    }
}

mod count;
pub(crate) mod digamma;
mod field;
mod float;
mod numeric;
mod real;
pub(crate) mod special;
mod unit;

pub use count::{CountRangeError, TryFromCount};
pub use field::{CompensatedDot, ComplexField, RealField};
pub(crate) use float::root;
pub use float::FloatElement;
pub use numeric::NumericElement;
pub use real::RealElement;
pub use unit::UnitScalar;
