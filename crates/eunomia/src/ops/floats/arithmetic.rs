//! Arithmetic implementations for the float representations.

mod integer;
mod primitive;
mod reduced;

// Shared kernels used by the scalar trait implementations.
pub(crate) use integer::{finite_complex_quotient, floor, fused_limbs, fused_sum};

pub use integer::positive_scaled_product_ratio;
