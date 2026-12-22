//! Gamma-function building blocks for the incomplete gamma and beta
//! functions: `1/Gamma(1 + a) - 1`, `Gamma(a)` for small `a`, the Stirling
//! remainder, the scaled `a^a e^-a / Gamma(a)` and `ln B(a, b)`.
//!
//! Nothing here forms `ln Gamma(a + b)` or `Gamma(a + b)` from a rounded sum
//! `a + b` where that rounding would be amplified by `psi(a + b) (a + b)`:
//! large arguments only enter through the Stirling remainder, whose
//! derivative is tiny.

use super::coefficients::{RGAMMA1P_TAYLOR, STIRLING};
use super::dw::{self, mul_add, Dw};
use crate::traits::NumericElement;

#[inline(always)]
fn horner(x: f64, coefficients: &[f64]) -> f64 {
    let mut sum = 0.0;
    for &c in coefficients.iter().rev() {
        sum = mul_add(sum, x, c);
    }
    sum
}

#[inline(always)]
pub(super) fn sqrt(x: f64) -> f64 {
    <f64 as NumericElement>::sqrt(x)
}

/// `1/Gamma(1 + a) - 1` for `-1/2 <= a <= 3/2`, with small relative error
/// (the function vanishes at `a = 0` and `a = 1`).
///
/// On `|a| <= 1/2` the Taylor series of the entire function `1/Gamma(1 + a)`
/// (DLMF 5.7.1); on `(1/2, 3/2]`, with `b = a - 1` exact,
/// `1/Gamma(2 + b) - 1 = (h(b) - b)/(1 + b)`.
pub(super) fn rgamma1pm1(a: f64) -> f64 {
    if a > 0.5 {
        let b = a - 1.0;
        (b * horner(b, &RGAMMA1P_TAYLOR) - b) / a
    } else {
        a * horner(a, &RGAMMA1P_TAYLOR)
    }
}

/// `Gamma(a) = product / g` for `1.5 < a <= 22`: `g = 1 + h(f) = 1/Gamma(1 + f)`
/// for the reduced `f = a - n` in `(1/2, 3/2]`, and `product` the factors
/// `f + 1, ..., f + n - 1 = a - 1` (each `a - j`, so exact) multiplied as a
/// double word, so the result is rounded about twice rather than once per
/// factor.
fn gamma_parts(a: f64) -> (Dw, f64) {
    let f = a - libm::floor(a - 0.5);
    let mut product = Dw::exact(1.0);
    let mut factor = f + 1.0;
    while factor < a {
        product = product.scaled(factor);
        factor += 1.0;
    }
    (product, 1.0 + rgamma1pm1(f))
}

/// `Gamma(a)` for `0 < a <= 22` ([`gamma_parts`] above 3/2).
pub(super) fn gamma_small(a: f64) -> f64 {
    if a <= 1.5 {
        return 1.0 / (a * (1.0 + rgamma1pm1(a)));
    }
    let (product, g) = gamma_parts(a);
    product.hi / g + product.lo / g
}

/// `1/Gamma(a)` for `0 < a <= 22`, without overflow for tiny `a`.
pub(super) fn rgamma_small(a: f64) -> f64 {
    if a <= 1.5 {
        a * (1.0 + rgamma1pm1(a))
    } else {
        let (product, g) = gamma_parts(a);
        g / product.hi * (1.0 - product.lo / product.hi)
    }
}

/// [`rgamma_small`] as a double word: `a (1 + h(a))` with the exact `1 + h`
/// up to 3/2, `(1 + h(f)) / product` above, so the only roundings are those
/// of `h` itself and of the double-word product and quotient.
pub(super) fn rgamma_small_dw(a: f64) -> Dw {
    if a <= 1.5 {
        Dw::exact(a).times(Dw::sum(1.0, rgamma1pm1(a)))
    } else {
        let f = a - libm::floor(a - 0.5);
        let (product, _) = gamma_parts(a);
        Dw::sum(1.0, rgamma1pm1(f)).over(product)
    }
}

/// Stirling remainder `ln Gamma(x) - ((x - 1/2) ln x - x + ln(2 pi)/2)` for
/// `x >= 10`, absolute error below `2^-60` (ten Bernoulli terms).
pub(super) fn stirling_remainder(x: f64) -> f64 {
    let inverse = 1.0 / x;
    inverse * horner(inverse * inverse, &STIRLING)
}

/// `psi(b) - ln(z) = psi(z) - ln z - sum_{k < n} 1/(b + k)` for `b > 0`,
/// `z = b + n >= 10` (`n = 0` from 10 on), as `(z, value)` double words:
/// `psi(z) - ln z = -1/(2z) - sum B_2k / (2k z^2k)` (ten Bernoulli terms,
/// first omitted below `3e-20`), the reciprocals and `1/(2z)` double words
/// and the rest below `1/(12 z^2)`. The caller adds `ln z`, often folded into
/// another logarithm (`ln x + ln z = ln(x z)`), so the absolute error of
/// `psi(b)` is a few `2^-64` of `max(1, |psi(b)|)`.
///
/// For the `apser` expansion, where `ln x + psi(b)` cancels: the crate's
/// `digamma` is rounded to `f64`, and that rounding alone, amplified by the
/// cancellation, was most of `apser`'s error.
pub(super) fn digamma_shifted(b: f64) -> (Dw, Dw) {
    let mut reciprocals = Dw::exact(0.0);
    let mut z = Dw::exact(b);
    while z.hi < 10.0 {
        reciprocals = reciprocals.plus(z.reciprocal());
        z = z.plus(Dw::exact(1.0));
    }
    (z, excess(z).minus(reciprocals))
}

/// `psi(z) - ln z = -1/(2z) - sum_{k=1}^{10} B_2k / (2k z^2k)` for `z >= 10`.
fn excess(z: Dw) -> Dw {
    let inverse = 1.0 / z.hi;
    let square = inverse * inverse;
    let mut tail = 0.0;
    for (k, &c) in STIRLING.iter().enumerate().rev() {
        // B_2k / (2k) = (2k - 1) B_2k / (2k (2k - 1)).
        tail = mul_add(tail, square, c * f64::from(2 * k as u32 + 1));
    }
    Dw::exact(-0.5).over(z).minus(Dw::exact(tail * square))
}

/// `a^2 psi'(b)` for `b > 0`, to a few digits (a second-order correction):
/// `sum_{k < n} (a/(b + k))^2 + a^2 psi'(z)`, `psi'(z) = 1/z + 1/(2 z^2) +
/// 1/(6 z^3) - 1/(30 z^5) + 1/(42 z^7)` for `z = b + n >= 10`. The squares
/// are of `a/(b + k)`, so nothing overflows for a tiny `b`.
pub(super) fn scaled_trigamma(a: f64, b: f64) -> f64 {
    let mut sum = 0.0;
    let mut z = b;
    while z < 10.0 {
        let r = a / z;
        sum += r * r;
        z += 1.0;
    }
    let inverse = 1.0 / z;
    let square = inverse * inverse;
    let series = inverse
        * (1.0 + inverse * (0.5 + inverse * (1.0 / 6.0 + square * (-1.0 / 30.0 + square / 42.0))));
    sum + a * a * series
}

/// `2 pi` as a double word.
const TAU_LO: f64 = 2.449_293_598_294_706_4e-16;

/// `a^a e^-a / Gamma(a)` as `(m, d)` with the value `m e^-d`, `m` a double
/// word, so that a caller multiplying by another exponential folds `d` into
/// its exponent and pays for one `exp`: below 10 `m = a^a / Gamma(a)` from
/// exact-argument `pow` and [`rgamma_small_dw`], `d = a`; from 10 on
/// `m = sqrt(a / 2 pi)` from the double-word quotient and `d` the Stirling
/// remainder.
pub(super) fn scaled_rgamma_parts_dw(a: f64) -> (Dw, f64) {
    if a < 10.0 {
        (rgamma_small_dw(a).scaled(libm::pow(a, a)), a)
    } else {
        let ratio = Dw::exact(a).over(Dw {
            hi: core::f64::consts::TAU,
            lo: TAU_LO,
        });
        (ratio.sqrt(), stirling_remainder(a))
    }
}

/// `ln Gamma(a)` for `a > 0` (initial estimates of the inverses).
pub(super) fn ln_gamma(a: f64) -> f64 {
    if a < 10.0 {
        ln_gamma_small(a)
    } else {
        (a - 0.5) * libm::log(a) - a
            + 0.5 * libm::log(core::f64::consts::TAU)
            + stirling_remainder(a)
    }
}

/// `ln Gamma(a)` for `0 < a <= 22` as a double word: `-ln a - ln(1 + h(a))`
/// up to 3/2, `ln(product) - ln(1 + h(f))` above ([`gamma_parts`]), with
/// [`dw::ln_split`] logarithms, so the absolute error is a few `2^-56`
/// rather than half an ulp of `ln Gamma(a)` and of `ln a`.
fn ln_gamma_small_dw(a: f64) -> Dw {
    if a <= 1.5 {
        dw::ln_split(a)
            .negated()
            .plus(Dw::exact(-libm::log1p(rgamma1pm1(a))))
    } else {
        let f = a - libm::floor(a - 0.5);
        let (product, _) = gamma_parts(a);
        let correction = product.lo / product.hi - libm::log1p(rgamma1pm1(f));
        dw::ln_split(product.hi).plus(Dw::exact(correction))
    }
}

/// `ln Gamma(a)` for `0 < a < 10`, from [`gamma_small`].
fn ln_gamma_small(a: f64) -> f64 {
    if a <= 1.5 {
        -libm::log(a) - libm::log1p(rgamma1pm1(a))
    } else {
        libm::log(gamma_small(a))
    }
}

/// `ln(Gamma(a + b)/Gamma(b)) - a ln b` for `b >= 10`, `a >= 0`:
/// `(a + b - 1/2) ln(1 + a/b) - a + D(a + b) - D(b)`, `D` the Stirling
/// remainder. Small when `b` is large against `a^2`.
pub(super) fn ln_gamma_ratio_excess(a: f64, b: f64) -> f64 {
    let ratio = a / b;
    let lead = (a + b - 0.5) * libm::log1p(ratio) - a;
    lead + (stirling_remainder(a + b) - stirling_remainder(b))
}

/// `1/Gamma(a + b)` for `a + b <= 22` from the rounded sum `s` and its exact
/// residual `e`: `1/Gamma(s + e) = (1 - psi(s) e) / Gamma(s)` to first order.
/// Without the correction the rounding of `s` alone costs `psi(s) s` half-ulps
/// (up to 30 near `s = 20`).
pub(super) fn rgamma_of_sum(a: f64, b: f64) -> f64 {
    let (s, e) = super::dw::two_sum(a, b);
    let correction = if e == 0.0 {
        1.0
    } else {
        1.0 - crate::traits::digamma::evaluate(s) * e
    };
    rgamma_small(s) * correction
}

/// `Gamma(1 + a)` for `0 < a < 10` from the exact `a`.
fn gamma_one_plus(a: f64) -> f64 {
    if a <= 1.5 {
        1.0 / (1.0 + rgamma1pm1(a))
    } else {
        a * gamma_small(a)
    }
}

/// `a b B(a, b) = Gamma(1 + a) Gamma(1 + b) / Gamma(a + b)` for `a, b < 10`,
/// from the exact arguments: it neither overflows nor, unless `a + b` is
/// subnormal, underflows.
pub(super) fn beta_scaled_small(a: f64, b: f64) -> f64 {
    gamma_one_plus(a) * gamma_one_plus(b) * rgamma_of_sum(a, b)
}

/// `ln B(a, b)` for `a, b > 0`.
///
/// * both below 10: `ln Gamma(a) + ln Gamma(b) - ln Gamma(a + b)` from
///   double-word logarithms ([`ln_gamma_small_dw`]);
/// * the smaller below 10: `ln Gamma(a) - a ln b - w` with the excess `w` of
///   [`ln_gamma_ratio_excess`], so `ln Gamma(b) - ln Gamma(a + b)` never
///   cancels, the first two terms as double words;
/// * both at least 10: `(a - 1/2) ln(a/(a+b)) - b ln(1 + a/b) - ln(b)/2 +
///   ln(2 pi)/2 + D(a) + D(b) - D(a+b)` (`TOMS` 708 `betaln`), every term of
///   one sign.
pub(super) fn ln_beta(a: f64, b: f64) -> f64 {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    if b < 10.0 {
        // Near the zeros of `ln B` (`B(a, b)` near 1) the rounding of the
        // three gamma factors in `B a b` was an absolute error of up to 6
        // units of `2^-53`, and up to 3 ulps elsewhere: so `ln Gamma(a) +
        // ln Gamma(b) - ln Gamma(a + b)` in double words, the last for the
        // rounded sum `s` corrected by `psi(s) e` for its exact residual `e`.
        let (sum, residual) = dw::two_sum(a, b);
        let correction = if residual == 0.0 {
            0.0
        } else {
            crate::traits::digamma::evaluate(sum) * residual
        };
        ln_gamma_small_dw(a)
            .plus(ln_gamma_small_dw(b))
            .minus(ln_gamma_small_dw(sum))
            .plus(Dw::exact(-correction))
            .value()
    } else if a < 10.0 {
        // `ln Gamma(a)` and `a ln b` can cancel (`B(a, b)` near 1 for `a`
        // near `1/b`), and `a ln b` alone carries half an ulp of `ln b`, up
        // to `a 2^-44` absolute for `b` near `1e300`; rounded, they and
        // `ln Gamma(a)` cost up to 4.7 ulps of `ln B` (and 10.8 units of
        // `2^-53` near its zeros). Both are double words, and only the
        // small excess is rounded.
        ln_gamma_small_dw(a)
            .minus(dw::ln_split(b).scaled(a))
            .plus(Dw::exact(-ln_gamma_ratio_excess(a, b)))
            .value()
    } else {
        let ratio = a / b;
        let c = ratio / (1.0 + ratio);
        let u = (a - 0.5) * libm::log(c);
        let v = b * libm::log1p(ratio);
        let w = stirling_remainder(a) + stirling_remainder(b) - stirling_remainder(a + b);
        let constant = 0.5 * libm::log(core::f64::consts::TAU);
        (u - v) + ((constant - 0.5 * libm::log(b)) + w)
    }
}

/// `exp(x^2) erfc(x)` for `x >= 0`.
///
/// `exp` of the double word `x^2` (so the large factor carries no rounding of
/// `x^2`) times `erfc` up to 26; beyond, the asymptotic series
/// `(x sqrt pi)^-1 sum (-1)^k (2k - 1)!! / (2 x^2)^k` to `k = 8`, whose first
/// omitted term is below `2^-60` there.
pub(super) fn erfcx(x: f64) -> f64 {
    if x < 0.5 {
        return libm::exp(x * x) * libm::erfc(x);
    }
    if x < 26.0 {
        let (square, residual) = super::dw::two_prod(x, x);
        return libm::exp(square) * (1.0 + residual) * libm::erfc(x);
    }
    let inverse = 1.0 / (2.0 * x * x);
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..=8 {
        term *= -f64::from(2 * k - 1) * inverse;
        sum += term;
    }
    sum * (0.5 * core::f64::consts::FRAC_2_SQRT_PI) / x
}
