//! Arithmetic implementations for the float representations.
//!
//! The exact integer kernels under [] own every operator; the
//! earlier f32-mediated implementations are superseded by them.

mod arithmetic;

pub(crate) use arithmetic::{finite_complex_quotient, floor, fused_limbs, fused_sum};

pub use arithmetic::positive_scaled_product_ratio;
