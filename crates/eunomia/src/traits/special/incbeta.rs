//! Regularized incomplete beta function `I_x(a, b)` and its complement.
//!
//! The region logic and the expansions are those of `DiDonato` and Morris,
//! Algorithm 708 (`BRATIO`, ACM TOMS 18, 1992), as maintained in R's
//! `toms708.c`: the power series `bpser`, the finite sum `bup`, the continued
//! fraction `bfrac`, the asymptotic expansions `bgrat` (large `a`, `b <= 1`)
//! and `basym` (large `a` and `b` near the mean), and `apser`/`fpser` for
//! vanishing parameters. Each returns the tail it computes directly and the
//! selection makes that the one which is not close to 1.
//!
//! What differs from `BRATIO`, besides the evaluation details noted on each
//! expansion (`apser` to second order, backward fractions, double-word sums)
//! and the step for parameters whose sum overflows, is the prefactor
//! `x^a y^b / B(a, b)`: it is computed from the exponent `a phi(x/x0) +
//! b phi(y/y0)` carried as a double word (`x0 = a/(a+b)`, [`super::dw`]),
//! with Stirling remainders for the large parameters and exact-argument `pow`
//! for the small ones, so it is not limited by the rounding of
//! `a ln x + b ln y - ln B(a, b)`. The argument
//! pair `(x, y)` keeps track of which of the two is the exact input, so that
//! `y^b` for a large `b` is never the power of a rounded `1 - x`.

use super::dw::{self, mul_add, Dw};
use super::erf::erfcx_positive;
use super::gamma_aux::{
    beta_scaled_small, digamma_shifted, rgamma1pm1, scaled_rgamma_parts_dw, scaled_trigamma, sqrt,
    stirling_remainder,
};
use super::incgamma;

/// Tolerance of the series and expansions, relative to their sum.
const TOLERANCE: f64 = f64::EPSILON / 16.0;

/// `f64::EPSILON`, the scale of `BRATIO`'s region thresholds.
const EPS: f64 = f64::EPSILON;

/// Caps on the number of terms; the counts measured over the regions where
/// each method is selected are recorded in the design note.
pub(super) const SERIES_CAP: u32 = 1_000;
pub(super) const FRACTION_CAP: u32 = 2_000;

/// `(x, y)` with `x + y = 1` exactly: the smaller one is an exact input and
/// the larger is that input's rounded complement.
#[derive(Clone, Copy, Debug)]
pub(super) struct Arg {
    pub(super) x: f64,
    pub(super) y: f64,
}

impl Arg {
    pub(super) fn new(x: f64) -> Self {
        Self { x, y: 1.0 - x }
    }

    pub(super) fn swapped(self) -> Self {
        Self {
            x: self.y,
            y: self.x,
        }
    }

    /// `x` exactly, as a double word.
    pub(super) fn x_dw(self) -> Dw {
        if self.x <= self.y {
            Dw::exact(self.x)
        } else {
            Dw::sum(1.0, -self.y)
        }
    }

    /// `ln x` from the exact one of the pair.
    pub(super) fn ln_x(self) -> f64 {
        if self.x <= self.y {
            libm::log(self.x)
        } else {
            libm::log1p(-self.y)
        }
    }

    /// `x^p` from the exact one of the pair: `pow` of the rounded `x` times
    /// `(1 + lo/hi)^p` for its residual.
    pub(super) fn pow_x(self, p: f64) -> f64 {
        if self.x <= self.y {
            return libm::pow(self.x, p);
        }
        let x = self.x_dw();
        let correction = p * (x.lo / x.hi);
        let factor = if correction.abs() < 1e-8 {
            1.0 + correction
        } else {
            libm::exp(p * libm::log1p(x.lo / x.hi))
        };
        libm::pow(x.hi, p) * factor
    }

    pub(super) fn pow_y(self, p: f64) -> f64 {
        self.swapped().pow_x(p)
    }
}

/// `a - (a + b) x = (a + b) y - b` as a double word, from whichever of
/// `x` and `y` is the exact input, with a relative error of a few `2^-106`
/// however much it cancels.
///
/// It is `(a - b x) - a x` (or `(a y - b) + b y`) with each product an exact
/// double word: near the mean of a skewed pair the two large terms cancel to
/// about `sqrt(min(a, b))` times the deviate, and the rest is added to the
/// small difference. Formed from the rounded complement instead, as
/// `a - (a + b) (1 - y)`, the product's cross term `(a + b) y` (of the size
/// of the smaller parameter) was rounded before the difference cancelled
/// at the size of `a + b`: an absolute error of about `2^-53 min(a, b)`
/// against a width of `sqrt(min(a, b))` (587 ulps measured at
/// `1 - I_1.002e-16(1e6, 1e22)`, and the wrong tail, 1/2 instead of 1, at
/// `I_1e-230(1e60, 1e290)`). Formed as `a - (a + b) x` with `a + b` a
/// double word, the rounding of its low part times `x`, about `2^-106 a`,
/// was still a relative `2^-106 sqrt(a)` of `lambda` per unit of the
/// deviate: 309 ulps in a tail of `1e-288` at
/// `I_1.19e-26(5.0e37, 4.2e63)`.
pub(super) fn lambda(a: f64, b: f64, arg: Arg) -> Dw {
    if arg.x <= arg.y {
        Dw::exact(a)
            .minus(product(b, arg.x))
            .minus(product(a, arg.x))
    } else {
        product(a, arg.y)
            .minus(Dw::exact(b))
            .plus(product(b, arg.y))
    }
}

/// The exact product `p q` as a double word.
fn product(p: f64, q: f64) -> Dw {
    let (hi, lo) = dw::two_prod(p, q);
    Dw { hi, lo }
}

/// `a (t - ln(1 + t))` with `1 + t = r = p / a`, all double words, given
/// `p` as `2^k p`. Where `r` is too large or too small to be a double word
/// with a full low part, `(p - a) - a (ln p - ln a)` with double-word
/// logarithms instead: there `a ln r` is not close to `p - a`, so nothing
/// cancels. `k` is nonzero only for a subnormal exact input
/// ([`beta_exponent`]), where `p` itself would be subnormal: the logarithm
/// is then taken of the scaled `p` and `k ln 2` taken off it.
fn weighted_exponent(a: f64, t: Dw, p: Dw, k: i32) -> Dw {
    let r = p.divided(a);
    if k == 0 {
        return if (RATIO_MIN..=RATIO_MAX).contains(&r.hi) {
            dw::t_minus_log1p(t, r).scaled(a)
        } else {
            let log_ratio = dw::ln(p).minus(dw::ln(Dw::exact(a)));
            p.minus(Dw::exact(a)).minus(log_ratio.scaled(a))
        };
    }
    // `r 2^k` can overflow (or exceed the range scaled back) when `a` is
    // far below `p`: then `p` itself is normal, so the unscaled form, which
    // takes the logarithmic branch there, is exact enough. Without this an
    // infinite `r` reached `t_minus_log1p` (`1 - I` wrong in its leading
    // digit at `(1.96e-160, f64::MAX, 2.2e-308)`).
    if !r.hi.is_finite() || libm::scalbn(r.hi, -k) > RATIO_MAX {
        return weighted_exponent(a, t, scale_dw(p, -k), 0);
    }
    // `r 2^k`, compared with the scaled range, so that no subnormal value
    // is formed unless it is needed (a microcode assist each on x86).
    if r.hi >= libm::scalbn(RATIO_MIN, k) {
        return dw::t_minus_log1p(t, scale_dw(r, -k)).scaled(a);
    }
    // `p < 1e-280 a`: `p - a` is `-a` to far below its last bit.
    let log_ratio = dw::ln(p).minus(dw::ln(Dw::exact(a))).minus(ln2_times(k));
    Dw::exact(-a).minus(log_ratio.scaled(a))
}

/// `k ln 2` as a double word, exact in its high part for `|k| < 2^20`.
fn ln2_times(k: i32) -> Dw {
    let k = f64::from(k);
    Dw::sum(k * dw::LN2_HI, k * dw::LN2_LO)
}

/// The power of two by which a subnormal exact input is scaled before it
/// forms products or logarithms: `2^600` brings the whole subnormal range
/// to `[2^-474, 2^-422)`, where a product with any parameter is an exact
/// double word (a subnormal product keeps only the bits above `2^-1074`:
/// about 10 of them near `1e-321`).
pub(super) const SUBNORMAL_SHIFT: i32 = 600;

/// The range of `x/x0` (and `x/a` for the gamma prefactor) in which the
/// ratio is a double word whose low part has not underflowed.
pub(super) const RATIO_MIN: f64 = 1e-280;
pub(super) const RATIO_MAX: f64 = 1e280;

/// `a phi(x/x0) + b phi(y/y0)`, `phi(l) = l - 1 - ln l`, `x0 = a/(a+b)`:
/// the exponent with `x^a y^b = x0^a y0^b exp(-E)`.
///
/// `lambda` ([`lambda`]) carries the cancellation. Of `(a + b) x` and
/// `(a + b) y`, the side of the exact input (the smaller of `x` and `y`) is
/// formed from exact products, because it can be tiny: taken as `a - lambda`
/// it would keep only `lambda`'s low word, a relative `2^-53` once
/// `(a + b) x < 2^-53 a`, and `a ln(px/a)` would carry `a` times that (20
/// ulps measured at `I_1.39e-20(12.2, 4390)`). The other side is at least
/// `(a + b)/2` and follows from `lambda` without cancelling.
pub(super) fn beta_exponent(a: f64, b: f64, arg: Arg) -> Dw {
    let l = lambda(a, b, arg);
    // A subnormal exact input is scaled by 2^SUBNORMAL_SHIFT first, and the
    // logarithm takes the shift off: its products with the parameters, and
    // their sum, would otherwise be rounded to the subnormal grid
    // (`I_1e-323(0.05, 24.2)` came out a relative 5e-4 off, 3.6e12 ulps).
    let x_exact = arg.x <= arg.y;
    let small = if x_exact { arg.x } else { arg.y };
    let (scaled, k) = if small >= f64::MIN_POSITIVE {
        (small, 0)
    } else {
        (libm::scalbn(small, SUBNORMAL_SHIFT), SUBNORMAL_SHIFT)
    };
    let side = product(a, scaled).plus(product(b, scaled));
    let ((px, kx), (py, ky)) = if x_exact {
        ((side, k), (Dw::exact(b).plus(l), 0))
    } else {
        ((Dw::exact(a).minus(l), 0), (side, k))
    };
    let ea = weighted_exponent(a, l.negated().divided(a), px, kx);
    let eb = weighted_exponent(b, l.divided(b), py, ky);
    ea.plus(eb)
}

/// `x0^a y0^b / B(a, b)` for `max(a, b) >= 10` as `(m, d)` with the value
/// `m e^-d`, `s` the smaller parameter and `l` the larger:
/// `K(s) exp(D(a + b) - D(l)) / sqrt(1 + s/l)`, `K(s) = s^s e^-s / Gamma(s)`
/// ([`scaled_rgamma_parts_dw`]), `D` the Stirling remainder; `m` and `d` are
/// double words. The rounding of `a + b` enters only through `D`, whose
/// derivative is below `1/(12 l^2)`.
///
/// For `s < 10`, `d` is `s` minus the remainders: rounded once, it carried
/// half an ulp of `s` into the exponent, up to 4 ulps of the result for `s`
/// just below 10 (8 measured with the other roundings at `s = 8.88`).
pub(super) fn central_factor(a: f64, b: f64) -> (Dw, Dw) {
    let (s, l) = if a <= b { (a, b) } else { (b, a) };
    let (multiplier, shift) = scaled_rgamma_parts_dw(s);
    let d = stirling_remainder(a + b) - stirling_remainder(l);
    let root = Dw::exact(s).divided(l).plus(Dw::exact(1.0)).sqrt();
    (multiplier.over(root), Dw::sum(shift, -d))
}

/// `2^scale x^a y^b / B(a, b)` (`TOMS` 708 `brcomp`, scaled).
pub(super) fn brcomp_scaled(a: f64, b: f64, arg: Arg, scale: i32) -> f64 {
    if arg.x == 0.0 || arg.y == 0.0 {
        return 0.0;
    }
    if a.max(b) < 10.0 {
        // 1/B = a b / (a b B), the latter from exact-argument gammas.
        let value = (arg.pow_x(a) * a) * (arg.pow_y(b) * b) / beta_scaled_small(a, b);
        return libm::scalbn(value, scale);
    }
    let (multiplier, shift) = central_factor(a, b);
    let mut e = beta_exponent(a, b, arg).plus(shift);
    if scale != 0 {
        e = e.minus(ln2_times(scale));
    }
    times_exp_neg(multiplier, e)
}

/// `m e^-e`, rounded once; zero beyond `e = 1500` (or for a NaN exponent,
/// which only an overflowing one gives).
#[inline]
fn times_exp_neg(multiplier: Dw, e: Dw) -> f64 {
    if e.hi.is_nan() || e.hi >= 1500.0 {
        return 0.0;
    }
    let (value, k) = dw::exp_neg_times(e, multiplier);
    libm::scalbn(value.hi + value.lo, k)
}

pub(super) fn brcomp(a: f64, b: f64, arg: Arg) -> f64 {
    brcomp_scaled(a, b, arg, 0)
}

/// Power series for `I_x(a, b)` (`bpser`), for `b <= 1` or `b x <= 0.7`:
/// `x^a / (a B(a, b)) [1 + a sum_{n >= 1} (1 - b)_n x^n / (n! (a + n))]`.
fn bpser(a: f64, b: f64, arg: Arg) -> (f64, u32) {
    if arg.x == 0.0 {
        return (0.0, 0);
    }
    // x^a / (a B(a, b)): with small parameters `b x^a / (a b B)` from
    // exact-argument gammas; otherwise the full prefactor over `a y^b`,
    // scaled by 2^128 until the end so that a factor or prefactor below the
    // normal range (for a result just above it) loses nothing, as in `bup`.
    if a.max(b) < 10.0 {
        let factor = arg.pow_x(a) * b / beta_scaled_small(a, b);
        bpser_series(a, b, arg, factor)
    } else {
        let factor = brcomp_scaled(a, b, arg, 128) / (a * arg.pow_y(b));
        let (w, n) = bpser_series(a, b, arg, factor);
        (libm::scalbn(w, -128), n)
    }
}

/// [`bpser`] given its factor `x^a / (a B(a, b))`.
fn bpser_series(a: f64, b: f64, arg: Arg, factor: f64) -> (f64, u32) {
    if factor == 0.0 || a <= 0.1 * EPS {
        return (factor, 0);
    }
    // The terms fall off like `x^n`: up to about a hundred of them are added
    // to a sum they barely change, each with a rounding of the whole sum
    // (8.9 ulps measured at `I_0.7035(121.5, 0.0114)`, where `a sum` is 2.4
    // against 1), so the sum is compensated (two-sum, branch-free).
    let tolerance = TOLERANCE / a;
    let mut c = 1.0;
    let mut sum = 0.0;
    let mut compensation = 0.0;
    let mut n = 0;
    while n < SERIES_CAP {
        n += 1;
        let nf = f64::from(n);
        c *= (0.5 - b / nf + 0.5) * arg.x;
        let w = c / (a + nf);
        let (s, e) = dw::two_sum(sum, w);
        sum = s;
        compensation += e;
        if w.abs() <= tolerance {
            break;
        }
    }
    (factor * mul_add(a, sum + compensation, 1.0), n)
}

/// `I_x0(a0, b0)` and its complement for `a0, b0 <= 1`, `x0 <= 1/2` and
/// `x0^a0 > 1/2` (outside `fpser` and `apser`), each computed directly where
/// it is the smaller.
///
/// Which one that is follows from `bpser`'s own factor `F = x0^a0/(a0 B)`
/// and an estimate of its series, `I = F (1 + a0 S)`: the first three terms
/// of `S` and a geometric bound for the rest, `|S|` within a few per cent,
/// so the tail computed directly is never much above 1/2. Both factors share
/// `a0 b0 B(a0, b0)`. (Computing `BRATIO`'s tail first and the other one
/// only when the first came out above 1/2 doubled the cost there.)
fn small_pair(
    a0: f64,
    b0: f64,
    arg0: Arg,
    count: &mut dyn FnMut((f64, u32)) -> f64,
) -> (f64, f64, Method) {
    let x0 = arg0.x;
    let scaled = beta_scaled_small(a0, b0);
    let factor = arg0.pow_x(a0) * b0 / scaled;
    let mut c = (1.0 - b0) * x0;
    let mut estimate = c / (a0 + 1.0);
    for n in [2.0, 3.0] {
        c *= (n - b0) / n * x0;
        estimate += c / (a0 + n);
    }
    // The ratio of later terms is below x0, so they sum to at most
    // c x0 / ((1 - x0)(a0 + 4)).
    estimate += c * x0 / ((1.0 - x0) * (a0 + 4.0));
    if factor * mul_add(a0, estimate, 1.0) <= 0.5 {
        let w = count(bpser_series(a0, b0, arg0, factor));
        (w, 0.5 + (0.5 - w), Method::Bpser)
    } else if x0 >= 0.3 {
        let complement_factor = arg0.pow_y(b0) * a0 / scaled;
        let w1 = count(bpser_series(b0, a0, arg0.swapped(), complement_factor));
        (0.5 + (0.5 - w1), w1, Method::BpserComplement)
    } else {
        let w1 = bup(b0, a0, arg0.swapped(), 20);
        let w1 = bgrat(b0 + 20.0, a0, arg0.swapped(), w1);
        (0.5 + (0.5 - w1), w1, Method::BupBgrat)
    }
}

/// `I_x(a, b) - I_x(a + n, b)` (`bup`), `x^a y^b / (a B(a, b))` times
/// `sum_{i < n} d_i`, `d_{i+1} = d_i x (a + b + i)/(a + 1 + i)`.
///
/// The terms can grow by many orders of magnitude, so the sum is dominated
/// by the last of them, whose rounded running product would carry about
/// `2n` ulps (34 ulps measured at `n = 25`). The product and the sum are
/// double words instead. The sum is kept as a mantissa and a power of two,
/// and the prefactor is scaled by the inverse power, so a prefactor that
/// alone would underflow (a large `b` far below its mean) still yields the
/// representable product.
fn bup(a: f64, b: f64, arg: Arg, n: u32) -> f64 {
    let s = Dw::sum(a, b);
    // For a subnormal `y`, `x` is 1 to a relative `y`, which the at most 40
    // factors of `x` in the terms cannot raise above `2^-1000`; its low word
    // would be a subnormal operand of every product in the loop (a
    // microcode assist each on x86).
    let x = if arg.y < f64::MIN_POSITIVE {
        Dw::exact(1.0)
    } else {
        arg.x_dw()
    };
    let mut d = Dw::exact(1.0);
    let mut sum = Dw::exact(1.0);
    let mut exponent = 0_i32;
    for i in 0..n.saturating_sub(1) {
        let i = f64::from(i);
        let numerator = s.plus(Dw::exact(i)).times(x);
        let mut ratio = numerator.over(Dw::sum(a, 1.0 + i));
        // Powers of two move between the running values and `exponent`
        // exactly, so a ratio near the top of the range cannot overflow.
        let k = libm::ilogb(ratio.hi);
        if k > 500 {
            ratio = scale_dw(ratio, -k);
            sum = scale_dw(sum, -k);
            exponent += k;
        }
        d = d.times(ratio);
        sum = sum.plus(d);
        if sum.hi > 1e150 {
            sum = scale_dw(sum, -600);
            d = scale_dw(d, -600);
            exponent += 600;
        }
    }
    // The prefactor takes the sum's binary exponent: with terms growing to
    // 2^143 (measured at b = 51849 in bup's region) a prefactor of 2^-1100
    // underflows alone but not as 2^-957.
    // A further 2^128, taken off last, keeps the scaled prefactor out of the
    // subnormal range when the result is just above it: it was 2^-1027 at
    // `I_0.613(0.0077, 786)` - `I_0.613(9.0077, 786)`, a result of
    // `4.2e-308` then 32.8 ulps off.
    let total = sum.hi + sum.lo;
    let e = libm::ilogb(total);
    let scaled = brcomp_scaled(a, b, arg, exponent + e + 128) * libm::scalbn(total, -e) / a;
    libm::scalbn(scaled, -128)
}

/// `2^k (hi + lo)`, exact unless it underflows.
fn scale_dw(value: Dw, k: i32) -> Dw {
    if k == 0 {
        return value;
    }
    Dw {
        hi: libm::scalbn(value.hi, k),
        lo: libm::scalbn(value.lo, k),
    }
}

/// `I_x(a, b)` by the continued fraction of `BRATIO` (`bfrac`), for
/// `a, b > 1` and `lambda = a - (a + b) x >= 0`:
/// `I_x = x^a y^b / B(a, b) / (c/c1 + alpha_1/(beta_1 + alpha_2/(beta_2 + ...)))`
/// with `c = 1 + lambda`, `c1 = 1 + 1/a` and `alpha_n`, `beta_n` closed-form
/// in `n` ([`bfrac_terms`]).
///
/// `BRATIO` takes the value from the rescaled forward convergents, which
/// accumulate up to 9 ulps here (measured at `a = 4406`, `b = 8.6e5`); the
/// forward pass now only finds the depth, and the value comes from a
/// backward evaluation to that depth plus four terms.
fn bfrac(a: f64, b: f64, arg: Arg, lambda: f64) -> (f64, u32) {
    let brc = brcomp(a, b, arg);
    if brc == 0.0 {
        return (0.0, 0);
    }
    let c = lambda + 1.0;
    let c1 = 1.0 / a + 1.0;
    let mut an = 0.0;
    let mut bn = 1.0;
    let mut anp1 = 1.0;
    let mut bnp1 = c / c1;
    let mut r = c1 / c;
    let mut depth = 0;
    while depth < FRACTION_CAP {
        depth += 1;
        let (alpha, beta) = bfrac_terms(a, b, arg, lambda, depth);
        let t = alpha * an + beta * anp1;
        an = anp1;
        anp1 = t;
        let t = alpha * bn + beta * bnp1;
        bn = bnp1;
        bnp1 = t;
        let r0 = r;
        r = anp1 / bnp1;
        if (r - r0).abs() <= TOLERANCE * r {
            break;
        }
        an /= bnp1;
        bn /= bnp1;
        anp1 = r;
        bnp1 = 1.0;
    }
    let mut tail = 0.0;
    for n in (1..=depth + 4).rev() {
        let (alpha, beta) = bfrac_terms(a, b, arg, lambda, n);
        tail = alpha / (beta + tail);
    }
    (brc / (c / c1 + tail), depth)
}

/// `(alpha_n, beta_n)` of [`bfrac`]'s fraction, `n >= 1`.
#[inline]
fn bfrac_terms(a: f64, b: f64, arg: Arg, lambda: f64, n: u32) -> (f64, f64) {
    let n = f64::from(n);
    let x = arg.x;
    let c = lambda + 1.0;
    let c1 = 1.0 / a + 1.0;
    let p = 1.0 + (n - 1.0) / a;
    let s = a + 2.0 * n - 1.0;
    let t = n / a;
    // Grouped so that no intermediate overflows for parameters near the top
    // of the range: `b x` and `e^2 w x` are small wherever this is selected.
    let w = n * ((b - n) * x);
    let e = a / s;
    let alpha = p * ((p + b / a) * (e * e * (w * x)));
    let e = (t + 1.0) / (c1 + t + t);
    let beta = n + w / s + e * (c + n * (arg.y + 1.0));
    (alpha, beta)
}

/// `1 - I_x(a, b)` for a vanishing `a` and `b x <= 1` (`apser`), to second
/// order in `a`.
///
/// With `L = ln x`, `T_j = (1 - b)_j x^j / j!`, `J = sum_{j >= 1} T_j / j`
/// and `K = sum_{j >= 1} T_j / j^2`, expanding `x^a`, `1/B(a, b)` and
/// `int_0^x t^(a-1) ((1 - t)^(b-1) - 1) dt` in `a` gives
/// `1 - I_x(a, b) = w - w^2/2 + a^2 (J^2/2 + K - (psi'(b) - zeta(2))/2) + O(a^3 c^3)`,
/// `w = -a c`, `c = L + psi(b) + gamma + J` (`c < 0` on `0 < x < 1`). `BRATIO`
/// returns `w` alone, whose dropped `a c^2/2` is a relative error of up to
/// 460 ulps at `a = 2.2e-16`, `x = 1e-300`; the third-order terms are below
/// `(a c)^2 < 3e-26` here.
///
/// `c` is a double word: for `b x` near 1, `L` and `psi(b)` cancel to
/// `|c| >= 0.19`, and the first terms of `J` are of order 1, so `c` is formed
/// from [`digamma_shifted`], one double-word logarithm and the first four
/// terms of
/// `J` as double words; `J`'s remaining terms and the second-order terms are
/// rounded.
fn apser(a: f64, b: f64, arg: Arg) -> (f64, u32) {
    const DW_TERMS: u32 = 4;
    let x = arg.x_dw();
    // `b x` exactly (as a double word) without overflowing the split for a
    // `b` near the top of the range.
    let bx = Dw::exact(libm::scalbn(b, -64)).times(Dw::exact(libm::scalbn(x.hi, 64)));
    // `L + psi(b) + gamma = ln(x z) + (psi(b) - ln z) + gamma` with one
    // logarithm (`x z = b x` from 10 on).
    let (z, excess) = digamma_shifted(b);
    let mut base = if x.hi < f64::MIN_POSITIVE {
        // A subnormal `x`: `x z` (or `b x`) would be rounded on the
        // subnormal grid (`1 - I_4.4e-322(1e-20, 0.7)` was 2.0e9 ulps off),
        // so it is formed from `2^SUBNORMAL_SHIFT x` and the shift is taken
        // off the logarithm.
        let shifted = libm::scalbn(x.hi, SUBNORMAL_SHIFT);
        let xz = if b >= 10.0 {
            Dw::exact(libm::scalbn(b, -64)).times(Dw::exact(libm::scalbn(shifted, 64)))
        } else {
            Dw::exact(shifted).times(z)
        };
        dw::ln(xz).minus(ln2_times(SUBNORMAL_SHIFT))
    } else {
        dw::ln(if b >= 10.0 { bx } else { x.times(z) })
    };
    base = base.plus(excess).plus(Dw::sum(dw::EULER_HI, dw::EULER_LO));
    let mut coefficient = Dw::exact(1.0);
    let mut j = Dw::exact(0.0);
    let mut k_sum = 0.0;
    let mut n = 0;
    while n < DW_TERMS {
        n += 1;
        let nf = f64::from(n);
        coefficient = coefficient
            .times(Dw::exact(x.hi).scaled(nf).minus(bx))
            .divided(nf);
        let term = coefficient.divided(nf);
        j = j.plus(term);
        k_sum += term.hi / nf;
        if term.hi.abs() <= TOLERANCE * (base.hi + j.hi).abs() {
            break;
        }
    }
    // The remaining terms are below a hundredth of `|c|` (`|T_5|/5 < 0.002`
    // for `b x <= 1`, `0.5^5/5` for `b < 1`), so they are rounded.
    let mut rest = 0.0;
    if n == DW_TERMS {
        let mut t = coefficient.hi;
        while n < SERIES_CAP {
            n += 1;
            let nf = f64::from(n);
            t *= (nf * x.hi - bx.hi) / nf;
            let term = t / nf;
            rest += term;
            k_sum += term / nf;
            if term.abs() <= TOLERANCE * (base.hi + j.hi).abs() {
                break;
            }
        }
    }
    let j = j.plus(Dw::exact(rest));
    let c = base.plus(j);
    let w = -(a * c.hi + a * c.lo);
    let second = a * (a * (0.5 * j.hi * j.hi + k_sum + 0.5 * ZETA_2)) - 0.5 * scaled_trigamma(a, b);
    (mul_add(-0.5 * w, w, w) + second, n)
}

/// `zeta(2) = pi^2 / 6`.
const ZETA_2: f64 = 1.644_934_066_848_226_4;

/// `I_x(a, b)` for a vanishing `b` and `x <= 1/2` (`fpser`):
/// `x^a b / a (1 + a sum_{n >= 1} x^n / (a + n))`.
fn fpser(a: f64, b: f64, arg: Arg) -> (f64, u32) {
    let mut ans = 1.0;
    if a > 1e-3 * EPS {
        ans = arg.pow_x(a);
        if ans == 0.0 {
            return (0.0, 0);
        }
    }
    ans *= b / a;
    let tolerance = TOLERANCE / a;
    let mut an = a + 1.0;
    let mut t = arg.x;
    let mut s = t / an;
    let mut n = 0;
    while n < SERIES_CAP {
        n += 1;
        an += 1.0;
        t *= arg.x;
        let c = t / an;
        s += c;
        if c.abs() <= tolerance {
            break;
        }
    }
    (ans * mul_add(a, s, 1.0), n)
}

/// Adds `I_x(a, b)` to `w` for a large `a` and `b <= 1` (`bgrat`,
/// `DiDonato` and Morris's expansion in incomplete gamma functions).
///
/// `u = x^nu (-ln x)^b / B(a, b)`, `nu = a + (b - 1)/2`, is formed from the
/// accurate prefactor as `x^a y^b / B * x^((b-1)/2) (-ln x / y)^b`, and the
/// incomplete gamma term as the scaled `Gamma(b, z) e^z z^-b / Gamma(b)`, so
/// the rounding of `z = -nu ln x` does not reach the result through `e^-z`.
///
/// For a subnormal `y` the scaled gamma term is not formed at all
/// ([`bgrat_subnormal`]).
fn bgrat(a: f64, b: f64, arg: Arg, w: f64) -> f64 {
    if arg.y < f64::MIN_POSITIVE {
        return bgrat_subnormal(a, b, arg, w);
    }
    let bm1 = b - 0.5 - 0.5;
    let nu = a + 0.5 * bm1;
    let lnx = arg.ln_x();
    // `z >= 15 y` is normal here, but `b z` can underflow with both
    // parameters tiny (`b` near `1e-24`, `z` near `1e-305`), where the exit
    // this code had for `b z == 0` returned `w` alone (5e9 ulps measured at
    // `1 - I_1.47e-305(7.0e-25, 1.04e-9)`): `z` enters the terms only as a
    // summand and through the scaled gamma term, so nothing is skipped.
    let z = -nu * lnx;
    let u = brcomp(a, b, arg) * arg.pow_x(0.5 * bm1) * libm::pow(-lnx / arg.y, b);
    if u == 0.0 {
        return w;
    }
    let q_r = incgamma::upper_scaled(b, z);
    let l = w / u;
    w + u * bgrat_sum(a, b, nu, z, lnx, q_r, 1.0, l)
}

/// [`bgrat`] for a subnormal `y`, where `x` is 1 and `-ln x` is `y` (to
/// within a relative `y/2`).
///
/// `z = nu y` would be rounded to a multiple of the least subnormal (a
/// relative error up to `1/(2 nu)`), and its power `z^-b` in the scaled
/// gamma term cancels against `y^b` in `u`, which overflows or underflows
/// on its own once `b ln y` is large. So `u` is folded into the sum: the
/// first term, `u Gamma(b, z) e^z z^-b`, is `x^a y^b z^-b / B` (from the
/// prefactor's exponent with `b ln z` added, `ln z = ln(nu y)` from the
/// exact `y`, where the two powers cancel in double words) times
/// `Gamma(b, z) e^z`, and the recurrence's `t` starts at `u` rather than 1.
/// Below `z = 2^-64`, `e^z` is 1 and `Q(b, z) = 1 - z^b / Gamma(1 + b)` to
/// far below an ulp (the next term is about `z` times smaller), as
/// `-(expm1(b ln z) + h e^(b ln z))`, `h = 1/Gamma(1 + b) - 1`, which
/// cancels by at most a factor 1.014 there (the ratio of the two terms is
/// largest for a vanishing `b`, where it is `gamma/|ln z|`); above it
/// (`nu > 2.4e288`), `Gamma(b, z) e^z` is the scaled gamma term of the
/// rounded `z` times `z^b`, whose relative error `b 2^-53` is below an ulp.
fn bgrat_subnormal(a: f64, b: f64, arg: Arg, w: f64) -> f64 {
    let bm1 = b - 0.5 - 0.5;
    let nu = a + 0.5 * bm1;
    let y = arg.y;
    let z = nu * y;
    let ln_z =
        dw::ln(product(nu, libm::scalbn(y, SUBNORMAL_SHIFT))).minus(ln2_times(SUBNORMAL_SHIFT));
    // `Gamma(b, z) e^z`: from the closed form of `Q(b, z)` with `Gamma(b) =
    // 1/(b (1 + h))`, or from the scaled gamma term of the rounded `z`.
    let gamma_term = if z < SMALL_Z {
        let h = rgamma1pm1(b);
        let e = ln_z.scaled(b);
        let power = libm::exp(e.hi);
        let power_m1 = mul_add(power, e.lo, libm::expm1(e.hi));
        -mul_add(h, power * (1.0 + e.lo), power_m1) / (b * (1.0 + h))
    } else {
        incgamma::upper_scaled(b, z) * libm::pow(z, b)
    };
    // One exponent serves `u` and the first term (`a >= 15`, so it is the
    // prefactor of `brcomp` for `max(a, b) >= 10`).
    let (multiplier, shift) = central_factor(a, b);
    let e = beta_exponent(a, b, arg).plus(shift);
    let first = times_exp_neg(multiplier, e.plus(ln_z.scaled(b))) * gamma_term;
    if first == 0.0 {
        // The terms in `u` are corrections of order `1/a` to the first.
        return w;
    }
    let u = times_exp_neg(multiplier, e);
    // Below `2^-64`, `z` is lost beside `b + 2n + 1 >= 1`, and `ln x = -y`
    // squares to 0: both are passed as 0, which gives the same terms
    // without subnormal operands (a microcode assist each on x86, in every
    // step of the recurrence).
    let z_term = if z < SMALL_Z { 0.0 } else { z };
    w + bgrat_sum(a, b, nu, z_term, 0.0, first, u, w)
}

/// `z` below which `Q(b, z)` is `1 - z^b / Gamma(1 + b)` to far below an
/// ulp in [`bgrat_subnormal`].
const SMALL_Z: f64 = 5.421_010_862_427_522e-20; // 2^-64

/// `bgrat`'s sum `j_0 + sum_n d_n j_n`, given `j_0`, the start of the
/// recurrence's `t` (1, or `u` where `u` is folded into the terms) and
/// `l = w/u` (or `w`) for the stopping test.
#[allow(clippy::too_many_arguments)]
fn bgrat_sum(a: f64, b: f64, nu: f64, z: f64, lnx: f64, j0: f64, t0: f64, l: f64) -> f64 {
    let bm1 = b - 0.5 - 0.5;
    let v = 0.25 / (nu * nu);
    let t2 = 0.25 * lnx * lnx;
    let mut j = j0;
    let mut sum = j;
    let mut t = t0;
    let mut cn = 1.0;
    let mut n2 = 0.0;
    let mut c = [0.0; 30];
    let mut d = [0.0; 30];
    for n in 1..=30_usize {
        let bp2n = b + n2;
        j = (bp2n * (bp2n + 1.0) * j + (z + bp2n + 1.0) * t) * v;
        n2 += 2.0;
        t *= t2;
        cn /= n2 * (n2 + 1.0);
        c[n - 1] = cn;
        let mut s = 0.0;
        if n > 1 {
            let mut coef = b - n as f64;
            for i in 1..n {
                s += coef * c[i - 1] * d[n - 1 - i];
                coef += b;
            }
        }
        d[n - 1] = bm1 * cn + s / n as f64;
        let dj = d[n - 1] * j;
        sum += dj;
        // `BRATIO`'s error 3: the expansion has failed. Every term after the
        // first is a correction of order `1/a` to a positive leading term,
        // and `bgrat` is selected only for `a > 15`, so this is unreachable;
        // the work-bound tests sweep its region in debug builds to check.
        debug_assert!(sum > 0.0, "bgrat: non-positive sum at a = {a}, b = {b}");
        if sum <= 0.0 {
            break;
        }
        if dj.abs() <= TOLERANCE * (sum + l) {
            break;
        }
    }
    sum
}

/// `I_x(a, b)` for `a, b >= 100` near the mean (`basym`, Temme's uniform
/// expansion), `lambda = a - (a + b) x >= 0`.
fn basym(a: f64, b: f64, arg: Arg) -> f64 {
    const NUM: usize = 20;
    const E0: f64 = core::f64::consts::FRAC_2_SQRT_PI;
    const E1: f64 = 0.353_553_390_593_273_8; // 2^(-3/2)
    let f = beta_exponent(a, b, arg);
    if f.hi.is_nan() || f.hi >= 1500.0 {
        return 0.0;
    }
    let z0 = sqrt(f.hi);
    let z = z0 / E1 * 0.5;
    let z2 = f.hi + f.hi;
    let (h, r0, r1, w0) = if a < b {
        let h = a / b;
        (h, 1.0 / (h + 1.0), (b - a) / b, 1.0 / sqrt(a * (h + 1.0)))
    } else {
        let h = b / a;
        (h, 1.0 / (h + 1.0), (b - a) / a, 1.0 / sqrt(b * (h + 1.0)))
    };
    let mut a0 = [0.0; NUM + 1];
    let mut b0 = [0.0; NUM + 1];
    let mut c = [0.0; NUM + 1];
    let mut d = [0.0; NUM + 1];
    a0[0] = r1 * (2.0 / 3.0);
    c[0] = a0[0] * -0.5;
    d[0] = -c[0];
    let mut j0 = 0.5 / E0 * erfcx_positive(z0);
    let mut j1 = E1;
    let mut sum = j0 + d[0] * w0 * j1;
    let mut s = 1.0;
    let h2 = h * h;
    let mut hn = 1.0;
    let mut w = w0;
    let mut znm1 = z;
    let mut zn = z2;
    let mut n = 2;
    while n <= NUM {
        hn *= h2;
        a0[n - 1] = r0 * 2.0 * (h * hn + 1.0) / (n as f64 + 2.0);
        let np1 = n + 1;
        s += hn;
        a0[np1 - 1] = r1 * 2.0 * s / (n as f64 + 3.0);
        for i in n..=np1 {
            let r = (i as f64 + 1.0) * -0.5;
            b0[0] = r * a0[0];
            for m in 2..=i {
                let mut bsum = 0.0;
                for jj in 1..m {
                    let mmj = m - jj;
                    bsum += (jj as f64 * r - mmj as f64) * a0[jj - 1] * b0[mmj - 1];
                }
                b0[m - 1] = r * a0[m - 1] + bsum / m as f64;
            }
            c[i - 1] = b0[i - 1] / (i as f64 + 1.0);
            let mut dsum = 0.0;
            for jj in 1..i {
                dsum += d[i - jj - 1] * c[jj - 1];
            }
            d[i - 1] = -(dsum + c[i - 1]);
        }
        j0 = E1 * znm1 + (n as f64 - 1.0) * j0;
        j1 = E1 * zn + n as f64 * j1;
        znm1 *= z2;
        zn *= z2;
        w *= w0;
        let t0 = d[n - 1] * w * j0;
        w *= w0;
        let t1 = d[np1 - 1] * w * j1;
        sum += t0 + t1;
        if t0.abs() + t1.abs() <= TOLERANCE * sum {
            break;
        }
        n += 2;
    }
    let bcorr = stirling_remainder(a) + stirling_remainder(b) - stirling_remainder(a + b);
    dw::exp_neg_scaled(f.plus(Dw::exact(bcorr)), E0 * sum)
}

/// `I_x0(a0, b0)` computed directly for `min(a0, b0) <= 1`, `x0 <= 1/2`
/// (outside the `fpser` and `apser` regions): `bpser` while its terms do
/// not cancel (`b0 <= 2` or `b0 x0 <= 0.7`), else `bpser` for the
/// fractional part of `b0` plus the finite sum `bup` up to `b0` (`b0 < 40`).
/// `None` for `b0 >= 40` and `b0 x0 > 0.7`, where neither applies; there
/// `I_x0` is at least about 0.45 (it is close to `P(a0, b0 x0)`, at least
/// `P(1, 0.7)`), so `1 -` the complement that `bgrat` computes costs little.
fn lower_small(
    a0: f64,
    b0: f64,
    arg0: Arg,
    count: &mut dyn FnMut((f64, u32)) -> f64,
) -> Option<(f64, Method)> {
    if b0 <= 2.0 || b0 * arg0.x <= 0.7 {
        return Some((count(bpser(a0, b0, arg0)), Method::Bpser));
    }
    if b0 >= 40.0 {
        return None;
    }
    let mut n = libm::floor(b0);
    let mut b_frac = b0 - n;
    if b_frac == 0.0 {
        n -= 1.0;
        b_frac = 1.0;
    }
    let w = bup(b_frac, a0, arg0.swapped(), n as u32);
    Some((w + count(bpser(a0, b_frac, arg0)), Method::BupBpser))
}

/// `1 - I_x0(a0, b0)` computed directly for `min(a0, b0) <= 1`,
/// `x0 <= 1/2`: `bpser` on the complement from `x0 = 0.3` on (from 0.29
/// for `b0 > 1`, as in `BRATIO`), `bgrat` for `b0 > 15`, else `bup` up to
/// `b0 + 20` and `bgrat` from there.
fn upper_small(
    a0: f64,
    b0: f64,
    arg0: Arg,
    count: &mut dyn FnMut((f64, u32)) -> f64,
) -> (f64, Method) {
    let x0 = arg0.x;
    let threshold = if b0 > 1.0 { 0.29 } else { 0.3 };
    if x0 >= threshold {
        (
            count(bpser(b0, a0, arg0.swapped())),
            Method::BpserComplement,
        )
    } else if b0 > 15.0 {
        (bgrat(b0, a0, arg0.swapped(), 0.0), Method::Bgrat)
    } else {
        let w1 = bup(b0, a0, arg0.swapped(), 20);
        (bgrat(b0 + 20.0, a0, arg0.swapped(), w1), Method::BupBgrat)
    }
}

/// The expansion [`evaluate`] used, for the tests and the design note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Method {
    Tiny,
    Fpser,
    Apser,
    Bpser,
    BpserComplement,
    Bgrat,
    BupBgrat,
    BupBpser,
    Bfrac,
    Basym,
}

/// One evaluation's result: `I_x`, its complement, the expansion and the
/// largest number of terms a data-dependent loop took (the last two are read
/// by the work-bound tests only).
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct Evaluation {
    pub(super) lower: f64,
    pub(super) upper: f64,
    pub(super) method: Method,
    pub(super) terms: u32,
}

/// `I_x(a, b)` and its complement for finite `a, b > 0` and `0 < x < 1`
/// (`BRATIO`'s selection).
#[allow(clippy::too_many_lines)]
pub(super) fn evaluate(a: f64, b: f64, x: f64) -> Evaluation {
    if !(a + b).is_finite() {
        // Every expansion forms `a + b`. Both parameters are then above
        // `2^970`, so the distribution's width `sqrt(a b / (a + b)^3)` is
        // below `2^-480`, far inside the spacing of `x` near the mean
        // `a/(a + b)`, which no representable `x` approaches closer than
        // about `2^-110` unless it equals it. A quarter of each parameter
        // keeps the mean exactly and the width negligible, so it gives the
        // same rounded values.
        return evaluate(0.25 * a, 0.25 * b, x);
    }
    let arg = Arg::new(x);
    let mut terms = 0_u32;
    let mut count = |(value, n): (f64, u32)| {
        terms = terms.max(n);
        value
    };
    if a.max(b) < EPS * 0.001 {
        return Evaluation {
            lower: b / (a + b),
            upper: a / (a + b),
            method: Method::Tiny,
            terms: 0,
        };
    }
    if a.min(b) <= 1.0 {
        let swap = x > 0.5;
        let (a0, b0, arg0) = if swap {
            (b, a, arg.swapped())
        } else {
            (a, b, arg)
        };
        let x0 = arg0.x;
        let lower = |w: f64, m| (w, 0.5 + (0.5 - w), m);
        let upper = |w1: f64, m| (0.5 + (0.5 - w1), w1, m);
        let (w, w1, method) = if b0 < EPS.min(EPS * a0) {
            lower(count(fpser(a0, b0, arg0)), Method::Fpser)
        } else if a0 < EPS.min(EPS * b0) && b0 * x0 <= 1.0 {
            upper(count(apser(a0, b0, arg0)), Method::Apser)
        } else {
            // `BRATIO`'s choice of the tail to compute, then the other one
            // directly if that tail came out above 1/2, so that neither is
            // ever `1 -` a value above 1/2 (which costs up to
            // `w/(1 - w)` times its relative error: `BRATIO`'s `x0^a0 <=
            // 0.9` left a complement down to 0.1, 26 ulps measured at
            // a = 0.004, b = 0.74, and its `a0 >= min(0.2, b0)` one of
            // 0.15, 17 ulps at a = 0.87, b = 0.23, x = 0.54).
            let direct_lower =
                |count: &mut dyn FnMut((f64, u32)) -> f64| lower_small(a0, b0, arg0, count);
            let direct_upper =
                |count: &mut dyn FnMut((f64, u32)) -> f64| upper_small(a0, b0, arg0, count);
            let first_lower = if a0.max(b0) > 1.0 {
                // `I_x <= x^a0 <= 1/2` for `b0 <= 1`.
                b0 <= 1.0 || (x0 < 0.1 && libm::pow(x0 * b0, a0) <= 0.7)
            } else {
                // `I_x <= x^a0` for `b0 <= 1`.
                libm::pow(x0, a0) <= 0.5
            };
            if a0.max(b0) <= 1.0 && !first_lower {
                small_pair(a0, b0, arg0, &mut count)
            } else if first_lower {
                // `bpser` applies wherever `first_lower` holds: either
                // `b0 <= 1`, or `b0 > 1` (so `a0 <= 1`) with
                // `(x0 b0)^a0 <= 0.7`, which takes `x0 b0 <= 0.7^(1/a0) <= 0.7`.
                // The lower tail can still come out above 1/2 there (up to
                // about 0.7: `I_0.098(0.5, 5)`), so it is checked.
                debug_assert!(b0 <= 2.0 || b0 * x0 <= 0.7, "bpser outside its region");
                let (w, m) = (count(bpser(a0, b0, arg0)), Method::Bpser);
                if w <= 0.5 {
                    lower(w, m)
                } else {
                    let (w1, m) = direct_upper(&mut count);
                    upper(w1, m)
                }
            } else {
                let (w1, m) = direct_upper(&mut count);
                if w1 <= 0.5 {
                    upper(w1, m)
                } else if let Some((w, m)) = direct_lower(&mut count) {
                    lower(w, m)
                } else {
                    upper(w1, m)
                }
            }
        };
        let (lower, upper) = if swap { (w1, w) } else { (w, w1) };
        return Evaluation {
            lower,
            upper,
            method,
            terms,
        };
    }
    let l = lambda(a, b, arg);
    let swap = l.hi < 0.0;
    let (a0, b0, arg0, l) = if swap {
        (b, a, arg.swapped(), -l.hi)
    } else {
        (a, b, arg, l.hi)
    };
    let x0 = arg0.x;
    let (w, method) = if b0 < 40.0 {
        if b0 * x0 <= 0.7 {
            (count(bpser(a0, b0, arg0)), Method::Bpser)
        } else {
            let mut n = libm::floor(b0);
            let mut b_frac = b0 - n;
            if b_frac == 0.0 {
                n -= 1.0;
                b_frac = 1.0;
            }
            let w = bup(b_frac, a0, arg0.swapped(), n as u32);
            if x0 <= 0.7 {
                (w + count(bpser(a0, b_frac, arg0)), Method::BupBpser)
            } else {
                let mut w = w;
                let mut a1 = a0;
                if a0 <= 15.0 {
                    w += bup(a0, b_frac, arg0, 20);
                    a1 += 20.0;
                }
                (bgrat(a1, b_frac, arg0, w), Method::BupBgrat)
            }
        }
    } else if (a0 > b0 && (b0 <= 100.0 || l > 0.03 * b0))
        || (a0 <= b0 && (a0 <= 100.0 || l > 0.03 * a0))
    {
        (count(bfrac(a0, b0, arg0, l)), Method::Bfrac)
    } else {
        (basym(a0, b0, arg0), Method::Basym)
    };
    let w1 = 0.5 + (0.5 - w);
    let (lower, upper) = if swap { (w1, w) } else { (w, w1) };
    Evaluation {
        lower,
        upper,
        method,
        terms,
    }
}

/// `(I_x(a, b), 1 - I_x(a, b))` with the domain edges of the public contract.
pub(super) fn ibeta_pair(a: f64, b: f64, x: f64) -> (f64, f64) {
    if a.is_nan() || b.is_nan() || x.is_nan() || a <= 0.0 || b <= 0.0 || !(0.0..=1.0).contains(&x) {
        return (f64::NAN, f64::NAN);
    }
    if x == 0.0 {
        return (0.0, 1.0);
    }
    if x == 1.0 {
        return (1.0, 0.0);
    }
    match (a == f64::INFINITY, b == f64::INFINITY) {
        (true, true) => (f64::NAN, f64::NAN),
        (true, false) => (0.0, 1.0),
        (false, true) => (1.0, 0.0),
        (false, false) => {
            let e = evaluate(a, b, x);
            (e.lower, e.upper)
        }
    }
}
