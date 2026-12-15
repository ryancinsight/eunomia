//! Range-safe kernels for the component types owned by the scalar provider.
//!
//! [`dispatch`] selects the concrete kernel for a component type. The
//! operator kernels live in one module each: [`product`](mod@product), the
//! floating [`float_quotient`](mod@float_quotient) (with [`reduced`]
//! destination rounding and the [`smith`] fallback),
//! [`integer_quotient`](mod@integer_quotient), and the principal [`sqrt`].

mod dispatch;
mod float_quotient;
mod integer_quotient;
mod product;
mod reduced;
mod smith;
mod sqrt;

pub(super) use float_quotient::float_quotient;
pub(super) use integer_quotient::integer_quotient;
pub(super) use product::{exact_product, product};
pub(crate) use sqrt::principal_sqrt;
