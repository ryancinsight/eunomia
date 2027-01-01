//! Arithmetic implementations for the float representations.
//!
//! The exact integer kernels under [] own every operator; the
//! earlier f32-mediated implementations are superseded by them.

mod arithmetic;

pub(crate) use arithmetic::{
    dot_digits, dot_pieces, double_word_total, exact_dot, exact_dot_remainder, exact_sum,
    finite_complex_quotient, floor, fused_limbs, fused_sum, sum_pieces, window_digits,
};

pub use arithmetic::positive_scaled_product_ratio;
