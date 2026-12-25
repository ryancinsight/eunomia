//! Trait impls for the primitive and wrapper scalar types, one trait per leaf
//! module.

mod bessel;
mod compensated;
pub(crate) mod complex_integer;
mod field;
mod native_dot;
mod native_f64;
pub(crate) mod native_fused;
mod primitives;
mod real;
mod unit;
mod wrappers;
