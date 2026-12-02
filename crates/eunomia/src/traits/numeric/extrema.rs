//! Operand selection shared by the real-scalar extrema defaults.

use super::NumericElement;

#[inline(always)]
pub(super) fn select<T: NumericElement, const MAXIMUM: bool>(left: T, right: T) -> T {
    if left.is_nan() {
        return right;
    }
    if right.is_nan() {
        return left;
    }
    if left == T::ZERO && right == T::ZERO {
        let negative = left.bitand(T::SIGN_MASK).count_ones() != 0;
        return if negative == MAXIMUM { right } else { left };
    }
    let take_left = if MAXIMUM {
        left >= right
    } else {
        left <= right
    };
    if take_left {
        left
    } else {
        right
    }
}
