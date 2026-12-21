//! Regularized incomplete gamma functions `P(a, x)` and `Q(a, x)`.
//!
//! Method selection follows `DiDonato` and Morris (1986) as refined in
//! Boost.Math: the power series for `P` below the transition, Legendre's
//! continued fraction (evaluated backward from a depth known in advance) for
//! `Q` above it, Temme's small-`a` formula for `Q` when `x < 1.1` below the
//! median and when `a <= 0.3`, `x < 1.5`, and Temme's uniform asymptotic
//! expansion (DLMF 8.12.3-4) for `a > 20`, `|x - a| < 0.4 a`, where the series
//! and the fraction would need `O(sqrt a)` terms. Each method returns the tail
//! it computes directly; the other is `1 -` that tail, which the selection
//! keeps at least about `0.45` below `x = 1.1` and `0.3` above, so neither
//! tail is ever a small difference.
//!
//! The series and the fraction share the prefactor `x^a e^-x / Gamma(a)`,
//! computed as `exp(-a phi(x/a)) a^a e^-a / Gamma(a)` with `phi(l) = l - 1 -
//! ln l` carried as a double word ([`super::dw`]), so its error does not grow
//! with the size of the exponent, and itself returned as a double word, so it
//! is rounded once with the sum or the fraction it multiplies.

use super::coefficients::RGAMMA1P_TAYLOR;
use super::coefficients::TEMME_GAMMA;
use super::dw::{self, mul_add, Dw, EULER_HI, EULER_LO};
use super::gamma_aux::{rgamma1pm1, rgamma_small_dw, scaled_rgamma_parts_dw, sqrt};

/// Relative stopping tolerance of the series and the continued fraction.
const TOLERANCE: f64 = f64::EPSILON / 16.0;

/// Hard cap on the number of series terms. The largest counts measured over
/// the regions where each method is selected are recorded in
/// `docs/design/incomplete-gamma-beta.md`; the cap only bounds the work. The
/// continued fraction's depth is known in advance ([`fraction_depth`]).
pub(super) const SERIES_CAP: u32 = 500;

/// `a phi(x/a) = x - a - a ln(x/a)` as a double word, for finite `a, x > 0`.
pub(super) fn exponent(a: f64, x: f64) -> Dw {
    let ratio = Dw::exact(x).divided(a);
    if !(super::incbeta::RATIO_MIN..=super::incbeta::RATIO_MAX).contains(&ratio.hi) {
        // `a ln(x/a)` is far from `x - a`, so nothing cancels; the logarithms
        // are still double words, since `a |ln(x/a)|` can be large.
        let log_ratio = dw::ln(Dw::exact(x)).minus(dw::ln(Dw::exact(a)));
        return Dw::sum(x, -a).minus(log_ratio.scaled(a));
    }
    let t = Dw::sum(x, -a).divided(a);
    dw::t_minus_log1p(t, ratio).scaled(a)
}

/// `x^a e^-x / Gamma(a)` for finite `a, x > 0`.
pub(super) fn prefactor(a: f64, x: f64) -> f64 {
    let (value, k) = prefactor_scaled(a, x);
    libm::scalbn(value.hi + value.lo, -k)
}

/// `x^a e^-x / Gamma(a) = m 2^-k` for finite `a, x > 0`, `m` a double word,
/// so that the series and the fraction multiply it in and round once.
///
/// For `a < 10` and `x < 700`, while the value is above `1e-250`, the product
/// of exact-argument `pow` and `exp` and [`rgamma_small_dw`] (fewer roundings
/// than the exponent form), `k = 0`. Otherwise `exp(-a phi(x/a)) a^a e^-a /
/// Gamma(a)` through [`dw::exp_neg_times`], which keeps `m` near 1, so the
/// double-word products never form subnormal residuals (each costs a
/// microcode assist on x86) and the deep tails keep the same accuracy. The roundings left are
/// those of `pow`, `exp` and the expansions, about one ulp together;
/// rounding each factor and product, as before, added up to two more.
pub(super) fn prefactor_scaled(a: f64, x: f64) -> (Dw, i32) {
    if a < 10.0 && x < 700.0 {
        let power = libm::pow(x, a);
        let decay = libm::exp(-x);
        if power < 1e290 && power * decay > 1e-250 {
            let (hi, lo) = dw::two_prod(power, decay);
            return (Dw { hi, lo }.times(rgamma_small_dw(a)), 0);
        }
    }
    let (multiplier, shift) = scaled_rgamma_parts_dw(a);
    let e = exponent(a, x).plus(Dw::exact(shift));
    // Beyond 1500 (or NaN from an overflowing exponent) the value is zero.
    if e.hi.is_nan() || e.hi >= 1500.0 {
        return (Dw::exact(0.0), 0);
    }
    let (value, k) = dw::exp_neg_times(e, multiplier);
    (value, -k)
}

/// `sum x^n / ((a + 1) ... (a + n))`, `n >= 0`, so that
/// `P = prefactor sum / a` (DLMF 8.7.1). Selected only where `x < a + 1/3`
/// or `x < 1.1`, so the terms decrease from the start.
///
/// A forward pass finds the number of terms `n`; the sum is then evaluated
/// in nested form `1 + r_1 (1 + r_2 (1 + ...))`, `r_k = x/(a + k)`, from the
/// inside out, where each level damps the error of the one inside it by
/// `r_k`; the forward running product carried about `n/4` ulps into the
/// largest terms (4.5 ulps measured at `a = 5.4`, `x = 4.07`, 27 terms).
/// Near the transition `r_k` is close to 1 for the first levels, so their
/// four roundings each still added up to 3.4 ulps (`a` near 15); the last
/// [`SERIES_DW_LEVELS`] levels are double words (the sum alone then within
/// 2.2 ulps, replayed against mpmath; 1.7 with four levels, but `P` with the
/// prefactor measured 2.04 and 2.01, so two suffice), and the sum is
/// returned as one, to be rounded once with the prefactor.
fn lower_series(a: f64, x: f64) -> (Dw, u32) {
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 0;
    while n < SERIES_CAP {
        n += 1;
        term *= x / (a + f64::from(n));
        sum += term;
        if term <= sum * TOLERANCE {
            break;
        }
    }
    let mut nested = 1.0;
    for k in (SERIES_DW_LEVELS + 1..=n).rev() {
        nested = mul_add(x / (a + f64::from(k)), nested, 1.0);
    }
    let mut nested = Dw::exact(nested);
    for k in (1..=SERIES_DW_LEVELS.min(n)).rev() {
        let ratio = Dw::exact(x).over(Dw::sum(a, f64::from(k)));
        nested = ratio.times(nested).plus(Dw::exact(1.0));
    }
    (nested, n)
}

/// The levels of [`lower_series`] evaluated as double words.
const SERIES_DW_LEVELS: u32 = 2;

/// Legendre's continued fraction (DLMF 8.9.2), `Q = prefactor * fraction`,
/// `fraction = 1/(b_0 + a_1/(b_1 + a_2/(b_2 + ...)))`, `a_n = -n (n - a)`,
/// `b_n = x + 2n + 1 - a`, evaluated backward from the depth
/// [`fraction_depth`].
///
/// Backward evaluation is stable: each level damps the error of the one
/// inside it, where a forward modified Lentz pass multiplies `n` rounded
/// correction factors (about `n/2` ulps, 40 measured at `a = 0.05`,
/// `x = 1.8`). The depth is known in advance, so there is one pass and one
/// division per level.
///
/// The last step, `1/((x - a) + 1 + t_1)`, cancels: just above the
/// transition `t_1` is about `-0.75` against `1 + (x - a)`, and the rounding
/// of `x + 1 - a` alone cost up to 4 ulps (5.1 measured over the fraction's
/// region for `a <= 20`). So `x - a` is an exact two-sum, the last sum and
/// the reciprocal are double words, and the fraction is returned as one, to
/// be rounded once with the prefactor: `Q = prefactor / denominator`, one
/// double-word quotient. The levels' own roundings, damped on the way up,
/// leave about 1.5 ulps of the fraction (replayed against mpmath); the last
/// two levels as double words as well left 1.0, but `Q` with the prefactor
/// measured no better than with the sum alone (2.57 ulps for `a <= 20`).
fn upper_fraction(a: f64, x: f64) -> (Dw, u32) {
    let depth = fraction_depth(a, x);
    (fraction_denominator(a, x, depth), depth)
}

/// The fraction's denominator `(x - a) + 1 + t_1`, evaluated backward from
/// `depth`, as a double word: the fraction is its reciprocal.
pub(super) fn fraction_denominator(a: f64, x: f64, depth: u32) -> Dw {
    let (d_hi, d_lo) = dw::two_sum(x, -a);
    let mut tail = 0.0;
    for k in (1..=depth).rev() {
        let i = f64::from(k);
        let denominator = d_hi + (2.0 * i + 1.0) + tail;
        tail = -i * (i - a) / denominator;
    }
    let (s, e) = dw::two_sum(d_hi, 1.0);
    Dw::sum(s, tail).plus(Dw::exact(e + d_lo))
}

/// The depth from which [`upper_fraction`]'s backward evaluation has a
/// truncation error below `2^-57` of the value, for `x >= 1.1`,
/// `x - 1/(3x) >= a` (and `x >= 1.4 a` for `a > 20`).
///
/// The tail at depth `n` is damped by about `exp(-4 sqrt(n x))` on its way
/// up (the levels' derivatives `t_(k-1)^2 / a_k` approach
/// `1 - 2 sqrt(x/k)`), which with the slower start near the transition
/// `x ~ a` gives the fit `max((1.7 + 9.3/sqrt x)^2, min(24, 13 sqrt(a/(x -
/// a)) + 3))`, the second term scaled by `(200/a)^(1/4)` (plus one) above
/// `a = 200`. It is fitted to the smallest sufficient depths computed at 30
/// digits on a grid over the region (`scripts/generate_incomplete_gamma_beta.py`
/// prints them) with at least one level to spare, and the unit tests check
/// on random points over the region (67 737 of 200 000 draws land in it)
/// that evaluating 60 levels deeper changes the denominator only within
/// rounding: by at most 2 `f64::EPSILON` (1.0 measured), the size of the
/// evaluation's own rounding, not by a truncation error.
pub(super) fn fraction_depth(a: f64, x: f64) -> u32 {
    let mut near = if x > a {
        (13.0 * sqrt(a / (x - a)) + 3.0).min(24.0)
    } else {
        24.0
    };
    if a > 200.0 {
        // Far above `a = 200` the start is faster again (3 levels suffice
        // at `a = 1e6`, `x = 1.4 a`).
        near = near * sqrt(sqrt(200.0 / a)) + 1.0;
    }
    let far = 1.7 + 9.3 / sqrt(x);
    // At most 112 for x >= 1.1.
    libm::ceil((far * far).max(near)) as u32
}

/// `1/(k + 2)!`, k = 0..=15: `(e^y - 1 - y)/y^2` for `|y| <= 0.6`, first
/// omitted term below `2^-59`.
const EXPM1_EXCESS: [f64; 16] = [
    1.0 / 2.0,
    1.0 / 6.0,
    1.0 / 24.0,
    1.0 / 120.0,
    1.0 / 720.0,
    1.0 / 5_040.0,
    1.0 / 40_320.0,
    1.0 / 362_880.0,
    1.0 / 3_628_800.0,
    1.0 / 39_916_800.0,
    1.0 / 479_001_600.0,
    1.0 / 6_227_020_800.0,
    1.0 / 87_178_291_200.0,
    1.0 / 1_307_674_368_000.0,
    1.0 / 20_922_789_888_000.0,
    1.0 / 355_687_428_096_000.0,
];

/// `Q(a, x)` for `a < 1.4`, `x < 1.1` and for `a <= 0.3`, `x < 1.5`
/// (Temme's form, as `DiDonato` and Morris use it for `a < 1`, `x < 1.1`):
/// `Gamma(a, x) = (Gamma(1 + a) - x^a)/a - x^a S` with
/// `S = sum_{n >= 1} (-x)^n / (n! (a + n))`, that is
/// `Q = -a (G + S + a G S)` with `G = (x^a / Gamma(1 + a) - 1)/a`.
///
/// For `x` above `e^-gamma` the two parts cancel: as `a -> 0`,
/// `G + S -> -E_1(x) = gamma + ln x - Ein(x)`, which is five times smaller
/// than its terms at `x = 1`. So the leading parts, Euler's constant,
/// `ln x` and the first four terms of `S`, are double words; what is rounded
/// is `O(a)` beside them or below a hundredth of `S`.
fn upper_small_a(a: f64, x: f64) -> (f64, u32) {
    let lnx = dw::ln(Dw::exact(x));
    // h = 1/Gamma(1 + a) - 1 and h/a, the latter with its leading Euler
    // constant exact where the Taylor series is used.
    let (h, h_over_a) = if a <= 0.5 {
        let rest = a * horner(a, &RGAMMA1P_TAYLOR[1..]);
        (
            a * (EULER_HI + rest),
            Dw::sum(EULER_HI, EULER_LO).plus(Dw::exact(rest)),
        )
    } else {
        let h = rgamma1pm1(a);
        (h, Dw::exact(h / a))
    };
    // p/a = (x^a - 1)/a = ln x + (e^y - 1 - y)/a, y = a ln x.
    let y = a * lnx.hi;
    let p_excess = y * lnx.hi * horner(y, &EXPM1_EXCESS);
    let p_over_a = lnx.hi + p_excess;
    // S: length from a forward pass; the first four terms as double words,
    // the rest nested from the inside out.
    let mut term = 1.0;
    let mut running = 0.0;
    let mut n = 0;
    while n < SERIES_CAP {
        n += 1;
        let nf = f64::from(n);
        term *= -x / nf;
        let contribution = term / (a + nf);
        running += contribution;
        if n >= 4 && contribution.abs() <= running.abs() * TOLERANCE {
            break;
        }
    }
    let mut coefficient = Dw::exact(-x);
    let mut s = Dw::exact(0.0);
    for k in 1..=4_u32 {
        let kf = f64::from(k);
        if k > 1 {
            coefficient = coefficient.scaled(-x).divided(kf);
        }
        s = s.plus(coefficient.over(Dw::sum(a, kf)));
    }
    let mut nested = 0.0;
    for k in (5..=n.max(4)).rev() {
        let kf = f64::from(k);
        nested = mul_add(-x / (kf + 1.0), nested, 1.0 / (a + kf));
    }
    let tail = coefficient.hi * (-x / 5.0) * nested;
    let s = s.plus(Dw::exact(tail));
    let core = h_over_a.plus(lnx).plus(s);
    let g = h_over_a.hi + p_over_a + h * p_over_a;
    let small = p_excess + h * p_over_a + a * g * s.hi;
    (-a * (core.hi + (core.lo + small)), n)
}

#[inline(always)]
fn horner(x: f64, coefficients: &[f64]) -> f64 {
    let mut sum = 0.0;
    for &c in coefficients.iter().rev() {
        sum = mul_add(sum, x, c);
    }
    sum
}

/// Temme's uniform expansion (DLMF 8.12.3, 8.12.4, 8.12.8):
/// `Q = erfc(eta sqrt(a/2))/2 + R`, `P = erfc(-eta sqrt(a/2))/2 - R`,
/// `R = exp(-a eta^2/2) / sqrt(2 pi a) sum c_k(eta) a^-k`, `a eta^2 / 2 =
/// a phi(x/a)`. The `erfc` argument `sqrt(a phi)` is a double word; its low
/// part enters through `erfc'(y) = -2/sqrt(pi) exp(-y^2)`.
fn temme(a: f64, x: f64) -> (f64, f64) {
    let e = exponent(a, x);
    let y = e.sqrt();
    let eta = libm::copysign(sqrt(2.0 * e.hi / a), x - a);
    let inverse = 1.0 / a;
    let mut series = 0.0;
    for table in TEMME_GAMMA.iter().rev() {
        series = mul_add(series, inverse, horner(eta, table));
    }
    let (remainder, correction) = if e.hi < 1500.0 {
        let scale = series / sqrt(core::f64::consts::TAU * a);
        (
            dw::exp_neg_scaled(e, scale),
            y.lo * core::f64::consts::FRAC_2_SQRT_PI * libm::exp(-e.hi),
        )
    } else {
        (0.0, 0.0)
    };
    let main = 0.5 * (libm::erfc(y.hi) - correction);
    if x >= a {
        let q = main + remainder;
        (0.5 + (0.5 - q), q)
    } else {
        let p = main - remainder;
        (p, 0.5 + (0.5 - p))
    }
}

/// Which representation [`evaluate`] chose; exposed for the bounded-work tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Method {
    Series,
    Fraction,
    SmallA,
    Temme,
}

pub(super) fn select(a: f64, x: f64) -> Method {
    if x < 1.1 {
        // Switch at about the median, `P(a, x) = 1/2` (within 0.05 in `a`
        // for `x < 1.1`), so that the tail taken as `1 -` the other is at
        // least about 0.45. Boost's `a > -0.4/ln x` and `a > 0.75 x` sat
        // below it and left a `Q = 1 - P` down to 0.24 (10 ulps measured).
        let median = if x < 0.5 {
            (-0.75 / libm::log(x)).min(x + 0.3)
        } else {
            x + 0.3
        };
        if a > median {
            Method::Series
        } else {
            Method::SmallA
        }
    } else if x < 1.5 && a <= 0.3 {
        // The fraction is at its slowest here (87 to 112 levels); the
        // small-a form needs about 20 terms and measures as accurate (at
        // most 2 ulps against 2.8). Above a = 0.3 its `O(a)` terms, rounded
        // beside a sum that cancels more as `x` grows, reach 6 ulps.
        Method::SmallA
    } else if a > 20.0 && (x - a).abs() < 0.4 * a {
        Method::Temme
    } else if x - 1.0 / (3.0 * x) < a {
        Method::Series
    } else {
        Method::Fraction
    }
}

/// `(P(a, x), Q(a, x), terms)` for finite `a > 0`, finite `x > 0`.
pub(super) fn evaluate(a: f64, x: f64) -> (f64, f64, u32) {
    let (p, q, n, _) = evaluate_with_prefactor(a, x);
    (p, q, n)
}

/// [`evaluate`] plus the prefactor `x^a e^-x / Gamma(a)` where the method
/// computed it (the series and the fraction), so the inverse's derivative
/// does not compute it again.
pub(super) fn evaluate_with_prefactor(a: f64, x: f64) -> (f64, f64, u32, Option<f64>) {
    match select(a, x) {
        Method::Series => {
            let (pre, k) = prefactor_scaled(a, x);
            if pre.hi == 0.0 {
                return (0.0, 1.0, 0, Some(0.0));
            }
            let (sum, n) = lower_series(a, x);
            let p = pre.times(sum).divided(a);
            let p = libm::scalbn(p.hi + p.lo, -k);
            (
                p,
                0.5 + (0.5 - p),
                n,
                Some(libm::scalbn(pre.hi + pre.lo, -k)),
            )
        }
        Method::Fraction => {
            let (pre, k) = prefactor_scaled(a, x);
            if pre.hi == 0.0 {
                return (1.0, 0.0, 0, Some(0.0));
            }
            let (denominator, n) = upper_fraction(a, x);
            let q = pre.over(denominator);
            let q = libm::scalbn(q.hi + q.lo, -k);
            (
                0.5 + (0.5 - q),
                q,
                n,
                Some(libm::scalbn(pre.hi + pre.lo, -k)),
            )
        }
        Method::SmallA => {
            let (q, n) = upper_small_a(a, x);
            (0.5 + (0.5 - q), q, n, None)
        }
        Method::Temme => {
            let (p, q) = temme(a, x);
            (p, q, TEMME_GAMMA.len() as u32, None)
        }
    }
}

/// `(P, Q)` with the domain edges of the public contract.
pub(super) fn gamma_pq(a: f64, x: f64) -> (f64, f64) {
    if a.is_nan() || x.is_nan() || a <= 0.0 || x < 0.0 {
        return (f64::NAN, f64::NAN);
    }
    if x == 0.0 {
        return (0.0, 1.0);
    }
    if a == f64::INFINITY {
        return if x == f64::INFINITY {
            (f64::NAN, f64::NAN)
        } else {
            (0.0, 1.0)
        };
    }
    if x == f64::INFINITY {
        return (1.0, 0.0);
    }
    let (p, q, _) = evaluate(a, x);
    (p, q)
}

/// `Q(a, x) / prefactor(a, x) = Gamma(a, x) e^x x^-a` for finite `a > 0`,
/// `x > 0`: the continued fraction itself where it is selected (so it stays
/// finite when the prefactor underflows), else the quotient.
pub(super) fn upper_scaled(a: f64, x: f64) -> f64 {
    if select(a, x) == Method::Fraction {
        upper_fraction(a, x).0.reciprocal().value()
    } else {
        evaluate(a, x).1 / prefactor(a, x)
    }
}
