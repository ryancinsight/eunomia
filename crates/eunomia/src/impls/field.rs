//! [`RealField`]/[`ComplexField`] impls.
//!
//! `RealField` is implemented per primitive float; `ComplexField` is provided by
//! two blanket impls — one over every [`RealField`] (the real case) and one over
//! every `Complex<RealField>` (the complex case) — so the field surface is
//! defined once per case and fully monomorphizes.

use super::compensated::{dot32, dot64};
use crate::layout::cast_slice;
use crate::traits::{CompensatedDot, ComplexField, FloatElement, NumericElement, RealField};
use crate::types::Complex;
use crate::types::{F32, F64};

impl RealField for f32 {
    const PI: Self = core::f32::consts::PI;
    const TAU: Self = core::f32::consts::TAU;
    const FRAC_PI_2: Self = core::f32::consts::FRAC_PI_2;
    const E: Self = core::f32::consts::E;
    const LN_2: Self = core::f32::consts::LN_2;
    const SQRT_2: Self = core::f32::consts::SQRT_2;
    const EPSILON: Self = f32::EPSILON;

    #[inline]
    fn min_value() -> Self {
        f32::MIN
    }
    #[inline]
    fn max_value() -> Self {
        f32::MAX
    }
    #[inline]
    fn copysign(self, sign: Self) -> Self {
        libm::copysignf(self, sign)
    }
    #[inline]
    fn is_sign_positive(self) -> bool {
        f32::is_sign_positive(self)
    }
    #[inline]
    fn next_up(self) -> Self {
        f32::next_up(self)
    }
    #[inline]
    fn next_down(self) -> Self {
        f32::next_down(self)
    }
    #[inline]
    fn compensated_dot(left: &[Self], right: &[Self]) -> CompensatedDot<Self> {
        assert_eq!(
            left.len(),
            right.len(),
            "compensated_dot: the slices must have equal lengths"
        );
        let (value, tail, bound) = dot32(left, right);
        CompensatedDot { value, tail, bound }
    }
}

impl RealField for f64 {
    const PI: Self = core::f64::consts::PI;
    const TAU: Self = core::f64::consts::TAU;
    const FRAC_PI_2: Self = core::f64::consts::FRAC_PI_2;
    const E: Self = core::f64::consts::E;
    const LN_2: Self = core::f64::consts::LN_2;
    const SQRT_2: Self = core::f64::consts::SQRT_2;
    const EPSILON: Self = f64::EPSILON;

    #[inline]
    fn min_value() -> Self {
        f64::MIN
    }
    #[inline]
    fn max_value() -> Self {
        f64::MAX
    }
    #[inline]
    fn copysign(self, sign: Self) -> Self {
        libm::copysign(self, sign)
    }
    #[inline]
    fn is_sign_positive(self) -> bool {
        f64::is_sign_positive(self)
    }
    #[inline]
    fn next_up(self) -> Self {
        f64::next_up(self)
    }
    #[inline]
    fn next_down(self) -> Self {
        f64::next_down(self)
    }
    #[inline]
    fn bessel_j0(self) -> Self {
        libm::j0(self)
    }
    #[inline]
    fn bessel_j1(self) -> Self {
        libm::j1(self)
    }
    #[inline]
    fn bessel_k0(self) -> Self {
        super::bessel::bessel_k(self, false)
    }
    #[inline]
    fn bessel_k1(self) -> Self {
        super::bessel::bessel_k(self, true)
    }
    #[inline]
    fn compensated_dot(left: &[Self], right: &[Self]) -> CompensatedDot<Self> {
        assert_eq!(
            left.len(),
            right.len(),
            "compensated_dot: the slices must have equal lengths"
        );
        let (value, tail, bound) = dot64(left, right);
        CompensatedDot { value, tail, bound }
    }
}

/// `F32` is transparent over `f32`, so its field is the `f32` field exactly.
impl RealField for F32 {
    const PI: Self = F32(core::f32::consts::PI);
    const TAU: Self = F32(core::f32::consts::TAU);
    const FRAC_PI_2: Self = F32(core::f32::consts::FRAC_PI_2);
    const E: Self = F32(core::f32::consts::E);
    const LN_2: Self = F32(core::f32::consts::LN_2);
    const SQRT_2: Self = F32(core::f32::consts::SQRT_2);
    const EPSILON: Self = F32(f32::EPSILON);

    #[inline]
    fn min_value() -> Self {
        F32(f32::MIN)
    }
    #[inline]
    fn max_value() -> Self {
        F32(f32::MAX)
    }
    #[inline]
    fn copysign(self, sign: Self) -> Self {
        F32(libm::copysignf(self.0, sign.0))
    }
    #[inline]
    fn is_sign_positive(self) -> bool {
        f32::is_sign_positive(self.0)
    }
    #[inline]
    fn next_up(self) -> Self {
        F32(f32::next_up(self.0))
    }
    #[inline]
    fn next_down(self) -> Self {
        F32(f32::next_down(self.0))
    }
    #[inline]
    fn compensated_dot(left: &[Self], right: &[Self]) -> CompensatedDot<Self> {
        assert_eq!(
            left.len(),
            right.len(),
            "compensated_dot: the slices must have equal lengths"
        );
        let (value, tail, bound) = dot32(cast_slice(left), cast_slice(right));
        CompensatedDot {
            value: F32(value),
            tail: F32(tail),
            bound: F32(bound),
        }
    }
}

/// `F64` is transparent over `f64`, so its field is the `f64` field exactly,
/// including the native double-precision `j0`/`j1` overrides.
impl RealField for F64 {
    const PI: Self = F64(core::f64::consts::PI);
    const TAU: Self = F64(core::f64::consts::TAU);
    const FRAC_PI_2: Self = F64(core::f64::consts::FRAC_PI_2);
    const E: Self = F64(core::f64::consts::E);
    const LN_2: Self = F64(core::f64::consts::LN_2);
    const SQRT_2: Self = F64(core::f64::consts::SQRT_2);
    const EPSILON: Self = F64(f64::EPSILON);

    #[inline]
    fn min_value() -> Self {
        F64(f64::MIN)
    }
    #[inline]
    fn max_value() -> Self {
        F64(f64::MAX)
    }
    #[inline]
    fn copysign(self, sign: Self) -> Self {
        F64(libm::copysign(self.0, sign.0))
    }
    #[inline]
    fn is_sign_positive(self) -> bool {
        f64::is_sign_positive(self.0)
    }
    #[inline]
    fn next_up(self) -> Self {
        F64(f64::next_up(self.0))
    }
    #[inline]
    fn next_down(self) -> Self {
        F64(f64::next_down(self.0))
    }
    #[inline]
    fn bessel_j0(self) -> Self {
        F64(libm::j0(self.0))
    }
    #[inline]
    fn bessel_j1(self) -> Self {
        F64(libm::j1(self.0))
    }
    #[inline]
    fn bessel_k0(self) -> Self {
        F64(super::bessel::bessel_k(self.0, false))
    }
    #[inline]
    fn bessel_k1(self) -> Self {
        F64(super::bessel::bessel_k(self.0, true))
    }
    #[inline]
    fn compensated_dot(left: &[Self], right: &[Self]) -> CompensatedDot<Self> {
        assert_eq!(
            left.len(),
            right.len(),
            "compensated_dot: the slices must have equal lengths"
        );
        let (value, tail, bound) = dot64(cast_slice(left), cast_slice(right));
        CompensatedDot {
            value: F64(value),
            tail: F64(tail),
            bound: F64(bound),
        }
    }
}

/// Inherent forwarders for the method names that [`ComplexField`] shares with
/// [`NumericElement`] and [`FloatElement`].
///
/// A real wrapper implements both [`ComplexField`] (through the blanket impl
/// below) and the element traits, so with every trait in scope (for example
/// under `use eunomia::*`) a bare `x.sqrt()` would be ambiguous (E0034).
/// Inherent methods win method resolution before trait lookup, which keeps the
/// call unambiguous. Each forwards to the element-trait implementation, which
/// is also what the [`ComplexField`] impl calls, so there is one kernel.
macro_rules! real_wrapper_method_forwarders {
    ($($wrapper:ident),+ $(,)?) => {$(
        impl $wrapper {
            /// Square root; see [`NumericElement::sqrt`].
            #[inline]
            #[must_use]
            pub fn sqrt(self) -> Self {
                <Self as NumericElement>::sqrt(self)
            }
            /// Natural exponential; see [`FloatElement::exp`].
            #[inline]
            #[must_use]
            pub fn exp(self) -> Self {
                <Self as FloatElement>::exp(self)
            }
            /// Natural logarithm; see [`FloatElement::ln`].
            #[inline]
            #[must_use]
            pub fn ln(self) -> Self {
                <Self as FloatElement>::ln(self)
            }
            /// Real power; see [`FloatElement::powf`].
            #[inline]
            #[must_use]
            pub fn powf(self, n: Self) -> Self {
                <Self as FloatElement>::powf(self, n)
            }
            /// Sine; see [`FloatElement::sin`].
            #[inline]
            #[must_use]
            pub fn sin(self) -> Self {
                <Self as FloatElement>::sin(self)
            }
            /// Cosine; see [`FloatElement::cos`].
            #[inline]
            #[must_use]
            pub fn cos(self) -> Self {
                <Self as FloatElement>::cos(self)
            }
        }
    )+};
}

real_wrapper_method_forwarders!(F32, F64);

/// Real case: every [`RealField`] is a (degenerate) [`ComplexField`] with zero
/// imaginary part; the transcendentals are the real ones.
impl<T: RealField> ComplexField for T {
    type RealPart = T;

    #[inline]
    fn from_real(re: T) -> Self {
        re
    }
    #[inline]
    fn real(self) -> T {
        self
    }
    #[inline]
    fn imaginary(self) -> T {
        <T as NumericElement>::ZERO
    }
    #[inline]
    fn modulus(self) -> T {
        self.abs()
    }
    #[inline]
    fn modulus_squared(self) -> T {
        self * self
    }
    #[inline]
    fn argument(self) -> T {
        // Exactly `atan2(+0, self)`, i.e. `Complex::from_real(self).argument()`,
        // without the call: NaN propagates, and the sign bit (not `< 0`)
        // selects `π`, so `-0` and `-∞` give `π` as C99 `carg` specifies.
        if self.is_nan() {
            self
        } else if self.is_sign_negative() {
            <T as RealField>::PI
        } else {
            <T as NumericElement>::ZERO
        }
    }
    #[inline]
    fn conjugate(self) -> Self {
        self
    }
    #[inline]
    fn scale(self, factor: T) -> Self {
        self * factor
    }
    #[inline]
    fn sqrt(self) -> Self {
        <T as NumericElement>::sqrt(self)
    }
    #[inline]
    fn exp(self) -> Self {
        <T as FloatElement>::exp(self)
    }
    #[inline]
    fn ln(self) -> Self {
        <T as FloatElement>::ln(self)
    }
    #[inline]
    fn powf(self, n: T) -> Self {
        <T as FloatElement>::powf(self, n)
    }
    #[inline]
    fn sin(self) -> Self {
        <T as FloatElement>::sin(self)
    }
    #[inline]
    fn cos(self) -> Self {
        <T as FloatElement>::cos(self)
    }
}

/// Complex case: `Complex<T>` over a real field `T` is a [`ComplexField`] with
/// `RealPart = T`, delegating to the native complex operations.
impl<T: RealField> ComplexField for Complex<T> {
    type RealPart = T;

    #[inline]
    fn from_real(re: T) -> Self {
        Complex::new(re, <T as NumericElement>::ZERO)
    }
    #[inline]
    fn real(self) -> T {
        self.re
    }
    #[inline]
    fn imaginary(self) -> T {
        self.im
    }
    #[inline]
    fn modulus(self) -> T {
        self.norm()
    }
    #[inline]
    fn modulus_squared(self) -> T {
        self.norm_sqr()
    }
    #[inline]
    fn argument(self) -> T {
        self.arg()
    }
    #[inline]
    fn conjugate(self) -> Self {
        self.conj()
    }
    #[inline]
    fn scale(self, factor: T) -> Self {
        Complex::scale(self, factor)
    }
    #[inline]
    fn sqrt(self) -> Self {
        Complex::sqrt(self)
    }
    #[inline]
    fn exp(self) -> Self {
        Complex::exp(self)
    }
    #[inline]
    fn ln(self) -> Self {
        Complex::ln(self)
    }
    #[inline]
    fn powf(self, n: T) -> Self {
        Complex::powf(self, n)
    }
    #[inline]
    fn sin(self) -> Self {
        Complex::sin(self)
    }
    #[inline]
    fn cos(self) -> Self {
        Complex::cos(self)
    }
}

#[cfg(test)]
mod tests {
    use crate::traits::{ComplexField, NumericElement, RealField};
    use crate::types::Complex;

    #[test]
    fn real_field_constants_and_sign() {
        assert!((<f64 as RealField>::PI - core::f64::consts::PI).abs() < 1e-15);
        assert!((<f64 as RealField>::TAU - 2.0 * core::f64::consts::PI).abs() < 1e-15);
        assert!((-3.0_f64).is_sign_negative());
        assert_eq!(5.0_f64.copysign(-1.0), -5.0);
        assert_eq!(2.0_f64.clamp(0.0, 1.0), 1.0);
        assert!((180.0_f64.to_radians() - core::f64::consts::PI).abs() < 1e-12);
    }

    #[test]
    fn complex_field_over_real_scalar() {
        // f64 as a degenerate ComplexField.
        let x = 3.0_f64;
        assert_eq!(ComplexField::modulus(x), 3.0);
        assert_eq!(ComplexField::imaginary(x), 0.0);
        assert_eq!(ComplexField::conjugate(x), 3.0);
        assert_eq!(ComplexField::argument(-2.0_f64), core::f64::consts::PI);
        assert!((ComplexField::exp(1.0_f64) - core::f64::consts::E).abs() < 1e-12);
    }

    #[test]
    fn complex_field_over_complex() {
        let z = Complex::new(3.0_f64, 4.0);
        assert_eq!(ComplexField::modulus(z), 5.0);
        assert_eq!(ComplexField::modulus_squared(z), 25.0);
        assert_eq!(ComplexField::real(z), 3.0);
        assert_eq!(ComplexField::imaginary(z), 4.0);
        assert_eq!(ComplexField::conjugate(z), Complex::new(3.0, -4.0));
        // e^{iπ} = -1
        let euler: Complex<f64> = ComplexField::exp(Complex::new(0.0, core::f64::consts::PI));
        assert!((euler.re + 1.0).abs() < 1e-12 && euler.im.abs() < 1e-12);
        // generic over the field: works for both f64 and Complex<f64>
        fn norm_sq<F: ComplexField>(x: F) -> F::RealPart {
            x.modulus_squared()
        }
        assert_eq!(norm_sq(z), 25.0);
        assert_eq!(norm_sq(2.0_f64), 4.0);
    }

    /// Cross-type default-equivalence: `Complex::<f64>::default()` MUST
    /// resolve to `{ re: 0.0, im: 0.0 }`. Pins the `derive(Default)`
    /// resolution at `crates/eunomia/src/types/complex/mod.rs:32-35`.
    /// Drift here means a sentinel-default sneaked into the `Default`
    /// derivation — that's exactly the silent-drift class this fixture exists
    /// to catch (CR-EUNOMIA-COMPLEX, ADR 0006 "Why not the alternatives").
    #[test]
    fn eunomia_complex64_default_is_zero() {
        let z = Complex::<f64>::default();
        assert_eq!(z.re, 0.0_f64);
        assert_eq!(z.im, 0.0_f64);
        assert_eq!(z, Complex::<f64>::new(0.0, 0.0));
    }

    /// f32 parity companion for the default-equivalence pin.
    #[test]
    fn eunomia_complex32_default_is_zero() {
        let z = Complex::<f32>::default();
        assert_eq!(z.re, 0.0_f32);
        assert_eq!(z.im, 0.0_f32);
        assert_eq!(z, Complex::<f32>::new(0.0, 0.0));
    }

    /// Pinned `modulus` of `Complex::<f64>::default()` returns `0.0`
    /// (NOT NaN). If `Complex::default()` is ever rewritten to a sentinel,
    /// this fails loudly: the post-ADR §1 `ComplexField::zero()` default
    /// MUST conform with this contract.
    #[test]
    fn eunomia_complex64_default_has_zero_modulus() {
        let z = Complex::<f64>::default();
        assert_eq!(<Complex::<f64> as ComplexField>::modulus(z), 0.0_f64,);
        let m = <Complex<f64> as ComplexField>::modulus(z);
        assert!(!m.is_nan(), "modulus of `default()` is unexpectedly NaN");
    }

    // ADR-0006 §1: `ComplexField::zero()`/`one()` route through
    // `from_real(<RealPart as NumericElement>::ZERO/ONE)`. These fixtures lock
    // that contract against later drift.

    /// `<f64 as ComplexField>::zero() == 0.0` — the degenerate-real case.
    #[test]
    fn complex_field_zero_over_real_scalar_f64() {
        assert_eq!(<f64 as ComplexField>::zero(), 0.0_f64);
        assert_eq!(<f32 as ComplexField>::zero(), 0.0_f32);
    }

    /// `<f64 as ComplexField>::one() == 1.0` — the degenerate-real case.
    #[test]
    fn complex_field_one_over_real_scalar_f64() {
        assert_eq!(<f64 as ComplexField>::one(), 1.0_f64);
        assert_eq!(<f32 as ComplexField>::one(), 1.0_f32);
    }

    /// `<Complex<f64> as ComplexField>::zero() == Complex::new(0.0, 0.0)`.
    #[test]
    fn complex_field_zero_over_complex_via_default() {
        let z = <Complex<f64> as ComplexField>::zero();
        assert_eq!(z, Complex::<f64>::new(0.0, 0.0));
        let z32 = <Complex<f32> as ComplexField>::zero();
        assert_eq!(z32, Complex::<f32>::new(0.0, 0.0));
    }

    /// `<Complex<f64> as ComplexField>::one() == Complex::new(1.0, 0.0)`.
    #[test]
    fn complex_field_one_over_complex_via_default() {
        let z = <Complex<f64> as ComplexField>::one();
        assert_eq!(z, Complex::<f64>::new(1.0, 0.0));
        let z32 = <Complex<f32> as ComplexField>::one();
        assert_eq!(z32, Complex::<f32>::new(1.0, 0.0));
    }

    /// `ComplexField::zero()` body MUST equal `from_real(<RealPart as
    /// NumericElement>::ZERO)`. This is the body ADR-0006 §1 prescribes.
    /// If anyone hand-rolls an override divergent from the additive default,
    /// this fixture surfaces it.
    #[test]
    fn complex_field_zero_routes_through_numeric_element_zero() {
        assert_eq!(
            <Complex<f64> as ComplexField>::zero(),
            <Complex<f64> as ComplexField>::from_real(<f64 as NumericElement>::ZERO),
        );
        assert_eq!(
            <Complex<f32> as ComplexField>::one(),
            <Complex<f32> as ComplexField>::from_real(<f32 as NumericElement>::ONE),
        );
    }
}
