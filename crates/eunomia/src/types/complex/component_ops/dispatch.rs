//! Type-erased selection of the concrete component kernel.
//!
//! The complex operators are generic over any component type, so the kernel
//! for a component the crate owns is chosen by the component's type at run
//! time. Each arm costs one `Any` downcast of the operand pair, and only
//! where the component sizes agree: in an unoptimized build every downcast
//! is a few calls, and a `Complex<i32>` product used to pay for ten failed
//! arms before its own.

use core::{any::Any, mem::size_of};

use super::super::Complex;

/// Replaces `operands[0]` with `kernel(operands[0], operands[1])` and returns
/// `true` when the component type is `C`; otherwise leaves the operands as
/// they are and returns `false`. Safe: the pair is downcast once, in place,
/// and the result is written back through the same typed reference, so no
/// value changes type and none is cloned.
///
/// The size comparison is a constant after monomorphization: a component of
/// another size cannot be `C`, and its arm costs no downcast. The upcast to
/// `&mut dyn Any` uses a coercion site rather than `as`: the cast gate counts
/// every `as`, and an unsized coercion expresses the same erasable conversion
/// with no rounding or wrapping semantics to audit.
#[inline(always)]
pub(super) fn for_component<T: Any, C: Any + Copy>(
    operands: &mut [Complex<T>; 2],
    kernel: fn(Complex<C>, Complex<C>) -> Complex<C>,
) -> bool {
    if const { size_of::<C>() != size_of::<T>() } {
        return false;
    }
    let erased: &mut dyn Any = operands;
    let Some([left, right]) = erased.downcast_mut::<[Complex<C>; 2]>() else {
        return false;
    };
    *left = kernel(*left, *right);
    true
}

/// Whether the first kernel whose component type matches ran (its result in
/// `operands[0]`). Use it as the whole body of a dispatch function: each arm
/// is an early `return`, so the arms after the match cost nothing. An
/// `Option::or_else` chain is one call per remaining arm in an unoptimized
/// build even after a match.
macro_rules! first_component {
    ($operands:expr, $($kernel:expr),+ $(,)?) => {{
        let operands = $operands;
        $(
            if super::dispatch::for_component(operands, $kernel) {
                return true;
            }
        )+
        false
    }};
}

pub(super) use first_component;
