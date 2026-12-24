//! The floating-point [`Complex`] surface — the `num_complex::Complex`
//! replacement (norm/conj/arg/exp/ln/sqrt/trig/…), bounded on [`FloatElement`].

use super::Complex;
use crate::traits::{FloatElement, NumericElement};
use core::ops::Neg;

mod elementary;
mod magnitude;
mod power;

use magnitude::log_magnitude;

/// Euclidean remainder of an integral-valued finite dividend modulo the
/// positive divisor `4`, without the `std`-only [`f64::rem_euclid`].
///
/// `f64` remainder (`%`) and comparison both live in `core`, so this keeps the
/// `no_std` (`--no-default-features`) build working. For integral finite
/// dividends it matches `rem_euclid` bit for bit (the `-0.0` passthrough
/// compares equal to `0.0` at every use site).
#[inline]
fn euclid_rem_4(x: f64) -> f64 {
    let r = x % 4.0;
    if r < 0.0 {
        r + 4.0
    } else {
        r
    }
}

/// Floating-point complex surface — the `num_complex::Complex` replacement.
///
/// Bounded on [`FloatElement`], which supplies the real transcendentals
/// (`exp`/`ln`/`sin`/`cos`/`atan2`/…) and the `NumericElement` arithmetic,
/// constants, `sqrt`, and `abs`. Every operation evaluates in `T`'s native
/// precision or uses wider intermediates to protect products from range loss.
impl<T: FloatElement + Neg<Output = T>> Complex<T> {
    /// The imaginary unit `i` (`0 + 1i`).
    #[inline]
    pub fn i() -> Self {
        Self {
            re: <T as NumericElement>::ZERO,
            im: <T as NumericElement>::ONE,
        }
    }

    /// The complex product with each component rounded once from its exact
    /// value: `re = ⟦ac − bd⟧` and `im = ⟦ad + bc⟧`.
    ///
    /// The `*` operator evaluates the ordinary formula, rounding each of the
    /// four real products and then their sum or difference, like
    /// `num_complex`, `rustfft`, FFTW and `NumPy`. When the two products of a
    /// component nearly cancel, that formula can lose every significant digit
    /// of the result; this method cannot. Signed zeros follow the exact sum
    /// (`(-0) - (-0) = +0`, `(-0) + (-0) = -0`), and a component overflows
    /// only when its exact value is outside the format's range.
    ///
    /// It costs several times an ordinary product, more on targets without a
    /// hardware fused multiply-add, so reach for it where cancellation
    /// matters: residuals, determinants, and reference results.
    ///
    /// ```
    /// use eunomia::Complex;
    ///
    /// let d = 2.0_f64.powi(-27);
    /// let (a, b) = (Complex::new(1.0 + d, 1.0), Complex::new(1.0 - d, 1.0));
    /// // `(1 + d)(1 - d) - 1 = -d²` exactly; the ordinary formula rounds
    /// // `1 - d²` to 1 first and returns 0.
    /// assert_eq!(a.mul_correctly_rounded(b).re, -2.0_f64.powi(-54));
    /// assert_eq!((a * b).re, 0.0);
    /// ```
    #[inline]
    pub fn mul_correctly_rounded(self, other: Self) -> Self {
        super::component_ops::exact_product(self, other)
    }

    /// Squared magnitude `re² + im²`, rounded once to the component format.
    #[inline]
    pub fn norm_sqr(self) -> T {
        let components = [self.re, self.im];
        T::component_fmadd::<false>(components, components, T::ZERO)
    }

    /// Magnitude `√(re² + im²)`, scaled so extreme magnitudes neither
    /// overflow nor underflow the intermediate squares.
    #[inline]
    pub fn norm(self) -> T {
        if !self.re.is_finite() || !self.im.is_finite() {
            return self.norm_sqr().sqrt();
        }
        let abs_re = self.re.abs();
        let abs_im = self.im.abs();
        let max = if abs_re > abs_im { abs_re } else { abs_im };
        if max == T::ZERO {
            return T::ZERO;
        }
        let x = self.re / max;
        let y = self.im / max;
        max * (x * x + y * y).sqrt()
    }

    /// L1 (taxicab) norm `|re| + |im|`.
    #[inline]
    pub fn l1_norm(self) -> T {
        self.re.abs() + self.im.abs()
    }

    /// Argument (phase) `atan2(im, re)` in radians.
    #[inline]
    pub fn arg(self) -> T {
        self.im.atan2(self.re)
    }

    /// Complex conjugate `re − im·i`.
    #[inline]
    pub fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }

    /// Scale by a real factor.
    #[inline]
    pub fn scale(self, t: T) -> Self {
        Self {
            re: self.re * t,
            im: self.im * t,
        }
    }

    /// Polar decomposition `(magnitude, argument)`.
    #[inline]
    pub fn to_polar(self) -> (T, T) {
        (self.norm(), self.arg())
    }

    /// Construct from polar form `r·(cos θ + i·sin θ)`.
    #[inline]
    pub fn from_polar(r: T, theta: T) -> Self {
        Self {
            re: r * theta.cos(),
            im: r * theta.sin(),
        }
    }

    /// `cos θ + i·sin θ` (unit-magnitude phasor).
    #[inline]
    pub fn cis(theta: T) -> Self {
        Self {
            re: theta.cos(),
            im: theta.sin(),
        }
    }

    /// Complex exponential `e^self = e^re·(cos im + i·sin im)`, holding the
    /// real factor one binary exponent below overflow so a representable
    /// component pair survives an overflowing magnitude.
    #[inline]
    pub fn exp(self) -> Self {
        if self.im == T::ZERO {
            return Self::new(self.re.exp(), self.im);
        }
        let r = self.re.exp();
        if r.is_finite() || r.is_nan() {
            return Self {
                re: r * self.im.cos(),
                im: r * self.im.sin(),
            };
        }
        // `r` is `+∞`: shift the exponent down by `ln 2`, apply the phase, and
        // scale the components back up by an exact doubling. A result that
        // still overflows is genuinely infinite and takes the naive path.
        let shifted = (self.re - T::from_f64(core::f64::consts::LN_2)).exp();
        if shifted.is_finite() {
            let two = T::from_f32(2.0);
            return Self {
                re: (shifted * self.im.cos()) * two,
                im: (shifted * self.im.sin()) * two,
            };
        }
        Self {
            re: r * self.im.cos(),
            im: r * self.im.sin(),
        }
    }

    /// Principal complex natural logarithm `ln|z| + i·arg z`, keeping the
    /// logarithmic magnitude separate from the norm so a non-finite norm
    /// does not hide a finite logarithm. The real part keeps a small relative
    /// error near the unit circle, where it vanishes.
    #[inline]
    pub fn ln(self) -> Self {
        if !self.re.is_finite() || !self.im.is_finite() {
            return Self {
                re: self.norm().ln(),
                im: self.arg(),
            };
        }
        if self.re == T::ZERO && self.im == T::ZERO {
            return Self {
                re: T::ZERO.ln(),
                im: self.arg(),
            };
        }
        Self {
            re: T::from_f64(log_magnitude(self.re.to_f64(), self.im.to_f64())),
            im: self.arg(),
        }
    }

    /// Principal complex square root (shared scaled rectangular strategy).
    #[inline]
    pub fn sqrt(self) -> Self {
        super::component_ops::principal_sqrt(self)
    }

    /// `self` raised to a real power via `z^n = r^n·e^{i·n·θ}`, with the
    /// magnitude carried as a scaled logarithm so an extreme-but-finite
    /// result never passes through an overflowing or underflowing norm.
    #[inline]
    pub fn powf(self, n: T) -> Self {
        if let Some(power) = self.axis_power(n) {
            return power;
        }
        if n == T::ZERO {
            // `z^0 = 1` on every branch; scaling the argument by zero keeps a
            // `NaN` phase `NaN`, as the legacy formula does.
            let theta = self.arg() * n;
            return Self {
                re: theta.cos(),
                im: theta.sin(),
            };
        }
        if !self.re.is_finite() || !self.im.is_finite() || !n.is_finite() {
            let r_n = self.norm().powf(n);
            let n_theta = self.arg() * n;
            return Self {
                re: r_n * n_theta.cos(),
                im: r_n * n_theta.sin(),
            };
        }
        if self.re == T::ZERO && self.im == T::ZERO {
            let r_n = self.norm().powf(n);
            let n_theta = self.arg() * n;
            return Self {
                re: r_n * n_theta.cos(),
                im: r_n * n_theta.sin(),
            };
        }
        // Every component format converts to `f64` exactly, so the result of a narrower
        // format rounds once. A large exponent amplifies any earlier rounding.
        let (re, im, n) = (self.re.to_f64(), self.im.to_f64(), n.to_f64());
        let r_n = FloatElement::exp(n * log_magnitude(re, im));
        let n_theta = n * libm::atan2(im, re);
        Self {
            re: T::from_f64(r_n * FloatElement::cos(n_theta)),
            im: T::from_f64(r_n * FloatElement::sin(n_theta)),
        }
    }

    /// A finite nonzero axis has an exact quarter-turn phase. Reduce integral
    /// exponents in binary64 (which holds every component exactly), including
    /// integers beyond the range of the signed machine integer types.
    #[inline]
    fn axis_power(self, n: T) -> Option<Self> {
        let zero = T::ZERO;
        let (component, transverse, quarter_turn) = if self.im == zero && self.re != zero {
            (self.re, self.im, if self.re < zero { 2 } else { 0 })
        } else if self.re == zero && self.im != zero {
            (self.im, self.re, if self.im < zero { 3 } else { 1 })
        } else {
            return None;
        };
        let exponent = n.to_f64();
        if !component.is_finite() || !exponent.is_finite() || exponent.trunc() != exponent {
            return None;
        }
        if exponent == 0.0 {
            return Some(Self::new(T::ONE, zero));
        }
        // The exponent is integral and finite, so its remainder modulo four is
        // one of `-3..=3` exactly; the quadrant arithmetic below stays in
        // `f64` (exact for these small integers) instead of converting back
        // to a machine integer with a bare `as` cast.
        let quarter = f64::from(quarter_turn);
        let turn = exponent % 4.0;
        // The side of the output axis follows the signed transverse input
        // through the derivative n*z^(n-1). Only its quadrant and sign matter.
        let rotation = euclid_rem_4(quarter * (turn - 1.0));
        let negative_transverse = transverse.to_f64().is_sign_negative()
            ^ exponent.is_sign_negative()
            ^ (rotation >= 2.0);
        let zero = if negative_transverse { -zero } else { zero };
        let magnitude = component.abs().powf(n);
        Some(match euclid_rem_4(quarter * turn) {
            0.0 => Self::new(magnitude, zero),
            1.0 => Self::new(zero, magnitude),
            2.0 => Self::new(-magnitude, zero),
            _ => Self::new(zero, -magnitude),
        })
    }

    /// Raises `self` to an integer power by exponentiation by squaring.
    ///
    /// Each evaluation uses logarithmically many complex products. Positive
    /// powers retry with separate exponents if an intermediate component
    /// overflows or saturates. A negative exponent
    /// takes the reciprocal after forming the positive power. A zero exponent
    /// yields `1 + 0i`.
    #[inline]
    pub fn powi(self, n: i32) -> Self {
        power::powi(self, n)
    }

    /// Complex sine.
    #[inline]
    pub fn sin(self) -> Self {
        self.trig(false)
    }

    /// Complex cosine.
    #[inline]
    pub fn cos(self) -> Self {
        self.trig(true)
    }

    #[inline]
    fn trig(self, cosine: bool) -> Self {
        if T::BYTE_WIDTH < f32::BYTE_WIDTH && self.is_finite() {
            return self.trig_widened(cosine);
        }
        let ch = self.im.cosh();
        let sh = self.im.sinh();
        if (!ch.is_finite() || !sh.is_finite()) && self.is_finite() {
            return self.trig_widened(cosine);
        }
        let sin = self.re.sin();
        let cos = self.re.cos();
        if cosine {
            Self::new(cos * ch, -(sin * sh))
        } else {
            Self::new(sin * ch, cos * sh)
        }
    }

    fn trig_widened(self, cosine: bool) -> Self {
        let (sin, cos) = libm::sincos(self.re.to_f64());
        let (real, imaginary) = if cosine { (cos, -sin) } else { (sin, cos) };
        let y = self.im.to_f64();
        if y.abs() <= 700.0 {
            return Self::new(
                T::from_f64(real * libm::cosh(y)),
                T::from_f64(imaginary * libm::sinh(y)),
            );
        }
        let imaginary = if y.is_sign_negative() {
            -imaginary
        } else {
            imaginary
        };
        let y = y.abs();
        let correction = libm::exp(-2.0 * y);
        Self::new(
            T::from_f64(scaled_exp_half(real, y, 1.0 + correction)),
            T::from_f64(scaled_exp_half(imaginary, y, 1.0 - correction)),
        )
    }

    /// Returns `true` if both `re` and `im` are finite (neither NaN nor ±∞).
    #[inline]
    pub fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    /// Returns `true` if either `re` or `im` is NaN.
    #[inline]
    pub fn is_nan(self) -> bool {
        self.re.is_nan() || self.im.is_nan()
    }

    /// Complex hyperbolic tangent via `tanh(x + iy) = (tanh x + i·tan y) /
    /// (1 + i·tanh x·tan y)`: the denominator has magnitude at least one, so
    /// no intermediate overflows, and the imaginary-axis identity
    /// `tanh(iy) = i·tan y` holds by construction.
    #[inline]
    pub fn tanh(self) -> Self {
        let real = self.re.tanh();
        let imaginary = self.im.tan();
        Complex::new(real, imaginary) / Complex::new(T::ONE, real * imaginary)
    }
}

/// Multiply a trigonometric factor by exp(y)/2 and the sinh/cosh correction.
fn scaled_exp_half(factor: f64, y: f64, correction: f64) -> f64 {
    if factor == 0.0 {
        return factor;
    }
    // Beyond this point even the smallest nonzero binary64 factor overflows.
    if y > 1500.0 {
        return f64::INFINITY.copysign(factor);
    }
    // y/4 is exact here. Apply the factor before the multiplications can
    // overflow, and halve only after lifting a possible subnormal factor.
    let quarter = libm::exp(y * 0.25);
    ((factor * quarter * 0.5) * correction) * quarter * quarter * quarter
}

#[cfg(test)]
mod tests {
    use super::Complex;

    #[test]
    fn new_and_fields() {
        let c = Complex::new(2.0_f64, -3.0);
        assert_eq!(c.re, 2.0);
        assert_eq!(c.im, -3.0);
    }

    #[test]
    fn arithmetic_matches_definition() {
        let a = Complex::new(1.0_f64, 2.0);
        let b = Complex::new(3.0_f64, -1.0);
        assert_eq!(a + b, Complex::new(4.0, 1.0));
        assert_eq!(a - b, Complex::new(-2.0, 3.0));
        // (1+2i)(3-i) = 3 - i + 6i - 2i² = 5 + 5i
        assert_eq!(a * b, Complex::new(5.0, 5.0));
        // (1+2i)/(3-i) = (1+2i)(3+i)/10 = (1+7i)/10
        let q = a / b;
        assert!((q.re - 0.1).abs() < 1e-12 && (q.im - 0.7).abs() < 1e-12);
        assert_eq!(-a, Complex::new(-1.0, -2.0));
    }

    #[test]
    fn powi_matches_analytic_dyadic_powers() {
        let z = Complex::new(1.0_f64, 1.0);
        // (1 + i)^2 = 2i, (1 + i)^4 = -4, (1 + i)^7 = 8 - 8i.
        assert_eq!(z.powi(2), Complex::new(0.0, 2.0));
        assert_eq!(z.powi(4), Complex::new(-4.0, 0.0));
        assert_eq!(z.powi(7), Complex::new(8.0, -8.0));
        assert_eq!(z.powi(0), Complex::ONE);
        assert_eq!(z.powi(1), z);
        assert_eq!(z.powi(-2), Complex::new(0.0, -0.5));
        assert_eq!(z.powi(-3), Complex::new(-0.25, -0.25));
        assert_eq!(z.powi(-3) * z.powi(3), Complex::ONE);
    }

    #[test]
    fn float_surface_matches_analytic() {
        let z = Complex::new(3.0_f64, 4.0);
        assert!((z.norm() - 5.0).abs() < 1e-12);
        assert!((z.norm_sqr() - 25.0).abs() < 1e-12);
        assert_eq!(z.conj(), Complex::new(3.0, -4.0));
        // arg(1 + i) = π/4
        let a = Complex::new(1.0_f64, 1.0);
        assert!((a.arg() - core::f64::consts::FRAC_PI_4).abs() < 1e-12);
        // e^{iπ} = -1 + 0i  (Euler's identity)
        let euler = Complex::new(0.0_f64, core::f64::consts::PI).exp();
        assert!((euler.re + 1.0).abs() < 1e-12 && euler.im.abs() < 1e-12);
        // √(2i) = 1 + i   since (1+i)² = 2i
        let s = Complex::new(0.0_f64, 2.0).sqrt();
        assert!((s.re - 1.0).abs() < 1e-12 && (s.im - 1.0).abs() < 1e-12);
        // ln(e) = 1 + 0i
        let l = Complex::new(core::f64::consts::E, 0.0).ln();
        assert!((l.re - 1.0).abs() < 1e-12 && l.im.abs() < 1e-12);
        assert_eq!(Complex::<f64>::i(), Complex::new(0.0, 1.0));
        // from_polar(2, π/2) = 0 + 2i
        let p = Complex::from_polar(2.0_f64, core::f64::consts::FRAC_PI_2);
        assert!(p.re.abs() < 1e-12 && (p.im - 2.0).abs() < 1e-12);
    }

    #[test]
    fn is_finite_and_is_nan_cover_each_component() {
        assert!(Complex::new(1.0_f64, 2.0).is_finite());
        assert!(!Complex::new(f64::INFINITY, 0.0).is_finite());
        assert!(!Complex::new(0.0, f64::NEG_INFINITY).is_finite());
        assert!(!Complex::new(f64::NAN, 0.0).is_finite());

        assert!(!Complex::new(1.0_f64, 2.0).is_nan());
        assert!(Complex::new(f64::NAN, 0.0).is_nan());
        assert!(Complex::new(0.0_f64, f64::NAN).is_nan());
        // infinity alone is not NaN
        assert!(!Complex::new(f64::INFINITY, 0.0).is_nan());
    }
}
