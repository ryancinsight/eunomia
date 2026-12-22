//! The scaled complementary error function `erfcx(x) = e^(x^2) erfc(x)` and
//! the inverse error functions `erf_inv` and `erfc_inv`.
//!
//! `erfcx` comes from polynomials fitted (by `scripts/generate_distribution_kernels.py`)
//! to `erfcx` itself on six pieces of `[0, 4)`, and to `(x sqrt(pi) erfcx(x) - 1)/s`
//! in `s = 1/x^2` from 4 on (the asymptotic series, which diverges, summed as
//! a polynomial accurate to the last bit), each with its leading term
//! carried as a double word, so the value rounds about once; negative
//! arguments use `erfcx(x) = 2 e^(x^2) - erfcx(-x)`. The approach is that of
//! Johnson's Faddeeva package (piecewise polynomials, an asymptotic form for
//! large `x`), with fewer, wider pieces of higher degree.
//!
//! The inverses start from Wichura's algorithm AS 241 (`PPND16`, Applied
//! Statistics 37(3), 1988), accurate to about one part in `10^16`: its central
//! rational function directly in `p/2` (so `erf_inv` of a tiny `p` never
//! forms `(1 + p)/2`), and in the tails, from the logarithm of the exact
//! argument, one Halley step on `erfc(w) = q` written through `erfcx` and
//! `ln q + w^2` as a double word, so the step stays exact down to the least
//! subnormal `q` (where `erfc(w)` itself, and `q e^(w^2)`, are out of
//! range).

#![expect(
    clippy::excessive_precision,
    reason = "AS 241 coefficients are kept exactly as published"
)]

use core::f64::consts::FRAC_1_SQRT_2;

use super::dw::{self, Dw};
use super::erf_coefficients::{ERFCX_ASYMPTOTIC, ERFCX_PIECES, ERF_INV_PIECES, FRAC_1_SQRT_PI_LO};

/// `sqrt(pi)/2`, rounded.
const HALF_SQRT_PI: f64 = 0.886_226_925_452_758;
/// `1/sqrt(pi)`, the rounded high part (`FRAC_2_SQRT_PI / 2`, exact).
const FRAC_1_SQRT_PI: f64 = 0.5 * core::f64::consts::FRAC_2_SQRT_PI;

/// `e^(x^2) erfc(x)` for every `x`; `+inf` once `2 e^(x^2)` overflows
/// (`x < -26.64`), 0 at `+inf`, NaN for NaN.
pub(super) fn erfcx(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x < 0.0 {
        if x < -26.7 {
            return f64::INFINITY;
        }
        // `2 e^(x^2)` from the exact square, less `erfcx(-x) <= 1`: at most
        // a factor of 2 cancels (near 0).
        let (square, residual) = dw::two_prod(x, x);
        let twice = 2.0 * libm::exp(square);
        if twice == f64::INFINITY {
            return twice;
        }
        return (twice - erfcx_positive(-x)) + twice * residual;
    }
    erfcx_positive(x)
}

/// [`erfcx`] for `x >= 0`.
pub(super) fn erfcx_positive(x: f64) -> f64 {
    for piece in &ERFCX_PIECES {
        if x < piece.end {
            let u = x - piece.mid;
            let mut sum = 0.0;
            for &c in piece.tail.iter().rev() {
                sum = dw::mul_add(sum, u, c);
            }
            return piece.head[0] + dw::mul_add(sum, u, piece.head[1]);
        }
    }
    if x == f64::INFINITY {
        return 0.0;
    }
    // `(1 + s G(s)) / (x sqrt(pi))`, `s = 1/x^2` (0 once `x^2` overflows).
    let s = 1.0 / (x * x);
    let mut g = 0.0;
    for &c in ERFCX_ASYMPTOTIC.iter().rev() {
        g = dw::mul_add(g, s, c);
    }
    let lead = Dw {
        hi: FRAC_1_SQRT_PI,
        lo: FRAC_1_SQRT_PI_LO,
    }
    .divided(x);
    lead.hi + dw::mul_add(lead.hi, s * g, lead.lo)
}

/// `erf^-1(p)` for `-1 <= p <= 1`: `+-inf` at `+-1`, NaN outside or for NaN;
/// odd, with the sign of zero kept.
pub(super) fn erf_inv(p: f64) -> f64 {
    if !(-1.0..=1.0).contains(&p) {
        return f64::NAN;
    }
    let magnitude = libm::fabs(p);
    let w = if magnitude == 1.0 {
        f64::INFINITY
    } else if magnitude <= 0.85 {
        central(magnitude)
    } else {
        // `1 - |p|` is exact (Sterbenz).
        tail(1.0 - magnitude)
    };
    libm::copysign(w, p)
}

/// `erfc^-1(q)` for `0 <= q <= 2`: `+inf` at 0, `-inf` at 2, NaN outside or
/// for NaN.
pub(super) fn erfc_inv(q: f64) -> f64 {
    if !(0.0..=2.0).contains(&q) {
        return f64::NAN;
    }
    if q > 1.0 {
        // `2 - q` is exact (Sterbenz); `erfc^-1(2 - q) = -erfc^-1(q)`.
        return -erfc_inv_lower(2.0 - q);
    }
    erfc_inv_lower(q)
}

/// [`erfc_inv`] for `0 <= q <= 1`.
fn erfc_inv_lower(q: f64) -> f64 {
    if q == 0.0 {
        return f64::INFINITY;
    }
    if q < 0.15 {
        return tail(q);
    }
    // `erf^-1(p)` with `p = 1 - q` from `p` rounded and its exact residual
    // `e` (`p` is exact from `q = 1/2` on): `d/dp erf^-1(p) = (sqrt(pi)/2)
    // e^(w^2)`.
    let (p, e) = dw::two_sum(1.0, -q);
    let w = central(p);
    if e == 0.0 {
        w
    } else {
        w + e * HALF_SQRT_PI * libm::exp(w * w)
    }
}

/// `erfc^-1(q)` for `0 < q < 0.15`: AS 241's tail estimate in
/// `r = sqrt(-ln(q/2))`, then one Halley step on `erfc(w) = q`,
/// `w - t / (1 + w t)` with `t = -(sqrt(pi)/2) (erfcx(w) - e^(ln q + w^2))`.
fn tail(q: f64) -> f64 {
    let ln_q = dw::ln(Dw::exact(q));
    let r = libm::sqrt(core::f64::consts::LN_2 - ln_q.hi);
    let w = tail_magnitude(r) * FRAC_1_SQRT_2;
    let (square, residual) = dw::two_prod(w, w);
    let g = ln_q.plus(Dw {
        hi: square,
        lo: residual,
    });
    let target = libm::exp(g.hi) * (1.0 + g.lo);
    let t = -HALF_SQRT_PI * (erfcx_positive(w) - target);
    w - t / (1.0 + w * t)
}

// Coefficients of Wichura's AS 241 tails, highest degree first.
const NEAR_NUMERATOR: [f64; 8] = [
    7.745_450_142_783_414_1e-4,
    0.022_723_844_989_269_185,
    0.241_780_725_177_450_61,
    1.270_458_252_452_368_4,
    3.647_848_324_763_204_6,
    5.769_497_221_460_691_4,
    4.630_337_846_156_545_3,
    1.423_437_110_749_683_6,
];
const NEAR_DENOMINATOR: [f64; 8] = [
    1.050_750_071_644_416_8e-9,
    5.475_938_084_995_345e-4,
    0.015_198_666_563_616_457,
    0.148_103_976_427_480_07,
    0.689_767_334_985_100_0,
    1.676_384_830_183_803_8,
    2.053_191_626_637_758_8,
    1.0,
];
const FAR_NUMERATOR: [f64; 8] = [
    2.010_334_399_292_288_1e-7,
    2.711_555_568_743_487_6e-5,
    0.001_242_660_947_388_078_4,
    0.026_532_189_526_576_123,
    0.296_560_571_828_504_89,
    1.784_826_539_917_291_3,
    5.463_784_911_164_114_4,
    6.657_904_643_501_103_8,
];
const FAR_DENOMINATOR: [f64; 8] = [
    2.044_263_103_389_939_8e-15,
    1.421_511_758_316_445_9e-7,
    1.846_318_317_510_054_7e-5,
    7.868_691_311_456_132_6e-4,
    0.014_875_361_290_850_615,
    0.136_929_880_922_735_81,
    0.599_832_206_555_887_94,
    1.0,
];

#[inline]
fn horner(coefficients: &[f64; 8], r: f64) -> f64 {
    coefficients[1..]
        .iter()
        .fold(coefficients[0], |value, &coefficient| {
            dw::mul_add(value, r, coefficient)
        })
}

/// `erf^-1(p)` for `0 <= p <= 0.85`: `p R(p^2)` with `R(t) = erf^-1(sqrt t) /
/// sqrt t` from the fitted pieces, `R` a double word until the one rounding of
/// the product.
fn central(p: f64) -> f64 {
    let t = p * p;
    let last = ERF_INV_PIECES.len() - 1;
    let piece = ERF_INV_PIECES
        .iter()
        .find(|piece| t < piece.end)
        .unwrap_or(&ERF_INV_PIECES[last]);
    let u = t - piece.mid;
    let mut sum = 0.0;
    for &c in piece.tail.iter().rev() {
        sum = dw::mul_add(sum, u, c);
    }
    Dw::sum(piece.head[0], dw::mul_add(sum, u, piece.head[1]))
        .scaled(p)
        .value()
}

/// AS 241's tails: `-Phi^-1(t) > 0` for a lower tail probability `t < 0.075`
/// given `r = sqrt(-ln t)`.
fn tail_magnitude(r: f64) -> f64 {
    if r <= 5.0 {
        let r = r - 1.6;
        horner(&NEAR_NUMERATOR, r) / horner(&NEAR_DENOMINATOR, r)
    } else {
        let r = r - 5.0;
        horner(&FAR_NUMERATOR, r) / horner(&FAR_DENOMINATOR, r)
    }
}
