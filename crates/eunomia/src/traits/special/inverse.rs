//! Inverses of the incomplete gamma and beta functions in their second
//! argument.
//!
//! Each solves `T(v) = t` for the tail `T` (lower or upper) whose target `t`
//! is at most 1/2, so the target is an exact input or the exact complement
//! of one, and the tail is the function value that is computed directly.
//! The iteration is Halley's method on `ln T` against `u = ln v`, where the
//! tails are close to linear (a lower tail behaves like `v^a`, an upper
//! gamma tail like `e^-v`), so it converges from the initial estimates in a
//! few steps even for `t` near the smallest normal number. Every step is
//! kept inside a bracket that the function values maintain, and a step that
//! would leave it bisects instead, so the iteration count is bounded by
//! [`ITERATION_CAP`] on any input.
//!
//! Initial estimates: for the gamma function the power form
//! `x = (t Gamma(a + 1))^(1/a)` of the lower tail (a lower bound) and
//! Wilson-Hilferty's cube for the centre, or the fixed point of
//! `x = -ln q - ln Gamma(a) + (a - 1) ln x` deep in the upper tail; for the
//! beta function `x = (t a B(a, b))^(1/a)` and the normal approximation of
//! Cephes `incbi` when both parameters exceed 1.

use super::dw::mul_add;
use super::gamma_aux::{ln_beta, ln_gamma, sqrt};
use super::{incbeta, incgamma};

/// Hard cap on the Halley iterations; the measured maximum is in the design
/// note.
pub(super) const ITERATION_CAP: u32 = 100;

/// Stop once a step changes `ln v` by less than this while `ln(T/t)` is
/// below [`VALUE_TOLERANCE`].
const STEP_TOLERANCE: f64 = 1e-13;

/// The largest `abs(ln(T/t))` at which a step below [`STEP_TOLERANCE`]
/// counts as converged. Where the distribution is about as narrow as the
/// spacing of `v` (parameters near `1e33`), `ln T` changes by order one
/// across a few ulps and a step of `1e-13` (hundreds of ulps) was taken for
/// convergence 456 ulps from the root; such a step is not small on the
/// function's own scale.
const VALUE_TOLERANCE: f64 = 1e-6;

/// The lower-tail normal quantile, `z < 0` with `Phi(z) = p` for
/// `0 < p <= 1/2`, within `4.5e-4` (Abramowitz and Stegun 26.2.23). Only an
/// initial estimate.
fn normal_quantile_lower(p: f64) -> f64 {
    let t = sqrt(-2.0 * libm::log(p));
    let numerator = 2.515_517 + t * (0.802_853 + t * 0.010_328);
    let denominator = 1.0 + t * (1.432_788 + t * (0.189_269 + t * 0.001_308));
    -(t - numerator / denominator)
}

/// The function values Halley's method needs at `v`: the tail, and the
/// derivative of the lower tail with respect to `ln v` together with the
/// curvature coefficient `c` such that that derivative's own logarithmic
/// derivative is `c`.
struct Sample {
    tail: f64,
    slope: f64,
    curvature: f64,
}

/// The normal quantile `z` with `Phi(z) = p` for `0 < p <= 1/2`: the
/// estimate refined by Newton steps on `ln Phi(z) = ln p`, to a few ulps
/// for `p` in the normal range.
fn normal_quantile(p: f64) -> f64 {
    let mut z = normal_quantile_lower(p);
    let ln_p = libm::log(p);
    for _ in 0..3 {
        let phi = 0.5 * libm::erfc(-z * core::f64::consts::FRAC_1_SQRT_2);
        let density = libm::exp(-0.5 * z * z) * FRAC_1_SQRT_TAU;
        if !(phi > 0.0 && density > 0.0) {
            break;
        }
        z -= (libm::log(phi) - ln_p) * (phi / density);
    }
    z
}

/// `1/sqrt(2 pi)`.
const FRAC_1_SQRT_TAU: f64 = 0.398_942_280_401_432_7;

/// The normal deviate `z` of a tail target `t <= 1/2`: `Phi(z) = t` for a
/// lower tail, `1 - Phi(z) = t` for an upper one.
fn deviate_of(target: f64, lower: bool) -> f64 {
    let z = normal_quantile(target);
    if lower {
        z
    } else {
        -z
    }
}

/// Of two adjacent doubles `lo < hi` that bracket the root, the nearer one.
///
/// Where the distribution is not much wider than their spacing (the normal
/// deviates `deviate(lo)` and `deviate(hi)` differ by more than `1e-3`,
/// which takes parameters above about `1e25`; the leading-order normal
/// approximation's error, below `ln(1/t)/sqrt(min(a, b))` in the deviate,
/// is then far below that difference), the tails at both ends may have
/// saturated to 0, 1/2 or 1 and say nothing about where between them the
/// root is, so the root's deviate `Phi^-1(t)` is compared with theirs.
/// Elsewhere `ln T` is linear across one spacing, and the end at which
/// `abs(ln(T/t))` is smaller is the nearer one.
#[allow(clippy::too_many_arguments)]
fn nearer<D>(
    lo: f64,
    hi: f64,
    lo_tail: f64,
    hi_tail: f64,
    target: f64,
    lower: bool,
    deviate: D,
) -> f64
where
    D: Fn(f64) -> (f64, f64),
{
    let (z_lo, z_hi) = (deviate(lo).0, deviate(hi).0);
    if z_hi - z_lo >= 1e-3 {
        let z_target = deviate_of(target, lower);
        return if z_target - z_lo <= z_hi - z_target {
            lo
        } else {
            hi
        };
    }
    let distance = |tail: f64| {
        let ratio = tail / target;
        if ratio > 0.0 && ratio.is_finite() {
            libm::log(ratio).abs()
        } else {
            f64::INFINITY
        }
    };
    if distance(lo_tail) <= distance(hi_tail) {
        lo
    } else {
        hi
    }
}

/// Halley's method on `G(u) = ln T(e^u) - ln t`. `sample` returns the tail
/// and the lower tail's `d/du` (positive) and `d ln(d/du)/du`; `lower` says
/// whether `T` is the lower tail (increasing in `v`); `deviate` returns the
/// signed normal deviate `z = sign(v - mean) sqrt(2 E(v))` of the
/// leading-order normal approximation (`E` the prefactor's exponent) and
/// `dz/du`. Where the distribution is narrow (`dz/du > 1000`) and the tails
/// at `v` have saturated to 0 or 1, so that Halley's step has nothing to
/// work with, a Newton step on `z(u) = Phi^-1(t)` takes its place
/// (bisecting the bracket from `[0, 1/2]` down to two adjacent doubles took
/// up to 57 steps for parameters from about `1e30`); and the deviates
/// decide between two adjacent doubles ([`nearer`]). Returns `(v, steps)`.
#[allow(clippy::too_many_arguments)]
fn solve<F, D>(
    target: f64,
    lower: bool,
    start: f64,
    mut lo: f64,
    mut hi: f64,
    sample: F,
    deviate: D,
) -> (f64, u32)
where
    F: Fn(f64) -> Sample,
    D: Fn(f64) -> (f64, f64),
{
    let ln_target = libm::log(target);
    let mut target_deviate = None;
    let mut v = start.clamp(lo, hi);
    // The tails at the bracket's ends, once sampled.
    let mut lo_tail = f64::NAN;
    let mut hi_tail = f64::NAN;
    let mut steps = 0;
    while steps < ITERATION_CAP {
        steps += 1;
        if v <= 0.0 {
            return (0.0, steps);
        }
        let s = sample(v);
        if s.tail == target {
            return (v, steps);
        }
        // Keep the bracket: the lower tail increases with v, the upper decreases.
        if (s.tail > target) == lower {
            hi = v;
            hi_tail = s.tail;
        } else {
            lo = v;
            lo_tail = s.tail;
        }
        if lo > 0.0 && hi.is_finite() && lo.next_up() >= hi {
            // Two adjacent doubles bracket the root.
            return (
                nearer(lo, hi, lo_tail, hi_tail, target, lower, &deviate),
                steps,
            );
        }
        let next = if s.tail > 0.0 && s.slope > 0.0 && s.tail.is_finite() {
            // ln(T / t), not ln T - ln t: near a root of a deep tail both
            // logarithms are about -690 and their difference would carry
            // hundreds of ulps of the ratio.
            let ratio = s.tail / target;
            let g = if ratio > 0.0 && ratio.is_finite() {
                libm::log(ratio)
            } else {
                libm::log(s.tail) - ln_target
            };
            let g1 = if lower {
                s.slope / s.tail
            } else {
                -s.slope / s.tail
            };
            let g2 = g1 * (s.curvature - g1);
            let newton = -g / g1;
            let correction = 1.0 - 0.5 * newton * g2 / g1;
            let delta = if correction > 0.5 && correction < 2.0 {
                newton / correction
            } else {
                newton
            };
            // Large steps are safe in u = ln v, where the tails are nearly
            // linear; the bracket rejects any that overshoot.
            let delta = delta.clamp(-200.0, 200.0);
            let mut candidate = mul_add(v, libm::expm1(delta), v);
            if g.abs() <= VALUE_TOLERANCE && (delta.abs() <= STEP_TOLERANCE || candidate == v) {
                // Converged: the last step is below the evaluation noise and
                // may round onto the bracket's end, which is then the answer.
                return (candidate.clamp(lo, hi), steps);
            }
            if candidate == v {
                // A step below the spacing of `v` far from the target on
                // the function's scale: the root is next to `v`, on the
                // step's side.
                candidate = if delta > 0.0 {
                    v.next_up()
                } else {
                    v.next_down()
                };
            }
            if candidate > lo && candidate < hi {
                Some(candidate)
            } else {
                None
            }
        } else {
            None
        };
        let next = next.or_else(|| {
            let (z, slope) = deviate(v);
            if !(slope > 1e3 && z.is_finite()) {
                return None;
            }
            let z_target = *target_deviate.get_or_insert_with(|| deviate_of(target, lower));
            let delta = ((z_target - z) / slope).clamp(-200.0, 200.0);
            let mut candidate = mul_add(v, libm::expm1(delta), v);
            if candidate == v {
                // The root is within the spacing of `v`, on the step's side.
                candidate = if delta > 0.0 {
                    v.next_up()
                } else {
                    v.next_down()
                };
            }
            (candidate > lo && candidate < hi).then_some(candidate)
        });
        v = if let Some(candidate) = next {
            candidate
        } else {
            // Bisect: geometrically where the bracket spans orders of
            // magnitude, arithmetically (exactly, by Sterbenz) once its ends
            // are within a factor of two, so that it closes to two adjacent
            // doubles.
            let mid = if lo > 0.0 && hi <= 2.0 * lo {
                lo + 0.5 * (hi - lo)
            } else if lo > 0.0 && hi.is_finite() {
                sqrt(lo) * sqrt(hi)
            } else if hi.is_finite() {
                hi * 0.0625
            } else {
                lo * 16.0
            };
            if mid <= lo || mid >= hi {
                return (v, steps);
            }
            mid
        };
    }
    (v, steps)
}

/// `x` with `P(a, x) = p` (and so `Q(a, x) = q`), for finite `a > 0`,
/// `0 < p, q < 1`, `p + q = 1` where the smaller one is exact.
pub(super) fn gamma_inverse(a: f64, p: f64, q: f64) -> (f64, u32) {
    let lower = p <= q;
    let target = if lower { p } else { q };
    let ln_gamma_a1 = ln_gamma(a) + libm::log(a);
    // Power form of the lower tail, x^a / Gamma(a + 1) <= P: a lower bound.
    let power = |t: f64| libm::exp((libm::log(t) + ln_gamma_a1) / a);
    let wilson_hilferty = |z: f64| {
        let w = 1.0 - 1.0 / (9.0 * a) + z / (3.0 * sqrt(a));
        if w > 0.0 {
            a * w * w * w
        } else {
            0.0
        }
    };
    let start = if lower {
        let x = power(p);
        if a > 1.0 {
            x.max(wilson_hilferty(normal_quantile_lower(p)))
        } else {
            x
        }
    } else {
        // Deep upper tail: x = -ln q - ln Gamma(a) + (a - 1) ln x + ln(1 + (a - 1)/x).
        let ln_q = libm::log(q);
        let ln_gamma_a = ln_gamma(a);
        let mut x = (a + 1.0).max(-ln_q);
        for _ in 0..6 {
            let next = -ln_q - ln_gamma_a + (a - 1.0) * libm::log(x) + libm::log1p((a - 1.0) / x);
            x = next.max(0.5 * x);
        }
        if q < 0.05 && x > a + 1.0 {
            x
        } else if a > 1.0 {
            wilson_hilferty(-normal_quantile_lower(q))
        } else {
            power(p)
        }
    };
    if start == 0.0 {
        return (0.0, 0);
    }
    let start = if start.is_finite() { start } else { a };
    solve(
        target,
        lower,
        start,
        0.0,
        f64::INFINITY,
        |x| {
            let (p_x, q_x, _, pre) = incgamma::evaluate_with_prefactor(a, x);
            Sample {
                tail: if lower { p_x } else { q_x },
                // d P / d ln x = x^a e^-x / Gamma(a); its log-derivative is a - x.
                slope: pre.unwrap_or_else(|| incgamma::prefactor(a, x)),
                curvature: a - x,
            }
        },
        |x| {
            // `z^2/2 = a phi(x/a)`, so `dz/du = x dz/dx = (x - a)/z`.
            let e = incgamma::exponent(a, x).hi.max(0.0);
            let z = libm::copysign(sqrt(2.0 * e), x - a);
            (z, (x - a) / z)
        },
    )
}

/// `x` with `I_x(a, b) = p` (and `1 - I_x(a, b) = q`), for finite `a, b > 0`,
/// `0 < p, q < 1`, `p + q = 1` where the smaller one is exact.
///
/// The solution is found in `x` when it is at most 1/2 and in `y = 1 - x`
/// otherwise (with the parameters exchanged), so a solution near 0 keeps its
/// relative accuracy.
pub(super) fn beta_inverse(a: f64, b: f64, p: f64, q: f64) -> (f64, u32) {
    if !(a + b).is_finite() {
        // As in `incbeta::evaluate`: the same root to far below an ulp, and
        // the derivative's prefactor stays finite.
        return beta_inverse(0.25 * a, 0.25 * b, p, q);
    }
    // Compare the smaller tail with its value at 1/2: `1 - p` may have
    // rounded to 1 along with `I_(1/2)`.
    let half = incbeta::evaluate(a, b, 0.5);
    let below_half = if p <= q {
        p <= half.lower
    } else {
        q >= half.upper
    };
    if below_half {
        beta_inverse_half(a, b, p, q)
    } else {
        let (y, steps) = beta_inverse_half(b, a, q, p);
        (complement_root(a, b, p, q, y), steps)
    }
}

/// `x = 1 - y` for a root `y` found in `1 - x`, the nearer to the root of
/// the two doubles around `1 - y`.
///
/// `y` is on a grid twice as fine as `x`'s (`y <= 1/2 <= x`), so rounding
/// `1 - y` can give the second-nearest `x`. That is within the evaluation
/// noise unless the distribution is narrow (parameters from about `1e20`),
/// where [`nearer`] decides between the two from the tails or the deviates.
fn complement_root(a: f64, b: f64, p: f64, q: f64, y: f64) -> f64 {
    let x = 0.5 + (0.5 - y);
    // Exact (Sterbenz): `x` is in [1/2, 1].
    let back = 0.5 + (0.5 - x);
    if back == y || x >= 1.0 {
        return x;
    }
    let other = if back < y { x.next_down() } else { x.next_up() };
    let (lo, hi) = if other < x { (other, x) } else { (x, other) };
    let (z_lo, z_hi) = (beta_deviate(a, b, lo).0, beta_deviate(a, b, hi).0);
    if z_hi - z_lo < 1e-8 {
        // The tail changes by less than about `1e-8` of itself across the
        // spacing, which is not far above the evaluation noise.
        return x;
    }
    let lower = p <= q;
    let target = if lower { p } else { q };
    let tail = |v: f64| {
        let e = incbeta::evaluate(a, b, v);
        if lower {
            e.lower
        } else {
            e.upper
        }
    };
    nearer(lo, hi, tail(lo), tail(hi), target, lower, |v| {
        beta_deviate(a, b, v)
    })
}

/// The signed normal deviate `sign(v - x0) sqrt(2 E)` of `I_v(a, b)`'s
/// leading-order normal approximation, `x0 = a/(a + b)`, `E` the
/// prefactor's exponent ([`incbeta::beta_exponent`]).
///
/// Also `dz/du`, `u = ln v`: `dE/dv = -lambda/(v (1 - v))` with
/// `lambda = a - (a + b) v`, so `dz/du = -lambda / ((1 - v) z)`.
fn beta_deviate(a: f64, b: f64, v: f64) -> (f64, f64) {
    let arg = incbeta::Arg::new(v);
    let e = incbeta::beta_exponent(a, b, arg).hi.max(0.0);
    let lambda = incbeta::lambda(a, b, arg).hi;
    let z = libm::copysign(sqrt(2.0 * e), -lambda);
    (z, -lambda / (arg.y * z))
}

/// [`beta_inverse`] for a solution `v <= 1/2`.
fn beta_inverse_half(a: f64, b: f64, p: f64, q: f64) -> (f64, u32) {
    let lower = p <= q;
    let target = if lower { p } else { q };
    let ln_scale = libm::log(a) + ln_beta(a, b);
    let power = libm::exp((libm::log(p) + ln_scale) / a).min(0.5);
    let start = if a > 1.0 && b > 1.0 {
        // Cephes incbi's normal approximation.
        let yp = if lower {
            -normal_quantile_lower(p)
        } else {
            normal_quantile_lower(q)
        };
        let lgm = (yp * yp - 3.0) / 6.0;
        let h = 2.0 / (1.0 / (2.0 * a - 1.0) + 1.0 / (2.0 * b - 1.0));
        let d = yp * sqrt(h + lgm) / h
            - (1.0 / (2.0 * b - 1.0) - 1.0 / (2.0 * a - 1.0)) * (lgm + 5.0 / 6.0 - 2.0 / (3.0 * h));
        let x = a / (a + b * libm::exp(2.0 * d));
        let x = if x.is_finite() { x.min(0.5) } else { power };
        if lower && b >= 1.0 {
            x.max(power)
        } else {
            x
        }
    } else {
        power
    };
    if start == 0.0 {
        return (0.0, 0);
    }
    let start = if start > 0.0 && start <= 0.5 {
        start
    } else {
        0.25
    };
    solve(
        target,
        lower,
        start,
        0.0,
        0.5,
        |v| {
            let e = incbeta::evaluate(a, b, v);
            let arg = incbeta::Arg::new(v);
            let y = arg.y;
            Sample {
                tail: if lower { e.lower } else { e.upper },
                // d I / d ln v = v^a (1 - v)^(b - 1) / B(a, b).
                slope: incbeta::brcomp(a, b, arg) / y,
                curvature: a - (b - 1.0) * v / y,
            }
        },
        |v| beta_deviate(a, b, v),
    )
}
