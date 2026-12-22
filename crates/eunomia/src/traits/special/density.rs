//! Densities of the gamma and beta distributions, `d/dx P(a, x) =
//! x^(a-1) e^-x / Gamma(a)` and `d/dx I_x(a, b) = x^(a-1) (1-x)^(b-1) /
//! B(a, b)`, and their logarithms.
//!
//! Each density is held as `m e^l 2^k`: the value rounds once from that form
//! ([`dw::exp_scaled`]), and the logarithm is `ln m + l + k ln 2` in double
//! words, so the logarithm stays finite and accurate where the density
//! itself underflows or overflows.
//!
//! * Small parameters (`a < 10`; both beta parameters below 10): `m = 1` and
//!   `l = (a - 1) ln x - x - ln Gamma(a)` (or `(a - 1) ln x + (b - 1) ln y -
//!   ln B(a, b)`), every term a double word. `(a - 1) ln x` is formed as
//!   `a ln x - ln x` with the exact `a`: a rounded `a - 1` alone would carry
//!   `|ln x| 2^-53 a` into the exponent, thousands of ulps at `x = 1e-300`.
//! * Larger parameters: the prefactor of the incomplete function,
//!   `x^a e^-x / Gamma(a)` or `x^a y^b / B(a, b)`, from its double-word
//!   exponent (`a phi(x/a)`, or the beta exponent with the small side of
//!   `(x, y)` formed from exact products) and Stirling remainders, divided by
//!   `x` (or `x y`), the exact small side normalised first so that a
//!   subnormal argument neither overflows the quotient nor loses bits.

use super::dw::{self, Dw};
use super::gamma_aux::{ln_beta_small_dw, ln_gamma_small_dw, scaled_rgamma_parts_dw};
use super::incbeta::{beta_exponent, central_factor, Arg};
use super::incgamma;

/// A positive value `m e^l 2^k`.
struct Scaled {
    m: Dw,
    l: Dw,
    k: i32,
}

impl Scaled {
    fn exponential(l: Dw) -> Self {
        Self {
            m: Dw::exact(1.0),
            l,
            k: 0,
        }
    }

    /// The value, rounded once; zero for a NaN exponent, which only an
    /// exponent that overflowed gives.
    fn value(self) -> f64 {
        if self.l.hi.is_nan() {
            return 0.0;
        }
        dw::exp_scaled(self.l, self.m, self.k)
    }

    /// `ln m + l + k ln 2`, rounded once.
    fn ln(self) -> f64 {
        if self.l.hi.is_nan() {
            return f64::NEG_INFINITY;
        }
        let mut sum = self.l;
        if self.m.hi != 1.0 || self.m.lo != 0.0 {
            sum = sum.plus(dw::ln(self.m));
        }
        if self.k != 0 {
            let k = f64::from(self.k);
            sum = sum.plus(Dw::sum(k * dw::LN2_HI, k * dw::LN2_LO));
        }
        sum.value()
    }
}

/// `x^(a-1) e^-x / Gamma(a)` for finite `a > 0` and finite `x > 0`.
fn gamma_scaled(a: f64, x: f64) -> Scaled {
    if a < 10.0 {
        let ln_x = dw::ln(Dw::exact(x));
        let l = ln_x
            .scaled(a)
            .minus(ln_x)
            .minus(Dw::exact(x))
            .minus(ln_gamma_small_dw(a));
        return Scaled::exponential(l);
    }
    let (multiplier, shift) = scaled_rgamma_parts_dw(a);
    let e = incgamma::exponent(a, x).plus(Dw::exact(shift));
    let (_, k) = libm::frexp(x);
    let mantissa = libm::scalbn(x, -k);
    Scaled {
        m: multiplier.divided(mantissa),
        l: e.negated(),
        k: -k,
    }
}

/// `x^(a-1) y^(b-1) / B(a, b)` for finite `a, b > 0`, `0 < x < 1`.
fn beta_scaled(a: f64, b: f64, x: f64) -> Scaled {
    let arg = Arg::new(x);
    if a.max(b) < 10.0 {
        let (ln_x, ln_y) = if arg.x <= arg.y {
            (dw::ln(Dw::exact(arg.x)), ln_complement(arg.x))
        } else {
            (ln_complement(arg.y), dw::ln(Dw::exact(arg.y)))
        };
        let l = ln_x
            .scaled(a)
            .minus(ln_x)
            .plus(ln_y.scaled(b))
            .minus(ln_y)
            .minus(ln_beta_small_dw(a, b));
        return Scaled::exponential(l);
    }
    // Where `a + b` overflows, every expansion that forms it would too. The
    // exponent is proportional to the parameters at a fixed mean, and the
    // central factor `sqrt(a b / (2 pi (a + b)))` (its Stirling remainders
    // below 1e-300) to their square root, so a quarter of each gives
    // `exp(-4 E) 2 m`.
    let (a, b, factor, times) = if (a + b).is_finite() {
        (a, b, 1.0, 1.0)
    } else {
        (0.25 * a, 0.25 * b, 2.0, 4.0)
    };
    let (multiplier, shift) = central_factor(a, b);
    let e = beta_exponent(a, b, arg).scaled(times).plus(shift);
    // The exact side of `(x, y)` is normalised to `[1/2, 1)`; the other is at
    // least 1/2 and taken as the exact double word `1 -` the first.
    let (small, other) = if arg.x <= arg.y {
        (arg.x, arg.swapped().x_dw())
    } else {
        (arg.y, arg.x_dw())
    };
    let (_, k) = libm::frexp(small);
    let mantissa = libm::scalbn(small, -k);
    Scaled {
        m: multiplier.scaled(factor).divided(mantissa).over(other),
        l: e.negated(),
        k: -k,
    }
}

/// `ln(1 - s)` for the exact `0 < s <= 1/2`: below `2^-60` it is `-s` to
/// within `2^-61 s` (the double-word logarithm of `1 - s` would form
/// subnormal powers of its tiny argument, a microcode assist each on x86,
/// 0.9 us for `s = 1e-300`).
fn ln_complement(s: f64) -> Dw {
    if s < TINY_SIDE {
        Dw::exact(-s)
    } else {
        dw::ln(Dw::sum(1.0, -s))
    }
}

/// `2^-60`.
const TINY_SIDE: f64 = 8.673_617_379_884_035e-19;

/// Where a density's argument is at the end of its support: `x^(a-1)` at
/// `x = 0` is `+inf` below `a = 1`, the constant `at_one` at `a = 1` and 0
/// above.
fn at_endpoint(a: f64, at_one: f64) -> f64 {
    if a < 1.0 {
        f64::INFINITY
    } else if a == 1.0 {
        at_one
    } else {
        0.0
    }
}

fn gamma_valid(a: f64, x: f64) -> bool {
    !(a.is_nan() || x.is_nan()) && a > 0.0 && a.is_finite() && x >= 0.0
}

fn beta_valid(a: f64, b: f64, x: f64) -> bool {
    !(a.is_nan() || b.is_nan() || x.is_nan())
        && a > 0.0
        && b > 0.0
        && a.is_finite()
        && b.is_finite()
        && (0.0..=1.0).contains(&x)
}

/// `d/dx P(a, x)`.
pub(super) fn gamma_density(a: f64, x: f64) -> f64 {
    if !gamma_valid(a, x) {
        return f64::NAN;
    }
    if x == 0.0 {
        return at_endpoint(a, 1.0);
    }
    if x == f64::INFINITY {
        return 0.0;
    }
    gamma_scaled(a, x).value()
}

/// `ln d/dx P(a, x)`.
pub(super) fn ln_gamma_density(a: f64, x: f64) -> f64 {
    if !gamma_valid(a, x) {
        return f64::NAN;
    }
    if x == 0.0 {
        return libm::log(at_endpoint(a, 1.0));
    }
    if x == f64::INFINITY {
        return f64::NEG_INFINITY;
    }
    gamma_scaled(a, x).ln()
}

/// `d/dx I_x(a, b)`.
pub(super) fn beta_density(a: f64, b: f64, x: f64) -> f64 {
    if !beta_valid(a, b, x) {
        return f64::NAN;
    }
    if x == 0.0 {
        // `1/B(1, b) = b`.
        return at_endpoint(a, b);
    }
    if x == 1.0 {
        return at_endpoint(b, a);
    }
    beta_scaled(a, b, x).value()
}

/// `ln d/dx I_x(a, b)`.
pub(super) fn ln_beta_density(a: f64, b: f64, x: f64) -> f64 {
    if !beta_valid(a, b, x) {
        return f64::NAN;
    }
    if x == 0.0 {
        return libm::log(at_endpoint(a, b));
    }
    if x == 1.0 {
        return libm::log(at_endpoint(b, a));
    }
    beta_scaled(a, b, x).ln()
}
