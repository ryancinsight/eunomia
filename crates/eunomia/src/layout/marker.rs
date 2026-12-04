//! Byte-layout marker traits — eunomia's native `Zeroable`/`Pod` vocabulary.
//!
//! These are the datatype-law statement of "which representations are safe to
//! reinterpret as bytes", owned here rather than borrowed from `bytemuck`. They
//! are `unsafe` marker traits (the compiler cannot verify the layout facts they
//! assert); every impl carries a `// SAFETY:` justification, and the scalar
//! wrappers' `const _` size/alignment assertions ([`crate::types`]) pin the
//! layout the impls rely on. Eunomia-owned types also implement
//! `bytemuck::{Pod, Zeroable}` here for GPU/FFI boundaries that fix that
//! contract; those foreign impls are gated behind the default-on `bytemuck`
//! feature, so a consumer that disables default features leaves the bridge
//! package out of Eunomia's own dependency graph unless it enables that
//! feature. A consumer that declares `bytemuck` itself keeps that edge, with
//! or without the feature.

use crate::types::{Bf16, Bf4, Bf8, Complex, F16, F32, F4, F64, F8, I16, I32, I8};

/// A type whose all-zero bit pattern is a valid, inhabited value.
///
/// # Safety
/// The all-zeroes bit pattern must be a valid value of `Self`. This excludes
/// types with a validity niche at zero (e.g. `NonZeroU32`, `&T`).
pub unsafe trait Zeroable: Sized {
    /// Returns a value of `Self` with every byte set to zero.
    #[inline]
    #[must_use]
    fn zeroed() -> Self {
        // SAFETY: `Self: Zeroable` guarantees the all-zero pattern is valid.
        unsafe { core::mem::zeroed() }
    }
}

/// Plain-old-data: any bit pattern of `size_of::<Self>()` bytes is a valid
/// `Self`, and the type carries no padding or invalid representations, so it can
/// be freely reinterpreted to and from bytes.
///
/// # Safety
/// - `Self` is inhabited and `Copy`.
/// - Every bit pattern of `size_of::<Self>()` bytes is a valid `Self`.
/// - `Self` contains no padding bytes, no interior mutability, and no pointers
///   or references.
///
/// The optional `derive` feature exports the [`Pod`] and [`Zeroable`] derive
/// macros beside these native marker traits.
#[cfg_attr(
    feature = "derive",
    doc = "A padded C representation cannot derive `Pod`, even when it separately\n\
           derives [`Zeroable`] and `Copy`:\n\
           \n\
           ```compile_fail\n\
           use eunomia::{Pod, Zeroable};\n\
           \n\
           #[repr(C)]\n\
           #[derive(Clone, Copy, Zeroable)]\n\
           #[derive(Pod)]\n\
           struct PaddedParameters {\n\
               tag: u8,\n\
               count: u32,\n\
           }\n\
           ```"
)]
#[cfg_attr(
    not(feature = "derive"),
    doc = "Without the `derive` feature the `Pod` derive macro is not exported,\n\
           so a derived implementation cannot be written:\n\
           \n\
           ```compile_fail\n\
           use eunomia::{Pod, Zeroable};\n\
           \n\
           #[repr(transparent)]\n\
           #[derive(Clone, Copy, Pod)]\n\
           struct Parameters(u32);\n\
           \n\
           // SAFETY: the transparent `u32` representation has no padding and no\n\
           // invalid bit patterns, so every bit pattern of `Parameters` is valid.\n\
           unsafe impl Zeroable for Parameters {}\n\
           ```"
)]
pub unsafe trait Pod: Zeroable + Copy + 'static {}

macro_rules! impl_layout_markers {
    ($($t:ty),* $(,)?) => {$(
        // SAFETY: a primitive or `#[repr(transparent)]`/`#[repr(C)]` wrapper over
        // one with no invalid bit patterns, no padding, and no interior
        // mutability; all-zeroes is a valid value.
        unsafe impl Zeroable for $t {}
        // SAFETY: see the `Zeroable` impl; additionally `Copy + 'static`.
        unsafe impl Pod for $t {}
        // SAFETY: the same representation proof satisfies bytemuck's marker
        // contract; the type is owned by Eunomia and layout-asserted below.
        #[cfg(feature = "bytemuck")]
        unsafe impl bytemuck::Zeroable for $t {}
        // SAFETY: see the `bytemuck::Zeroable` impl; additionally `Copy + 'static`.
        #[cfg(feature = "bytemuck")]
        unsafe impl bytemuck::Pod for $t {}
    )*};
}

macro_rules! impl_pod {
    ($($t:ty),* $(,)?) => {$(
        // SAFETY: primitive scalar types have no invalid bit patterns or
        // padding, and all-zeroes is a valid value.
        unsafe impl Zeroable for $t {}
        // SAFETY: see the `Zeroable` impl; primitive scalars are `Copy + 'static`.
        unsafe impl Pod for $t {}
    )*};
}

// Primitive scalars. `bool`/`char` are intentionally excluded — they have
// invalid bit patterns and are therefore not `Pod`.
impl_pod!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, f32, f64);

// SAFETY: arrays are contiguous repetitions of their element representation;
// a zeroable element makes every array element valid at zeroes.
unsafe impl<T: Zeroable, const N: usize> Zeroable for [T; N] {}
// SAFETY: see the `Zeroable` impl; a `Pod` element has no padding or invalid
// bit patterns, so the repeated array representation has the same properties.
unsafe impl<T: Pod, const N: usize> Pod for [T; N] {}

// eunomia scalar wrappers (`#[repr(transparent)]`, layout pinned in `types`).
impl_layout_markers!(F16, F32, F64, Bf16, Bf8, Bf4, F8, F4, I8, I16, I32);

// SAFETY: `Complex<T>` is `#[repr(C)]` with two `T` fields, so its all-zero
// pattern is valid, and it is padding-free plain-old-data, exactly when `T` is.
unsafe impl<T: Zeroable> Zeroable for Complex<T> {}
unsafe impl<T: Pod> Pod for Complex<T> {}
// SAFETY: `Complex<T>` is `#[repr(C)]` with two `T` fields, so its all-zero
// pattern is valid, and it is padding-free plain-old-data, exactly when `T` is.
#[cfg(feature = "bytemuck")]
unsafe impl<T: bytemuck::Zeroable> bytemuck::Zeroable for Complex<T> {}
#[cfg(feature = "bytemuck")]
unsafe impl<T: bytemuck::Pod> bytemuck::Pod for Complex<T> {}
