//! Monomorphized arithmetic for reduced binary floating-point formats.

mod add_sub;
mod divide;
mod dot;
mod format;
mod fused;
mod multiply;
mod product_ratio;
mod remainder;
mod unary;

pub(super) use add_sub::{add, sub};
pub(super) use divide::div;
pub(crate) use dot::{
    dot_digits, dot_pieces, double_word_total, exact_dot, exact_dot_remainder, exact_sum,
    sum_pieces, window_digits,
};
pub(crate) use fused::{finite_complex_quotient, fused_limbs, fused_sum};
pub(super) use multiply::mul;
pub(super) use remainder::rem;
pub(crate) use unary::floor;
pub(super) use unary::neg;

pub use product_ratio::positive_scaled_product_ratio;
