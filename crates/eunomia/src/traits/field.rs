//! Scalar **field** abstractions — the eunomia replacement for
//! `nalgebra::RealField` / `nalgebra::ComplexField`.
//!
//! These let generic numeric/geometry code be written once over "a real scalar"
//! ([`RealField`]) or "a real-or-complex scalar" ([`ComplexField`]) without
//! pulling in nalgebra. The *linear algebra* built on top (matrices,
//! decompositions) lives in leto (CPU) / hephaestus (GPU); eunomia owns only the
//! scalar field vocabulary.

use super::{FloatElement, NumericElement};
use core::ops::{Add, Div, Mul, Neg, Sub};

/// A dot product as the unevaluated sum `value + tail`, with `bound` on its
/// distance from the exact value: `|Σ left[i]·right[i] - value - tail| ≤
/// bound`, which is the only guarantee. See [`RealField::compensated_dot`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct CompensatedDot<T> {
    /// The rounded head of the double word. It is close to the exact value
    /// only for a well-conditioned row: under cancellation it can be far
    /// from it, by up to `|tail| + bound`.
    pub value: T,
    /// The computed correction to `value`.
    pub tail: T,
    /// A bound on `|exact - value - tail|`; `+∞` when no finite bound is
    /// available (always when `value` is not finite).
    pub bound: T,
}

/// An ordered real scalar field: the [`FloatElement`] math surface plus a total
/// (partial) order, the standard mathematical constants, and sign helpers.
///
/// The `nalgebra::RealField` analogue. Implemented for `f32`/`f64`.
pub trait RealField: FloatElement + PartialOrd + Neg<Output = Self> {
    /// Archimedes' constant π.
    const PI: Self;
    /// The full turn, 2π.
    const TAU: Self;
    /// π/2.
    const FRAC_PI_2: Self;
    /// Euler's number e.
    const E: Self;
    /// Natural logarithm of 2.
    const LN_2: Self;
    /// √2.
    const SQRT_2: Self;
    /// Machine epsilon (the difference between 1 and the next representable value).
    const EPSILON: Self;

    /// Positive infinity.
    #[inline]
    fn infinity() -> Self {
        <Self as NumericElement>::INFINITY
    }
    /// Negative infinity.
    #[inline]
    fn neg_infinity() -> Self {
        -<Self as NumericElement>::INFINITY
    }
    /// Not-a-number.
    #[inline]
    fn nan() -> Self {
        <Self as NumericElement>::NAN
    }
    /// The most negative finite value, the format's `MIN` (`-max_value()`).
    ///
    /// Not the smallest positive normal value (`MIN_POSITIVE`). Not
    /// [`NumericElement::MIN_VALUE`] either, which is the
    /// Max-reduction identity `-inf` for every `RealField` type.
    fn min_value() -> Self;
    /// The largest finite value, the format's `MAX`.
    ///
    /// Not [`NumericElement::MAX_VALUE`], which is the Min-reduction identity
    /// `+inf` for every `RealField` type; `max_value()` is finite and below
    /// `infinity()`.
    fn max_value() -> Self;

    /// A value with the magnitude of `self` and the sign of `sign`.
    fn copysign(self, sign: Self) -> Self;

    /// Whether `self` carries a positive sign bit (`+0`, `+∞`, positive finite).
    fn is_sign_positive(self) -> bool;

    /// `Σ left[i]·right[i]` as an unevaluated sum `value + tail` with a
    /// rigorous bound on its distance from the exact value: about `n²·u²`
    /// times `Σ|left[i]·right[i]|` for `n` terms and unit roundoff `u` for
    /// `f64` and `F64`, and `n·2⁻⁵²` times it for `f32` and `F32`.
    ///
    /// This is the first pass of [`fused_dot`](crate::RealElement::fused_dot)'s
    /// certified kernel (Ogita, Rump and Oishi's `Dot2` for `f64` and `F64`,
    /// exact products summed in `f64` for `f32` and `F32`) with its result
    /// handed back instead of certified, so it costs one pass and never takes
    /// the long accumulator for cancellation. Where that pass cannot run
    /// (non-finite or out-of-range terms, more than `2³²` terms, with Dekker's
    /// residuals a product below `2⁻⁹⁶⁸` that is not an exact zero, or for
    /// `f32` a bound beyond `f32`) `value` is the correctly rounded dot,
    /// `tail` the correctly rounded remainder, and `bound` is `|tail|·ε` plus
    /// the least subnormal: at least the half-ulp rounding error of `tail`
    /// and below two ulps of it. When
    /// `value` is not finite, `tail` is zero and `bound` is `+∞`; empty
    /// slices give zeros.
    ///
    /// Unlike `fused_dot`, the three numbers depend on the target: `f64` uses
    /// fused multiply-add residuals where the CPU has them (detected at run
    /// time on `x86_64`, and only with `std`) and Dekker's otherwise, and the
    /// two take the exact path on different rows. With fused residuals the
    /// bound includes the constant `2⁻¹⁰⁰⁰`, which covers residuals that
    /// underflow, so a rounding cannot be certified from it below about
    /// `2⁻⁹⁴⁷`. Every result satisfies the bound.
    ///
    /// A caller can decide a correctly rounded result from it: when
    /// `|tail| + bound` is below half the gap from `value` to its neighbours,
    /// `value` is the exact sum rounded once. It is also a double-word
    /// approximation for a following contraction (`x·(value + tail)`), whose
    /// error stays `bound` times the factor.
    ///
    /// # Panics
    ///
    /// If `left` and `right` have different lengths.
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::RealField;
    ///
    /// // (1 + ε)(1 - ε) + 1·1 = 2 - 2⁻¹⁰⁴: plain f64 arithmetic gives 2.
    /// let e = f64::EPSILON;
    /// let dot = f64::compensated_dot(&[1.0 + e, 1.0], &[1.0 - e, 1.0]);
    /// assert_eq!((dot.value, dot.tail), (2.0, -(2.0f64).powi(-104)));
    /// assert!(dot.bound < (2.0f64).powi(-90));
    /// ```
    #[track_caller]
    fn compensated_dot(left: &[Self], right: &[Self]) -> CompensatedDot<Self> {
        let value = <Self as crate::traits::RealElement>::fused_dot(left, right);
        let bound = if left.is_empty() {
            <Self as NumericElement>::ZERO
        } else if value.is_finite() {
            // A correct rounding: within half an ulp of `value`.
            value.abs() * Self::EPSILON + <Self as NumericElement>::ZERO.next_up()
        } else {
            <Self as NumericElement>::INFINITY
        };
        CompensatedDot {
            value,
            tail: <Self as NumericElement>::ZERO,
            bound,
        }
    }

    /// The least value greater than `self` (IEEE 754 `nextUp`).
    ///
    /// `-0` and `+0` both step to the least positive subnormal, the largest
    /// finite value steps to `+∞`, `+∞` stays `+∞`, `-∞` steps to the lowest
    /// finite value, and `NaN` stays `NaN`.
    ///
    /// ```
    /// use eunomia::RealField;
    ///
    /// assert_eq!(RealField::next_up(1.0_f32), 1.0 + f32::EPSILON);
    /// assert_eq!(RealField::next_up(0.0_f64), f64::from_bits(1));
    /// ```
    fn next_up(self) -> Self;

    /// The greatest value less than `self` (IEEE 754 `nextDown`).
    ///
    /// The mirror of [`next_up`](Self::next_up): `x.next_down() ==
    /// -(-x).next_up()`. A typical use is the largest value strictly below an
    /// exclusive upper bound.
    ///
    /// ```
    /// use eunomia::RealField;
    ///
    /// assert_eq!(RealField::next_down(1.0_f64), 1.0 - f64::EPSILON / 2.0);
    /// assert_eq!(RealField::next_down(0.0_f32), -f32::from_bits(1));
    /// ```
    fn next_down(self) -> Self;

    /// Whether `self` carries a negative sign bit.
    #[inline]
    fn is_sign_negative(self) -> bool {
        !self.is_sign_positive()
    }

    /// Restrict `self` to `[min, max]` (assumes `min ≤ max`).
    ///
    /// The operation inherits [`NumericElement::min_scalar`] and
    /// [`NumericElement::max_scalar`]: a single NaN bound is ignored, a NaN
    /// input is reduced to the lower bound, and the result preserves the
    /// signed-zero convention of the scalar operations.
    #[inline]
    fn clamp(self, min: Self, max: Self) -> Self {
        self.max_scalar(min).min_scalar(max)
    }

    /// Convert an angle in degrees to radians.
    #[inline]
    fn to_radians(self) -> Self {
        self * (Self::PI / Self::from_f64(180.0))
    }

    /// Convert an angle in radians to degrees.
    #[inline]
    fn to_degrees(self) -> Self {
        self * (Self::from_f64(180.0) / Self::PI)
    }

    /// Bessel function of the first kind, order zero, `J₀(self)`.
    ///
    /// Default routes through `f32` via `libm::j0f`; native-precision types
    /// override with `libm::j0` (the
    /// [`FloatElement::erf`](super::FloatElement::erf) pattern). `J₀` is even:
    /// `bessel_j0(-x) == bessel_j0(x)`.
    #[inline]
    fn bessel_j0(self) -> Self {
        Self::from_f32(libm::j0f(self.to_f32()))
    }

    /// Bessel function of the first kind, order one, `J₁(self)`.
    ///
    /// Default routes through `f32` via `libm::j1f`; native-precision types
    /// override with `libm::j1`. `J₁` is odd: `bessel_j1(-x) == -bessel_j1(x)`.
    #[inline]
    fn bessel_j1(self) -> Self {
        Self::from_f32(libm::j1f(self.to_f32()))
    }

    /// Modified Bessel function of the second kind, order zero, `K₀(self)`
    /// for `self > 0`.
    ///
    /// Abramowitz & Stegun 9.8.5 for `0 < x ≤ 2` and 9.8.6 for `x > 2`,
    /// evaluated in the precision of `Self` (monomorphized per implementor,
    /// not widen-narrowed; libm 0.2.16 provides no `k0`). Both polynomial
    /// forms carry an absolute error below `1e-7` on their stated domains.
    /// `K₀` diverges at the origin and is undefined for `x ≤ 0`, so
    /// non-positive and non-finite arguments return `NaN`.
    #[inline]
    fn bessel_k0(self) -> Self {
        if !(self.is_finite() && self > <Self as NumericElement>::ZERO) {
            return <Self as NumericElement>::NAN;
        }
        if self <= Self::from_f64(2.0) {
            // A&S 9.8.5: K₀(x) = −ln(x/2)·I₀(x) + Σ cₙ (x/2)^{2n}.
            let t1 = (self / Self::from_f64(3.75)) * (self / Self::from_f64(3.75));
            let i0 = <Self as NumericElement>::ONE
                + t1 * (Self::from_f64(3.515_622_9)
                    + t1 * (Self::from_f64(3.089_942_4)
                        + t1 * (Self::from_f64(1.206_749_2)
                            + t1 * (Self::from_f64(0.265_973_2)
                                + t1 * (Self::from_f64(0.036_076_8)
                                    + t1 * Self::from_f64(0.004_581_3))))));
            let t2 = (self * Self::from_f64(0.5)) * (self * Self::from_f64(0.5));
            let correction = Self::from_f64(-0.577_215_66)
                + t2 * (Self::from_f64(0.422_784_20)
                    + t2 * (Self::from_f64(0.230_697_56)
                        + t2 * (Self::from_f64(0.034_885_90)
                            + t2 * (Self::from_f64(0.002_626_98)
                                + t2 * (Self::from_f64(0.000_107_50)
                                    + t2 * Self::from_f64(7.4e-6))))));
            (self.ln() - Self::LN_2) * -i0 + correction
        } else {
            // A&S 9.8.6: K₀(x) = e^{-x}/√x · Σ dₙ (2/x)^n.
            let t = Self::from_f64(2.0) / self;
            let series = Self::from_f64(1.253_314_14)
                + t * (Self::from_f64(-0.078_323_58)
                    + t * (Self::from_f64(0.021_895_68)
                        + t * (Self::from_f64(-0.010_624_46)
                            + t * (Self::from_f64(0.005_878_72)
                                + t * (Self::from_f64(-0.002_515_40)
                                    + t * Self::from_f64(0.000_532_08))))));
            bessel_k_tail(self, series)
        }
    }

    /// Modified Bessel function of the second kind, order one, `K₁(self)`
    /// for `self > 0`.
    ///
    /// Abramowitz & Stegun 9.8.7 for `0 < x ≤ 2` and 9.8.8 for `x > 2`,
    /// evaluated in the precision of `Self` (the [`Self::bessel_k0`]
    /// pattern; libm 0.2.16 provides no `k1`). The small-argument form
    /// needs `I₁`, evaluated by A&S 9.8.3 on `0 < x ≤ 2 < 3.75`. Both
    /// polynomial forms carry an absolute error below `2e-7` on their
    /// stated domains. `K₁` diverges at the origin and is undefined for
    /// `x ≤ 0`, so non-positive and non-finite arguments return `NaN`.
    /// This is the derivative kernel of `K₀`: `d/dx K₀(x) = −K₁(x)`.
    #[inline]
    fn bessel_k1(self) -> Self {
        if !(self.is_finite() && self > <Self as NumericElement>::ZERO) {
            return <Self as NumericElement>::NAN;
        }
        if self <= Self::from_f64(2.0) {
            // A&S 9.8.3: I₁(x) on 0 < x ≤ 2, t = (x/3.75)².
            let t = (self / Self::from_f64(3.75)) * (self / Self::from_f64(3.75));
            let i1 = self
                * (Self::from_f64(0.5)
                    + t * (Self::from_f64(0.878_905_94)
                        + t * (Self::from_f64(0.514_988_69)
                            + t * (Self::from_f64(0.150_849_34)
                                + t * (Self::from_f64(0.026_587_33)
                                    + t * (Self::from_f64(0.003_015_32)
                                        + t * Self::from_f64(0.000_324_11)))))));
            // A&S 9.8.7: K₁(x) = ln(x/2)·I₁(x) + (1/x)·[1 + Σ cₙ (x/2)^{2n}].
            let y = (self * Self::from_f64(0.5)) * (self * Self::from_f64(0.5));
            let correction = <Self as NumericElement>::ONE
                + y * (Self::from_f64(0.154_431_44)
                    + y * (Self::from_f64(-0.672_785_79)
                        + y * (Self::from_f64(-0.181_568_97)
                            + y * (Self::from_f64(-0.019_194_02)
                                + y * (Self::from_f64(-0.001_104_04)
                                    + y * Self::from_f64(-0.000_046_86))))));
            (self.ln() - Self::LN_2) * i1 + correction / self
        } else {
            // A&S 9.8.8: K₁(x) = e^{-x}/√x · Σ dₙ (2/x)^n.
            let t = Self::from_f64(2.0) / self;
            let series = Self::from_f64(1.253_314_14)
                + t * (Self::from_f64(0.234_986_19)
                    + t * (Self::from_f64(-0.036_556_20)
                        + t * (Self::from_f64(0.015_042_68)
                            + t * (Self::from_f64(-0.007_803_53)
                                + t * (Self::from_f64(0.003_256_14)
                                    + t * Self::from_f64(-0.000_682_45))))));
            bessel_k_tail(self, series)
        }
    }
}

/// Keep the exponential factors normal throughout the output's subnormal
/// range. Apply the series and square-root scale before the final product.
#[inline]
fn bessel_k_tail<T: RealField>(x: T, series: T) -> T {
    let half_exp = (x * T::from_f64(-0.5)).exp();
    (half_exp * series / x.sqrt()) * half_exp
}

/// A scalar **field** that may be real or complex — the `nalgebra::ComplexField`
/// analogue.
///
/// Generic code bounded on `T: ComplexField` runs uniformly for `f32`/`f64`
/// (real) and [`Complex<f32>`](crate::Complex)/`Complex<f64>` (complex); the
/// associated [`RealPart`](ComplexField::RealPart) is the underlying real field.
/// Provided by blanket impls over every [`RealField`] and every
/// `Complex<RealField>`, so there is one definition per case (no per-type
/// duplication) and all of it monomorphizes.
pub trait ComplexField:
    Copy
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
{
    /// The real scalar field underlying this field.
    type RealPart: RealField;

    /// Embed a real value as `re + 0i` (identity for a real field).
    fn from_real(re: Self::RealPart) -> Self;
    /// Real component.
    fn real(self) -> Self::RealPart;
    /// Imaginary component (`0` for a real field).
    fn imaginary(self) -> Self::RealPart;
    /// Magnitude `|z|`.
    fn modulus(self) -> Self::RealPart;
    /// Squared magnitude `|z|²` (no `sqrt`).
    fn modulus_squared(self) -> Self::RealPart;
    /// Argument (phase) in radians, `atan2(im, re)` on the principal branch.
    ///
    /// For a real field this is `atan2(+0, x)`, equal to
    /// `Complex::from_real(x).argument()`: `0` when the sign bit is clear,
    /// `π` when it is set (so `-0.0` and `-∞` give `π`), and NaN for NaN.
    fn argument(self) -> Self::RealPart;
    /// Complex conjugate (identity for a real field).
    fn conjugate(self) -> Self;
    /// Multiply by a real factor.
    fn scale(self, factor: Self::RealPart) -> Self;

    /// Principal square root.
    fn sqrt(self) -> Self;
    /// Exponential `e^self`.
    fn exp(self) -> Self;
    /// Principal natural logarithm.
    fn ln(self) -> Self;
    /// `self` raised to a real power.
    fn powf(self, n: Self::RealPart) -> Self;
    /// Sine.
    fn sin(self) -> Self;
    /// Cosine.
    fn cos(self) -> Self;

    /// Additive identity: `0 + 0i` for a complex field, `0` for a real field.
    /// Default body routes through `NumericElement::ZERO` via `from_real`.
    /// Per ADR 0006 \u00a71 (CR-EUNOMIA-COMPLEX): no per-implementor override is
    /// sound because the real blanket impl returns `re` from
    /// `from_real(re)` and the `Complex<T>` blanket impl returns
    /// `Complex::new(re, <T as NumericElement>::ZERO)`; both round-trip
    /// identically through `Self::from_real(<Self::RealPart as NumericElement>::ZERO)`.
    #[inline]
    #[must_use]
    fn zero() -> Self {
        Self::from_real(<Self::RealPart as NumericElement>::ZERO)
    }

    /// Multiplicative identity: `1 + 0i` for a complex field, `1` for a real field.
    /// Default body routes through `NumericElement::ONE` via `from_real`.
    /// See [`zero`](Self::zero) for the routing rationale.
    #[inline]
    #[must_use]
    fn one() -> Self {
        Self::from_real(<Self::RealPart as NumericElement>::ONE)
    }
}
