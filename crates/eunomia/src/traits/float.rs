//! The [`FloatElement`] trait — float-specific conversions and the real
//! transcendental surface (libm-backed, native precision).

use super::{private, NumericElement, RealElement};

mod power;
pub(crate) mod root;

/// Float-specific capabilities.
pub trait FloatElement: private::Sealed + NumericElement + RealElement {
    /// The type a reduction over `Self` accumulates in. The per-format
    /// numerical analysis behind these bounds is in the crate's `traits`
    /// module documentation.
    type Accumulator: FloatElement;

    /// Convert from f32.
    fn from_f32(val: f32) -> Self;
    /// Convert from f64, rounding to nearest with ties to even.
    ///
    /// Formats narrower than `f32` round once: the `f64` is first rounded to
    /// odd at 24 bits, so no tie is broken twice.
    /// The primitive and wrapper binary32 implementations share
    /// [`F32::from_float`](crate::F32::from_float), which also admits const use.
    fn from_f64(val: f64) -> Self;
    /// Cast to f32.
    fn to_f32(self) -> f32;

    /// Converts the count `n` (a length, a dimension, a position along an
    /// axis), rounding to nearest, ties to even.
    ///
    /// Exact for every `n <= 2^p` within the format's range, where `p` is the
    /// format's significand precision: 53 for `f64`/[`F64`](crate::F64), 24 for `f32`/
    /// [`F32`](crate::F32), 11 for [`F16`](crate::F16), 8 for
    /// [`Bf16`](crate::Bf16). Above that bound the result is the correctly
    /// rounded value; a count past the largest finite value follows the
    /// format's [`from_f32`](Self::from_f32) overflow rule.
    ///
    /// Formats narrower than `f32` round once, not twice: the count is first
    /// rounded to odd at 24 bits, which is exact in `f32`, and then narrowed
    /// with round-to-nearest-even (the argument is on the conversion module's
    /// `odd_rounded_magnitude`). `f32` and `f64` types convert directly.
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::{Bf16, FloatElement};
    ///
    /// assert_eq!(f64::from_count(7), 7.0);
    /// // 257 lies between the bf16 neighbours 256 and 258 and rounds to even.
    /// assert_eq!(Bf16::from_count(257), Bf16::from_f32(256.0));
    /// ```
    #[inline]
    fn from_count(n: usize) -> Self {
        Self::from_f32(crate::convert::count::odd_rounded_count(n))
    }

    /// Converts the signed integer `k`, rounding to nearest, ties to even.
    ///
    /// Exact for every `|k| <= 2^p` under the precisions listed on
    /// [`from_count`](Self::from_count); the sign is preserved.
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::FloatElement;
    ///
    /// assert_eq!(f32::from_integer(-3), -3.0);
    /// ```
    #[inline]
    fn from_integer(k: i64) -> Self {
        let magnitude = Self::from_f32(crate::convert::count::odd_rounded_magnitude(
            k.unsigned_abs(),
        ));
        if k < 0 {
            Self::ZERO - magnitude
        } else {
            magnitude
        }
    }

    /// Converts the reciprocal `1/n` of the count `n` (the scale of a mean
    /// over `n` elements), rounding to nearest, ties to even.
    ///
    /// Correctly rounded for every count `n >= 1` in every format: the
    /// quotient is formed in integer arithmetic and rounded once into the
    /// format. It never overflows, since `1/n <= 1`. `ONE / from_count(n)`
    /// rounds twice and inherits the rounding of `n`: it drifts to about
    /// 1.5 ulp (at `n = 2079` in [`F16`](crate::F16), `n = 269` in
    /// [`Bf16`](crate::Bf16)), and once `n` overflows the format (`n >= 65520`
    /// in `F16`) it returns zero. A reciprocal at or below half the smallest
    /// subnormal rounds to zero (ties to even), as [`from_f32`](Self::from_f32)
    /// does; `n = 0` yields the IEEE quotient `1/0`, `+inf`, under `from_f32`'s
    /// overflow rule.
    ///
    /// Formats narrower than `f32` round once, not twice: the quotient is
    /// first rounded to odd at 24 bits, which is exact in `f32`, and then
    /// narrowed with round-to-nearest-even (the argument is on the conversion
    /// module's `odd_rounded_magnitude`). `f32` and `f64` types round the
    /// integer quotient to nearest directly.
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::{F16, FloatElement};
    ///
    /// assert_eq!(f64::from_count_reciprocal(8), 0.125);
    /// // 65520 itself overflows `F16`; its reciprocal is the subnormal
    /// // 256 * 2^-24, the neighbour nearest 1/65520.
    /// assert_eq!(
    ///     F16::from_count_reciprocal(65_520),
    ///     F16::from_f32(256.0 / 16_777_216.0)
    /// );
    /// ```
    #[inline]
    fn from_count_reciprocal(n: usize) -> Self {
        Self::from_f32(crate::convert::count::odd_rounded_count_reciprocal(n))
    }

    /// Return the floor binary exponent of a finite, nonzero value.
    ///
    /// For a returned exponent `e`, scaling by `2^-e` yields a value whose
    /// magnitude is in `[1, 2)`. Zero and non-finite values have no binary
    /// exponent and return `None`.
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::FloatElement;
    ///
    /// assert_eq!(FloatElement::binary_exponent(12.0_f32), Some(3));
    /// assert_eq!(FloatElement::binary_exponent(0.0_f32), None);
    /// ```
    #[inline]
    fn binary_exponent(self) -> Option<i32> {
        let value = self.to_f32();
        if value.is_finite() && value != 0.0 {
            Some(libm::ilogbf(value))
        } else {
            None
        }
    }

    /// Scale this value by an integer power of two.
    ///
    /// Scaling is exact when the result is representable. Implementations
    /// routed through `f32` use that operation and their existing conversion
    /// semantics; `f64` implementations retain native precision. Overflow,
    /// underflow, NaN, and signed-zero behavior follow the implementation's
    /// floating-point format.
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::FloatElement;
    ///
    /// assert_eq!(FloatElement::scale_binary(1.5_f32, 2), 6.0);
    /// ```
    #[inline]
    fn scale_binary(self, exponent: i32) -> Self {
        Self::from_f32(libm::scalbnf(self.to_f32(), exponent))
    }

    /// Widen `self` into its [`Accumulator`](Self::Accumulator).
    ///
    /// Exact for every implementor: the accumulator is either `Self` or a
    /// strictly wider format, and the `f64` route below represents both without
    /// rounding (`f32`→`f64` and `f64`→`f64` are exact, as is any significand of
    /// ≤11 bits). Routing through `f32` instead would silently narrow the `f64`
    /// case — precisely the defect this seam exists to prevent.
    #[inline]
    fn to_accumulator(self) -> Self::Accumulator {
        Self::Accumulator::from_f64(<Self as NumericElement>::to_f64(self))
    }

    /// Narrow an accumulated value back to `Self`, rounding to nearest.
    ///
    /// The inverse of [`to_accumulator`](Self::to_accumulator), lossy exactly
    /// where `Self` is narrower than its accumulator — which is the point: the
    /// result re-enters the storage format only once, at the end of the
    /// reduction, instead of once per element.
    #[inline]
    fn from_accumulator(acc: Self::Accumulator) -> Self {
        Self::from_f64(<Self::Accumulator as NumericElement>::to_f64(acc))
    }

    // ── Transcendental / real-math surface ──
    //
    // Default implementations route through `f32` via `libm` — native for `f32`
    // and the correct reduced-precision path for `f16`/`bf16` (no hardware
    // transcendentals). `f64` overrides each with the native double-precision
    // `libm` function so it is not widen-narrowed.

    /// `e^self`.
    #[inline]
    fn exp(self) -> Self {
        Self::from_f32(libm::expf(self.to_f32()))
    }
    /// `2^self`.
    #[inline]
    fn exp2(self) -> Self {
        Self::from_f32(libm::exp2f(self.to_f32()))
    }
    /// `e^self − 1`, accurate for `self` near zero where `exp(self) - 1`
    /// cancels to zero (`exp_m1(1e-10)` keeps full relative precision;
    /// `exp(1e-10) - 1` loses it to subtraction of two nearly-equal values).
    #[inline]
    fn exp_m1(self) -> Self {
        Self::from_f32(libm::expm1f(self.to_f32()))
    }
    /// Natural logarithm.
    #[inline]
    fn ln(self) -> Self {
        Self::from_f32(libm::logf(self.to_f32()))
    }
    /// `ln(1 + self)`, accurate for `self` near zero where `ln(1.0 + self)`
    /// cancels to zero the same way [`exp_m1`](Self::exp_m1) does. Domain
    /// `self > -1`; `NaN` at `self < -1`, `-∞` at `self == -1`.
    #[inline]
    fn ln_1p(self) -> Self {
        Self::from_f32(libm::log1pf(self.to_f32()))
    }
    /// Sine (radians).
    #[inline]
    fn sin(self) -> Self {
        Self::from_f32(libm::sinf(self.to_f32()))
    }
    /// Inverse sine (radians), domain `[-1, 1]` — `NaN` outside it.
    #[inline]
    fn asin(self) -> Self {
        Self::from_f32(libm::asinf(self.to_f32()))
    }
    /// Cosine (radians).
    #[inline]
    fn cos(self) -> Self {
        Self::from_f32(libm::cosf(self.to_f32()))
    }
    /// Inverse cosine (radians).
    #[inline]
    fn acos(self) -> Self {
        Self::from_f32(libm::acosf(self.to_f32()))
    }
    /// Tangent (radians).
    #[inline]
    fn tan(self) -> Self {
        Self::from_f32(libm::tanf(self.to_f32()))
    }
    /// Inverse tangent (radians), defined for all reals.
    #[inline]
    fn atan(self) -> Self {
        Self::from_f32(libm::atanf(self.to_f32()))
    }
    /// Hyperbolic sine.
    #[inline]
    fn sinh(self) -> Self {
        Self::from_f32(libm::sinhf(self.to_f32()))
    }
    /// Inverse hyperbolic sine, defined for all reals.
    #[inline]
    fn asinh(self) -> Self {
        Self::from_f32(libm::asinhf(self.to_f32()))
    }
    /// Hyperbolic cosine.
    #[inline]
    fn cosh(self) -> Self {
        Self::from_f32(libm::coshf(self.to_f32()))
    }
    /// Inverse hyperbolic cosine, domain `[1, ∞)` — `NaN` below 1.
    #[inline]
    fn acosh(self) -> Self {
        Self::from_f32(libm::acoshf(self.to_f32()))
    }
    /// Hyperbolic tangent.
    #[inline]
    fn tanh(self) -> Self {
        Self::from_f32(libm::tanhf(self.to_f32()))
    }
    /// Inverse hyperbolic tangent, domain `(-1, 1)` — `±∞` at `±1`, `NaN`
    /// outside `[-1, 1]`.
    #[inline]
    fn atanh(self) -> Self {
        Self::from_f32(libm::atanhf(self.to_f32()))
    }
    /// Four-quadrant arctangent of `self / other`.
    #[inline]
    fn atan2(self, other: Self) -> Self {
        Self::from_f32(libm::atan2f(self.to_f32(), other.to_f32()))
    }
    /// `self` raised to the power `n`.
    #[inline]
    fn powf(self, n: Self) -> Self {
        Self::from_f32(libm::powf(self.to_f32(), n.to_f32()))
    }
    /// Sign-preserving cube root — defined for all reals (`cbrt(-8) == -2`),
    /// unlike `powf(self, 1/3)` which is NaN for negative operands.
    ///
    /// Default routes through `f32` via `libm`; `f64` (and the `F64` wrapper)
    /// override with the native double-precision path.
    #[inline]
    fn cbrt(self) -> Self {
        Self::from_f32(libm::cbrtf(self.to_f32()))
    }
    /// Reciprocal `1 / self`.
    #[inline]
    fn recip(self) -> Self {
        Self::from_f32(1.0 / self.to_f32())
    }
    /// Reciprocal square root `1 / √self`, computed as `sqrt(self).recip()` at
    /// native precision (no f32 widen-narrow). `NaN` for negative inputs.
    #[inline]
    fn rsqrt(self) -> Self {
        self.sqrt().recip()
    }
    /// Real `n`th root, sign-preserving for odd `n` (`nth_root(-8, 3) == -2`),
    /// `NaN` for negative operands with even `n` (`-∞` included). `n == 0` is
    /// undefined and returns `NaN`; `n == 1` returns `self`. The even root of
    /// `-0` is `+0`; an odd root keeps the sign of zero and of an infinity.
    ///
    /// Faithfully rounded: the result is one of the two representable values
    /// on either side of the exact root, so within one ulp of it, and is the
    /// root itself whenever that is representable (`nth_root(2^1020, 3)` is
    /// `2^340`). `nth_root(x, 3)` is [`cbrt(x)`](Self::cbrt) and
    /// `nth_root(x, 2)` the correctly rounded square root.
    ///
    /// The default evaluates `pow(|x|, 1/n)` in `f64` and rounds it once into
    /// `Self`: for an operand within the `f32` range the `f64` estimate is
    /// within `2^-48` of the root, far inside half an ulp of any format of at
    /// most 24 significand bits. `f64` (and the `F64` wrapper) override with a
    /// Newton step on a double-word residual, which removes the `|ln root|·2^-53`
    /// error the rounded exponent `1/n` leaves in `pow` (#282).
    #[inline]
    fn nth_root(self, n: u32) -> Self {
        if n == 3 {
            return self.cbrt();
        }
        Self::from_f64(root::nth_root::<false>(
            <Self as NumericElement>::to_f64(self),
            n,
        ))
    }

    // ── Rounding / sign ──

    /// Largest integer `≤ self`.
    #[inline]
    fn floor(self) -> Self {
        Self::from_f32(libm::floorf(self.to_f32()))
    }
    /// Smallest integer `≥ self`.
    #[inline]
    fn ceil(self) -> Self {
        Self::from_f32(libm::ceilf(self.to_f32()))
    }
    /// Nearest integer, half away from zero.
    #[inline]
    fn round(self) -> Self {
        Self::from_f32(libm::roundf(self.to_f32()))
    }
    /// Nearest integer, ties to even (banker's rounding) — unlike
    /// [`round`](Self::round), which rounds ties away from zero
    /// (`round_ties_even(2.5) == 2`, `round_ties_even(3.5) == 4`).
    #[inline]
    fn round_ties_even(self) -> Self {
        Self::from_f32(libm::roundevenf(self.to_f32()))
    }
    /// Integer part (toward zero).
    #[inline]
    fn trunc(self) -> Self {
        Self::from_f32(libm::truncf(self.to_f32()))
    }
    /// Sign of `self`: `1` for positive/`+0`, `-1` for negative/`-0`, NaN for
    /// NaN (matching `f64::signum` / `num_traits::Float::signum`).
    #[inline]
    fn signum(self) -> Self {
        let x = self.to_f32();
        if x.is_nan() {
            Self::from_f32(x)
        } else {
            Self::from_f32(libm::copysignf(1.0, x))
        }
    }

    /// `self` raised to an integer power via exponentiation by squaring.
    ///
    /// Correct for negative bases; `n = 0` is exact. Let `u` be the unit roundoff of `Self`,
    /// `s` its least positive value and `e = |n|`: `n > 0` errs by `(1+u)^(e−1) − 1` relative,
    /// `n < 0` by `(1−u)^−e − 1` plus `s/2` (an `F4`/`Bf4`/`F8` upward power that clamps, for
    /// `n < 0`, returns the correctly rounded `x^n`); nothing may near overflow or, for `n > 0`,
    /// clamp or be subnormal.
    #[inline]
    fn powi(self, n: i32) -> Self {
        power::powi(self, n)
    }

    /// Base-10 logarithm, `log₁₀(self)`.
    ///
    /// Default routes through `f32` via `libm`; `f64` overrides with the
    /// native double-precision path.
    #[inline]
    fn log10(self) -> Self {
        Self::from_f32(libm::log10f(self.to_f32()))
    }

    /// Base-2 logarithm, `log₂(self)`.
    ///
    /// Default routes through `f32` via `libm`; `f64` overrides with the
    /// native double-precision path.
    #[inline]
    fn log2(self) -> Self {
        Self::from_f32(libm::log2f(self.to_f32()))
    }

    /// Error function `erf(self) = 2/√π ∫₀ˢᵉˡᶠ e^(-t²) dt`.
    ///
    /// Default routes through `f32`; native-precision types override.
    #[inline]
    fn erf(self) -> Self {
        Self::from_f32(libm::erff(self.to_f32()))
    }

    /// Complementary error function `erfc(self) = 1 - erf(self)`, computed without
    /// the cancellation error of `1 - erf` for large `self`.
    #[inline]
    fn erfc(self) -> Self {
        Self::from_f32(libm::erfcf(self.to_f32()))
    }

    /// Natural logarithm of the absolute value of the gamma function, `ln|Γ(self)|`.
    #[inline]
    fn lgamma(self) -> Self {
        Self::from_f32(libm::lgammaf(self.to_f32()))
    }

    /// Real logarithmic derivative of gamma; see `docs/design/digamma.md`.
    ///
    /// Negative integers and `-inf` give NaN; `±0` give `∓inf`; `+inf` stays.
    /// Reduced storage formats explicitly evaluate in `f32` and narrow once,
    /// as other special functions do; finite-only formats apply their saturation
    /// and NaN encoding rules. Native `f64`/`F64` override this boundary.
    #[inline]
    fn digamma(self) -> Self {
        Self::from_f32(super::digamma::evaluate(self.to_f32()))
    }

    /// Natural logarithm of the beta function, `ln B(self, b)` for `self, b > 0`.
    ///
    /// Accurate when one argument is large: `ln Gamma(b) - ln Gamma(self + b)`
    /// is never formed. NaN for a NaN or a non-positive argument; `-inf` when
    /// either argument is `+inf`.
    #[inline]
    fn ln_beta(self, b: Self) -> Self {
        Self::from_f64(super::special::ln_beta(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(b),
        ))
    }

    /// Regularized lower incomplete gamma function `P(self, x) =
    /// gamma(self, x) / Gamma(self)` for `self > 0`, `x >= 0`.
    ///
    /// Accurate in its own tail: a small `P` is computed directly, never as
    /// `1 - Q`. `P(a, 0) = 0`, `P(a, +inf) = 1`; `P(+inf, x) = 0` for finite
    /// `x`. NaN for a NaN, `self <= 0`, `x < 0`, or `self = x = +inf`.
    /// Evaluated natively in `f64`; other formats widen exactly, evaluate in
    /// `f64` and round once (see `docs/design/incomplete-gamma-beta.md`).
    #[inline]
    fn gamma_p(self, x: Self) -> Self {
        Self::from_f64(super::special::gamma_p(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(x),
        ))
    }

    /// Regularized upper incomplete gamma function `Q(self, x) = 1 - P(self, x)`,
    /// accurate in its own tail (a small `Q` is never `1 - P`). Edges as
    /// [`gamma_p`](Self::gamma_p), complemented.
    #[inline]
    fn gamma_q(self, x: Self) -> Self {
        Self::from_f64(super::special::gamma_q(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(x),
        ))
    }

    /// Regularized incomplete beta function `I_x(self, b) = B(x; self, b) /
    /// B(self, b)` for `self, b > 0` and `0 <= x <= 1`.
    ///
    /// Accurate in its own tail: a small `I_x` is computed directly, never as
    /// `1 - ` its complement, and a subnormal `x` is as accurate as a normal
    /// one. `I_0 = 0`, `I_1 = 1`; with `self = +inf`
    /// (and finite `b`) `I_x = 0` for `x < 1`, with `b = +inf` `I_x = 1` for
    /// `x > 0`. NaN for a NaN, a non-positive parameter, `x` outside `[0, 1]`
    /// or both parameters infinite at an interior `x`.
    #[inline]
    fn ibeta(self, b: Self, x: Self) -> Self {
        Self::from_f64(super::special::ibeta(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(b),
            <Self as NumericElement>::to_f64(x),
        ))
    }

    /// Complement `1 - I_x(self, b)` of [`ibeta`](Self::ibeta), accurate in
    /// its own tail; edges complemented.
    #[inline]
    fn ibetac(self, b: Self, x: Self) -> Self {
        Self::from_f64(super::special::ibetac(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(b),
            <Self as NumericElement>::to_f64(x),
        ))
    }

    /// Inverse of [`gamma_p`](Self::gamma_p) in `x`: the `x >= 0` with
    /// `P(self, x) = p`, for `self > 0` and `0 <= p <= 1`.
    ///
    /// Accurate for lower-tail probabilities down to the smallest normal
    /// numbers; a root too small for the subnormal range (as for a tiny
    /// `self`) is 0. `p = 0` gives 0 and `p = 1` gives `+inf`; NaN for a NaN,
    /// `self <= 0`, `self = +inf` or `p` outside `[0, 1]`.
    #[inline]
    fn gamma_p_inv(self, p: Self) -> Self {
        Self::from_f64(super::special::gamma_p_inv(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(p),
        ))
    }

    /// Inverse of [`gamma_q`](Self::gamma_q) in `x`: the `x` with
    /// `Q(self, x) = q`, accurate for upper-tail probabilities down to the
    /// smallest normal numbers (`gamma_q_inv(a, 1e-300)` is not limited by
    /// `1 - q` rounding to 1). `q = 1` gives 0 and `q = 0` gives `+inf`;
    /// NaN as for [`gamma_p_inv`](Self::gamma_p_inv).
    #[inline]
    fn gamma_q_inv(self, q: Self) -> Self {
        Self::from_f64(super::special::gamma_q_inv(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(q),
        ))
    }

    /// Inverse of [`ibeta`](Self::ibeta) in `x`: the `x` in `[0, 1]` with
    /// `I_x(self, b) = p`, for finite `self, b > 0` and `0 <= p <= 1`.
    ///
    /// Accurate for tail probabilities down to the smallest normal numbers; a
    /// solution near 0 keeps its relative accuracy (a subnormal one to
    /// within a few units of the least subnormal, scaled by its
    /// conditioning), and one too small for the subnormal range is 0. `p = 0` gives 0 and `p = 1` gives 1; NaN for
    /// a NaN, a non-positive or infinite parameter or `p` outside `[0, 1]`.
    #[inline]
    fn ibeta_inv(self, b: Self, p: Self) -> Self {
        Self::from_f64(super::special::ibeta_inv(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(b),
            <Self as NumericElement>::to_f64(p),
        ))
    }

    /// Inverse of [`ibetac`](Self::ibetac) in `x`: the `x` with
    /// `1 - I_x(self, b) = q`, accurate for upper-tail probabilities down to
    /// the smallest normal numbers. `q = 0` gives 1 and `q = 1` gives 0; NaN
    /// as for [`ibeta_inv`](Self::ibeta_inv).
    #[inline]
    fn ibetac_inv(self, b: Self, q: Self) -> Self {
        Self::from_f64(super::special::ibetac_inv(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(b),
            <Self as NumericElement>::to_f64(q),
        ))
    }

    /// Derivative of [`gamma_p`](Self::gamma_p) in `x`: the gamma density
    /// `x^(self - 1) e^-x / Gamma(self)` for finite `self > 0` and `x >= 0`.
    ///
    /// Neither underflows nor overflows before the result does (the scale of
    /// `x^self` and `1/Gamma(self)` is carried apart from the value). At
    /// `x = 0` it is `+inf` for `self < 1`, 1 for `self = 1` and 0 above;
    /// `x = +inf` gives 0. NaN for a NaN, `self <= 0`, `self = +inf` or
    /// `x < 0`. Evaluated natively in `f64` and rounded once (see
    /// `docs/design/distribution-kernels.md`).
    #[inline]
    fn gamma_p_derivative(self, x: Self) -> Self {
        Self::from_f64(super::special::gamma_p_derivative(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(x),
        ))
    }

    /// Natural logarithm of [`gamma_p_derivative`](Self::gamma_p_derivative),
    /// finite wherever the density is positive, also where the density itself
    /// underflows or overflows (`ln_gamma_p_derivative(1e6, 1.0)` is about
    /// `-1.28e7`). Accurate to a few units of `2^-53` absolute near zero and
    /// relative elsewhere. Edges as the density's logarithms (`-inf` for a
    /// zero density, `+inf` for an infinite one); NaN likewise.
    #[inline]
    fn ln_gamma_p_derivative(self, x: Self) -> Self {
        Self::from_f64(super::special::ln_gamma_p_derivative(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(x),
        ))
    }

    /// Derivative of [`ibeta`](Self::ibeta) in `x`: the beta density
    /// `x^(self - 1) (1 - x)^(b - 1) / B(self, b)` for finite `self, b > 0` and
    /// `0 <= x <= 1`.
    ///
    /// `1 - x` is never rounded where it matters (the factor of the smaller of
    /// `x` and `1 - x` is formed from the exact argument), a subnormal `x` is
    /// as accurate as a normal one, and nothing underflows or overflows before
    /// the result does. At `x = 0` it is `+inf` for `self < 1`, `b` for
    /// `self = 1` (`1/B(1, b)`) and 0 above; at `x = 1` the same with the
    /// parameters exchanged. NaN for a NaN, a non-positive or infinite
    /// parameter or `x` outside `[0, 1]`.
    #[inline]
    fn ibeta_derivative(self, b: Self, x: Self) -> Self {
        Self::from_f64(super::special::ibeta_derivative(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(b),
            <Self as NumericElement>::to_f64(x),
        ))
    }

    /// Natural logarithm of [`ibeta_derivative`](Self::ibeta_derivative),
    /// finite wherever the density is positive (also where it underflows or
    /// overflows); accurate to a few units of `2^-53` absolute near zero and
    /// relative elsewhere. Edges as the density's logarithms; NaN likewise.
    #[inline]
    fn ln_ibeta_derivative(self, b: Self, x: Self) -> Self {
        Self::from_f64(super::special::ln_ibeta_derivative(
            <Self as NumericElement>::to_f64(self),
            <Self as NumericElement>::to_f64(b),
            <Self as NumericElement>::to_f64(x),
        ))
    }

    /// Scaled complementary error function `erfcx(self) = e^(self^2)
    /// erfc(self)`, accurate for every argument: about `1/(self sqrt(pi))`
    /// for large `self`, where `erfc` underflows (from `self = 26.6`), and
    /// `2 e^(self^2)` for negative `self`, `+inf` once that overflows
    /// (`self < -26.62874`). 0 at `+inf`, NaN for NaN.
    #[inline]
    fn erfcx(self) -> Self {
        Self::from_f64(super::special::erfcx(<Self as NumericElement>::to_f64(
            self,
        )))
    }

    /// Inverse error function: the `w` with `erf(w) = self`, for
    /// `-1 <= self <= 1`; `+-inf` at `+-1`, odd (the sign of zero kept), NaN
    /// outside `[-1, 1]` or for NaN. A tiny `self` keeps its relative
    /// accuracy (`(1 + self)/2` is never formed).
    #[inline]
    fn erf_inv(self) -> Self {
        Self::from_f64(super::special::erf_inv(<Self as NumericElement>::to_f64(
            self,
        )))
    }

    /// Inverse complementary error function: the `w` with `erfc(w) = self`,
    /// for `0 <= self <= 2`; `+inf` at 0, `-inf` at 2, NaN outside `[0, 2]`
    /// or for NaN. Accurate down to the least subnormal `self` (about 27.2),
    /// and near 2 through `erfc_inv(2 - q) = -erfc_inv(q)`. The standard
    /// normal quantile is `-sqrt(2) erfc_inv(2 p)`.
    #[inline]
    fn erfc_inv(self) -> Self {
        Self::from_f64(super::special::erfc_inv(<Self as NumericElement>::to_f64(
            self,
        )))
    }

    /// Machine epsilon (`nalgebra::RealField::default_epsilon` compatibility alias).
    ///
    /// Returns the smallest positive value `ε` such that `1.0 + ε != 1.0`.
    /// Prefer `<T as eunomia::RealField>::EPSILON` in new code.
    #[inline]
    fn default_epsilon() -> Self
    where
        Self: crate::RealField,
    {
        <Self as crate::RealField>::EPSILON
    }

    /// Returns `π` as this float type (nalgebra compatibility alias for `RealField::PI`).
    #[inline]
    fn pi() -> Self
    where
        Self: crate::RealField,
    {
        <Self as crate::RealField>::PI
    }

    /// Componentwise maximum (method form; prefer `NumericElement::max_scalar` in new code).
    #[inline]
    fn max(self, other: Self) -> Self {
        <Self as NumericElement>::max_scalar(self, other)
    }

    /// Componentwise minimum (method form; prefer `NumericElement::min_scalar` in new code).
    #[inline]
    fn min(self, other: Self) -> Self {
        <Self as NumericElement>::min_scalar(self, other)
    }

    /// L2 (Euclidean) norm — for scalars this is the absolute value.
    #[inline]
    fn norm(self) -> Self {
        <Self as NumericElement>::abs(self)
    }
}
