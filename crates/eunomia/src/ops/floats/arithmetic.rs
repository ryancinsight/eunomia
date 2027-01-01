//! Arithmetic implementations for the float representations.

mod integer;
mod primitive;
mod reduced;

// Shared kernels used by the scalar trait implementations.
pub(crate) use integer::{
    dot_digits, dot_pieces, double_word_total, exact_dot, exact_dot_remainder, exact_sum,
    finite_complex_quotient, floor, fused_limbs, fused_sum, sum_pieces, window_digits,
};

pub use integer::positive_scaled_product_ratio;
