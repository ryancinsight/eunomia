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

        /// The correctly rounded complex product `left·right` as
        /// `[re, im]`: `a₀b₀ − a₁b₁ − 0` and `a₀b₁ + a₁b₀ − 0`, each rounded
        /// once. `negative_zero` is the format's `-0`, the product's addend.
        /// The native formats override it with one whole-product kernel
        /// (#353), statically dispatched, with the same bits.
        #[inline(always)]
        fn component_product(left: [Self; 2], right: [Self; 2], negative_zero: Self) -> [Self; 2]
        where
            Self: Copy,
        {
            [
                Self::component_fmadd::<true>(left, right, negative_zero),
                Self::component_fmadd::<false>(left, [right[1], right[0]], negative_zero),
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
mod unit;

pub use count::{CountRangeError, TryFromCount};
pub use field::{ComplexField, RealField};
pub(crate) use float::root;
pub use float::FloatElement;
pub use numeric::NumericElement;
pub use real::RealElement;
pub use unit::UnitScalar;
