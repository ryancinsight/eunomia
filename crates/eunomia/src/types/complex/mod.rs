//! Complex number — the SSOT vocabulary type for `re + im·i`, replacing the
//! third-party `num_complex::Complex` across the Atlas stack
//! (leto, hephaestus, coeus).
//!
//! Layout-compatible (`#[repr(C)]` `{ re, im }`) and `bytemuck`-friendly, so
//! values round-trip through GPU device buffers and FFI boundaries identically
//! to `num_complex::Complex`. (The `Pod`/`Zeroable` impls live in the parent
//! `types` module alongside the other scalar types.)
//!
//! Operators live in [`ops`]; the floating-point surface in [`float`].

mod component_ops;
mod consts;
mod float;

pub(crate) use component_ops::principal_sqrt;
#[cfg(feature = "numpy")]
mod numpy_element;
mod ops;
mod reduce;

/// A complex number `re + im·i`.
///
/// A minimal `#[repr(C)]` pair of real/imaginary components carrying the
/// arithmetic and trait surface the numeric stack relies on. Arithmetic is
/// defined field-wise (`Add`/`Sub`/`Neg`) and by the complex product/quotient
/// (`Mul`/`Div`), generic over the component scalar `T`. The complex-by-complex
/// operators accept `'static` components. Floating-point products use the
/// ordinary formula `(ac − bd) + (ad + bc)i`, rounding each real product, as
/// `num_complex` and the FFT libraries do; [`Complex::mul_correctly_rounded`]
/// rounds each component once from its exact value instead. Quotients select
/// range-safe kernels for the supported primitives and Eunomia storage types.
/// Other component types use their own scalar operators.
/// Primitive integer products widen intermediates and apply the primitive
/// overflow-checking policy if a final component is out of range.
/// Primitive integer quotients truncate toward zero. They panic on zero divisors
/// and out-of-range components, including negative unsigned results.
/// The signed wrapping components (`I8`, `I16`, `I32`) wrap each out-of-range
/// quotient component and panic on a zero divisor, as their scalar `/` does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(C)]
pub struct Complex<T> {
    /// Real part.
    pub re: T,
    /// Imaginary part.
    pub im: T,
}

/// A single-precision complex number, `Complex<f32>` (mirrors
/// `num_complex::Complex32`).
pub type Complex32 = Complex<f32>;

/// A double-precision complex number, `Complex<f64>` (mirrors
/// `num_complex::Complex64`).
pub type Complex64 = Complex<f64>;

impl<T> Complex<T> {
    /// Construct from real and imaginary parts.
    #[inline(always)]
    pub const fn new(re: T, im: T) -> Self {
        Self { re, im }
    }

    /// Borrow the real part.
    #[inline(always)]
    pub const fn re(&self) -> &T {
        &self.re
    }

    /// Borrow the imaginary part.
    #[inline(always)]
    pub const fn im(&self) -> &T {
        &self.im
    }
}

impl From<f32> for Complex32 {
    #[inline(always)]
    fn from(value: f32) -> Self {
        Self::new(value, 0.0)
    }
}

impl From<f64> for Complex64 {
    #[inline(always)]
    fn from(value: f64) -> Self {
        Self::new(value, 0.0)
    }
}

impl<T: core::fmt::Display> core::fmt::Display for Complex<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}+{}i", self.re, self.im)
    }
}

#[cfg(test)]
mod tests {
    use super::{Complex32, Complex64};

    #[test]
    fn from_real_scalar_sets_zero_imaginary() {
        let a: Complex32 = 2.5_f32.into();
        assert_eq!(a, Complex32::new(2.5, 0.0));

        let b: Complex64 = (-1.25_f64).into();
        assert_eq!(b, Complex64::new(-1.25, 0.0));
    }
}
