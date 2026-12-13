//! Type-erased selection of the concrete component kernel.

use core::any::Any;

use super::super::Complex;

/// Safe dispatch for the generic operators. Each type check is a constant
/// comparison after monomorphization. Unknown components keep scalar arithmetic.
///
/// The upcasts to `&dyn Any` use coercion sites rather than `as`: the cast
/// gate counts every `as`, and an unsized coercion expresses the same
/// erasable conversion with no rounding or wrapping semantics to audit.
#[inline(always)]
pub(super) fn for_component<T: Any + Clone, C: Any + Copy>(
    left: &Complex<T>,
    right: &Complex<T>,
    op: impl FnOnce(Complex<C>, Complex<C>) -> Complex<C>,
) -> Option<Complex<T>> {
    let left_any: &dyn Any = left;
    let right_any: &dyn Any = right;
    let left = *left_any.downcast_ref::<Complex<C>>()?;
    let right = *right_any.downcast_ref::<Complex<C>>()?;
    let result = op(left, right);
    let result_any: &dyn Any = &result;
    result_any.downcast_ref::<Complex<T>>().cloned()
}
