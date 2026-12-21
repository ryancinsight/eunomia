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

/// `abs(ln(T/t))` at or below which `T` equals the target to within the
/// tails' own rounding (a few ulps).
const NOISE: f64 = 4.0 * f64::EPSILON;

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
/// `abs(ln(T/t))` is smaller is the nearer one; `tails` gives `T` at the
/// two ends, called only then.
fn nearer<T>(lo: f64, hi: f64, deviates: (f64, f64), tails: T, target: f64, lower: bool) -> f64
where
    T: FnOnce() -> (f64, f64),
{
    let (z_lo, z_hi) = deviates;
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
    let (lo_tail, hi_tail) = tails();
    if distance(lo_tail) <= distance(hi_tail) {
        lo
    } else {
        hi
    }
}

/// The least positive (subnormal) double.
const LEAST: f64 = f64::from_bits(1);

/// `v e^delta`: through `expm1` for small steps, which keeps a step below
/// the spacing of `v` distinguishable from none, and through `exp` for
/// large downward ones, where `expm1` rounds to -1 (from about
/// `delta = -37`) and the product to 0.
#[inline]
fn shifted(v: f64, delta: f64) -> f64 {
    if delta < -0.5 {
        v * libm::exp(delta)
    } else {
        mul_add(v, libm::expm1(delta), v)
    }
}

/// The geometric middle of `(lo, hi)` for `hi > 2 lo`, with the least
/// subnormal standing in for a lower end of 0.
#[inline]
fn geometric_middle(lo: f64, hi: f64) -> f64 {
    sqrt(lo.max(LEAST)) * sqrt(hi)
}

/// The deviate's evaluations in one call of [`deviate_root`] stop here; the
/// largest count measured is in the design note.
pub(super) const DEVIATE_CAP: u32 = 64;

/// `|z - z_t|` below which [`deviate_root`] stops, relative to
/// `1 + |z_t|`: far inside the spacing of `v` wherever the deviate is used
/// to place the root (`dz/du > 1000`).
const DEVIATE_TOLERANCE: f64 = 1e-12;

/// The `v` in `(lo, hi)` at which the leading-order normal deviate `z(v)`
/// (increasing in `v`) equals `z_target`, from `v` with `z(v) = z` and
/// `dz/du = slope`; returns `(v, evaluations)`.
///
/// Only the prefactor's exponent `E = z^2/2` is evaluated, which costs a
/// fraction of a tail. Newton on `z` in `u = ln v` is exact near the mean,
/// where `z` is close to linear, but where `E` grows like `v` (above the
/// mean of a skewed pair, `z` proportional to `sqrt(v)`) it moves `u` by
/// only about 2 per step, and below the mean it overshoots. `E` is convex
/// in `v` and in `u` (for the beta function `d^2 E/dv^2 = a/v^2 + b/(1 -
/// v)^2` and `d^2 E/du^2 = b v/(1 - v)^2`, for the gamma function `a/x^2`
/// and `x`), so from a point beyond the root on its side of the mean,
/// Newton on `E` toward `z_target^2/2` in either variable does not cross
/// the root: the farther of those two steps is the fallback. Newton on
/// `ln E` (exact where `E` is a power of `v`) and on `z` are tried first and
/// kept where they go farther without crossing, or cross but at least
/// halve the distance to the root. On the other side of the mean the same
/// steps aim at the root's mirror image `-z_target` (Newton on `z` alone
/// moved `u` by 2 per step from far above the mean of a skewed pair toward
/// a root below it), from which a step on `z` crosses the mean. A step that leaves the bracket is
/// checked against the deviate at that end: beyond it, the end's
/// neighbour is returned; short of it, `z` is interpolated linearly in `u`.
/// Two steps in a row that fail to halve `|z - z_target|` give way to
/// bisection.
#[allow(clippy::too_many_arguments)]
fn deviate_root<D>(
    v: f64,
    z: f64,
    slope: f64,
    mut lo: f64,
    mut hi: f64,
    z_target: f64,
    deviate: &D,
) -> (f64, u32)
where
    D: Fn(f64) -> (f64, f64),
{
    let (mut v, mut z, mut slope) = (v, z, slope);
    let mut gap = (z - z_target).abs();
    let mut missed = 0;
    let mut evaluations = 0;
    // The deviate at a bracket end it was evaluated at.
    let mut end_value: Option<(f64, f64)> = None;
    loop {
        if evaluations >= DEVIATE_CAP {
            // Not reached on any input measured (the tests assert it).
            debug_assert!(false, "deviate_root: no convergence for {z_target}");
            break;
        }
        if !(slope > 0.0 && z.is_finite()) || gap <= DEVIATE_TOLERANCE * (1.0 + z_target.abs()) {
            break;
        }
        if z > z_target {
            hi = v;
        } else {
            lo = v;
        }
        if lo.next_up() >= hi {
            break;
        }
        let step_z = ((z_target - z) / slope).clamp(-200.0, 200.0);
        let mut candidate = shifted(v, step_z);
        let mut known = None;
        // Beyond the root on its side of the mean, or beyond the root's
        // mirror image `-z_target` on the other side (from there a step
        // on `z` crosses the mean, near which `z` is close to linear).
        let aim = if z * z_target < 0.0 {
            -z_target
        } else {
            z_target
        };
        if z.abs() > aim.abs() {
            // A Newton step `d` in `u` and the same tangent followed in `v`,
            // `v (1 + d)`, which goes farther when moving down; on `E`
            // (`dE/du = z dz/du`) neither crosses the aim.
            let along = |d: f64| {
                if d > -1.0 && d < 0.0 {
                    v * (1.0 + d)
                } else {
                    shifted(v, d.clamp(-200.0, 200.0))
                }
            };
            let safe = along(0.5 * (aim - z) * (aim + z) / (z * slope));
            candidate = safe;
            // Steps that can go farther, tried in turn and kept if they do
            // not pass the aim: Newton on `ln E` in `u`, exact where `E` is
            // a power of `v` (above the mean of a skewed pair it grows like
            // `v`, then like `v^2`; the forms above then move `v` by only a
            // factor `1 + d` that cancels to about `2^-53` per step), and
            // on `z` in `v` and in `u`.
            let step_aim = ((aim - z) / slope).clamp(-200.0, 200.0);
            let log_step = z * libm::log(aim / z) / slope;
            let farther = |w: f64| if z > aim { w < safe } else { w > safe };
            let log_trial = if log_step.is_finite() {
                shifted(v, log_step.clamp(-200.0, 200.0))
            } else {
                safe
            };
            // A step on `z` that lands on or past the end of the bracket
            // (where `z` is close to linear the root may be within an ulp
            // of it) is tried at the double next to that end.
            let inside = |w: f64| {
                if z > aim {
                    w.max(lo.next_up())
                } else {
                    w.min(hi.next_down())
                }
            };
            // The next point is the evaluated trial nearest the aim: the
            // first that does not pass it, or one that passed it if it is
            // nearer still and at least halves the distance (the step on
            // `ln E` passes it slightly where `ln E` is concave in `u`). The
            // others narrow the bracket.
            let mut evaluated = [(f64::NAN, f64::NAN); 3];
            let mut best: Option<(f64, f64, f64)> = None;
            for (slot, trial) in [
                log_trial,
                inside(along(step_aim)),
                inside(shifted(v, step_aim)),
            ]
            .into_iter()
            .enumerate()
            {
                if !(farther(trial) && trial > lo && trial < hi) {
                    continue;
                }
                let (z_trial, slope_trial) = deviate(trial);
                evaluations += 1;
                evaluated[slot] = (trial, z_trial);
                let short = (z_trial - aim) * (z - aim) > 0.0;
                if (short || (z_trial - aim).abs() <= 0.5 * (z - aim).abs())
                    && best
                        .is_none_or(|(_, z_best, _)| (z_trial - aim).abs() < (z_best - aim).abs())
                {
                    best = Some((trial, z_trial, slope_trial));
                }
                if short {
                    break;
                }
            }
            if let Some((point, z_point, slope_point)) = best {
                candidate = point;
                known = Some((z_point, slope_point));
            }
            for (trial, z_trial) in evaluated {
                if trial == candidate || trial.is_nan() {
                    continue;
                }
                if z_trial > z_target {
                    hi = hi.min(trial);
                } else {
                    lo = lo.max(trial);
                }
            }
        }
        if candidate == v {
            // A step below the spacing of `v`: the root is next to it.
            break;
        }
        if !(candidate > lo && candidate < hi) {
            // The step leaves the bracket. If the deviate at that end is
            // still short of `z_target`, its root is outside the bracket the
            // tails keep (the normal approximation's error), and the end is
            // as near as this can get; otherwise it is between `v` and the
            // end, and interpolating `z` linearly in `u` between them (the
            // step overshot by rounding where `z` is that close to linear)
            // places it.
            let end = if z < z_target { hi } else { lo };
            if end > 0.0 && end.is_finite() {
                let z_end = match end_value {
                    Some((point, value)) if point == end => value,
                    _ => {
                        evaluations += 1;
                        let value = deviate(end).0;
                        end_value = Some((end, value));
                        value
                    }
                };
                if (z_end - z_target) * (z - z_target) > 0.0 {
                    v = if z < z_target {
                        end.next_down()
                    } else {
                        end.next_up()
                    };
                    break;
                }
                let fraction = (z_target - z) / (z_end - z);
                candidate = shifted(v, fraction * libm::log(end / v));
                if candidate == v {
                    candidate = if z < z_target {
                        v.next_up()
                    } else {
                        v.next_down()
                    };
                } else if !(candidate > lo && candidate < hi) {
                    // Rounded onto the end: the double next to it.
                    candidate = if z < z_target {
                        end.next_down()
                    } else {
                        end.next_up()
                    };
                }
            }
        }
        if missed >= 2 || !(candidate > lo && candidate < hi) {
            candidate = if lo > 0.0 && hi <= 2.0 * lo {
                lo + 0.5 * (hi - lo)
            } else if hi.is_finite() {
                geometric_middle(lo, hi)
            } else {
                lo * 16.0
            };
            known = None;
            missed = 0;
        }
        if candidate == v || !(candidate > lo && candidate < hi) {
            break;
        }
        v = candidate;
        (z, slope) = known.unwrap_or_else(|| {
            evaluations += 1;
            deviate(v)
        });
        let next_gap = (z - z_target).abs();
        missed = if next_gap > 0.5 * gap { missed + 1 } else { 0 };
        gap = next_gap;
    }
    (v, evaluations)
}

/// Of `0` and the least subnormal, the nearer to a root below the latter:
/// `s` is the sample there, on the root's far side, and the tail follows
/// the power law `T ~ v^k`, `k = d ln T/du`, across that last spacing.
fn below_least(s: &Sample, target: f64, lower: bool) -> f64 {
    let ratio = s.tail / target;
    let k = if lower { s.slope } else { -s.slope } / s.tail;
    if !(ratio > 0.0 && ratio.is_finite() && k != 0.0 && k.is_finite()) {
        return 0.0;
    }
    // The root is LEAST exp(-ln(T/t)/k).
    if -libm::log(ratio) / k >= -core::f64::consts::LN_2 {
        LEAST
    } else {
        0.0
    }
}

/// Halley's method on `G(u) = ln T(e^u) - ln t`. `sample` returns the tail
/// and the lower tail's `d/du` (positive) and `d ln(d/du)/du`; `lower` says
/// whether `T` is the lower tail (increasing in `v`); `deviate` returns the
/// signed normal deviate `z = sign(v - mean) sqrt(2 E(v))` of the
/// leading-order normal approximation (`E` the prefactor's exponent) and
/// `dz/du`. Where the distribution is narrow (`dz/du > 1000`) and the tail
/// at `v` has saturated to 0 or 1, so that Halley's step has nothing to
/// work with, the root of `z(u) = Phi^-1(t)` ([`deviate_root`]) is the next
/// point (bisecting the bracket from `[0, 1/2]` down to two adjacent
/// doubles took up to 57 steps for parameters from about `1e30`); and the
/// deviates decide between two adjacent doubles ([`nearer`]).
///
/// Two steps in a row that each fail to halve the step before them (a
/// clamped step repeated, or Newton creeping where `ln T` is far from
/// linear in `u`) give way to geometric bisection. With the bracket's lower
/// end still 0, that bisection descends `2^4`, `2^8`, `2^16`, ... below the
/// upper end, no further than halfway in exponent to the least subnormal
/// (and to the least subnormal at once where the tail did not change over
/// the last descent, which a vanishing parameter makes flat), so a root
/// anywhere in the range is bracketed in a dozen steps; a root below the
/// least subnormal returns 0 or that subnormal, the nearer. A tail within
/// `NOISE` of the target ends the iteration with that Halley step. Returns
/// `(v, steps)`,
/// the steps counting the tail's evaluations; the largest measured are in
/// the design note, and the cap is never reached on them.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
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
    let mut last_step = f64::INFINITY;
    let mut missed = 0;
    let mut descent = 0;
    let mut descent_tail = f64::NAN;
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
                nearer(
                    lo,
                    hi,
                    (deviate(lo).0, deviate(hi).0),
                    || (lo_tail, hi_tail),
                    target,
                    lower,
                ),
                steps,
            );
        }
        if hi == LEAST {
            return (below_least(&s, target, lower), steps);
        }
        let next = if s.tail > 0.0 && s.tail < 1.0 && s.slope > 0.0 {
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
            let mut candidate = shifted(v, delta);
            if g.abs() <= NOISE {
                // The tail equals the target to within its own rounding, and
                // this step is as near as the computed function can say:
                // where the root is badly conditioned (a tail nearly flat in
                // `v`, as for a vanishing parameter) the steps from here are
                // that rounding over a small slope, above `STEP_TOLERANCE`,
                // and following them bisected through noise for 48 steps at
                // `ibeta_inv(1.6e7, 0.00106, 0.326)`.
                return (candidate.clamp(lo, hi), steps);
            }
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
            } else if candidate == 0.0 && lo == 0.0 {
                // Below the subnormal range: the least subnormal decides
                // whether the root is there at all.
                candidate = LEAST;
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
            let (mut candidate, _) = deviate_root(v, z, slope, lo, hi, z_target, &deviate);
            if candidate == v {
                // The root is within the spacing of `v`, on the deviate's side.
                candidate = if z_target > z {
                    v.next_up()
                } else {
                    v.next_down()
                };
            }
            (candidate > lo && candidate < hi).then_some(candidate)
        });
        // A step that fails to halve the one before it, twice in a row, is
        // not converging: bisect instead.
        let next = next.filter(|&candidate| {
            let step = libm::fabs(libm::log(candidate / v));
            missed = if step > 0.5 * last_step {
                missed + 1
            } else {
                0
            };
            last_step = step;
            missed < 2 || !hi.is_finite()
        });
        v = if let Some(candidate) = next {
            candidate
        } else {
            missed = 0;
            last_step = f64::INFINITY;
            // Bisect: arithmetically (exactly, by Sterbenz) once the ends
            // are within a factor of two, so that the bracket closes to two
            // adjacent doubles; geometrically where it spans more; with the
            // lower end still 0, by a descent that squares its factor.
            let mid = if lo > 0.0 && hi.is_finite() && hi <= 2.0 * lo {
                lo + 0.5 * (hi - lo)
            } else if lo > 0.0 && hi.is_finite() {
                sqrt(lo) * sqrt(hi)
            } else if hi.is_finite() {
                // A tail that has not changed over a descent step is flat in
                // `v` down to 0 (a vanishing parameter): the least subnormal
                // settles it.
                let flat = descent > 0
                    && hi_tail > 0.0
                    && (hi_tail - descent_tail).abs() <= 1e-9 * hi_tail;
                descent_tail = hi_tail;
                let shift = 4_i32 << descent.min(8);
                descent += 1;
                if flat {
                    LEAST
                } else {
                    libm::scalbn(hi, -shift).max(geometric_middle(0.0, hi))
                }
            } else if lo < f64::MAX {
                (lo * 16.0).min(f64::MAX)
            } else {
                // The tail at the largest double is short of the target:
                // the root is above it, by a few standard deviations of a
                // gamma distribution with `a` near `f64::MAX` (`sqrt(a)`,
                // about `1.3e154`), far below half its spacing, so the
                // largest double is the root rounded.
                return (f64::MAX, steps);
            };
            if !(mid > lo && mid < hi) {
                break;
            }
            mid
        };
    }
    // Not reached on any input measured (the tests assert it); the bracket's
    // end nearer the target is consistent with it, which an unconverged
    // iterate need not be.
    debug_assert!(false, "inverse: no convergence at t = {target}");
    let end = if lo > 0.0 && hi.is_finite() {
        nearer(
            lo,
            hi,
            (deviate(lo).0, deviate(hi).0),
            || (lo_tail, hi_tail),
            target,
            lower,
        )
    } else if hi.is_finite() {
        hi
    } else {
        lo
    };
    (end, steps)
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
    // An estimate that underflows says only that the root is tiny (for a
    // tiny `a`, `ln Gamma(a + 1)` is the difference of two logarithms near
    // `-ln a`, and its rounding divided by `a` can be any size): the solver
    // starts from the least subnormal and returns 0 there only if the tail
    // says so.
    let start = if start == 0.0 {
        LEAST
    } else if start.is_finite() {
        start
    } else {
        a
    };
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
    // rounded to 1 along with `I_(1/2)`. Where 1/2 is so far from the mean
    // that the prefactor's exponent there exceeds 1500, the tail beyond 1/2
    // is below `e^-1500` times a prefactor of at most `sqrt(a + b)`, far
    // below the subnormal range, and the side follows from the mean
    // `a/(a + b)` alone, which saves an evaluation. That exponent is at
    // most `(a + b) ln 2` (`x0, y0 <= 1`), so smaller parameters skip it.
    let below_half =
        if a + b > 2100.0 && incbeta::beta_exponent(a, b, incbeta::Arg::new(0.5)).hi >= 1500.0 {
            a < b
        } else {
            let half = incbeta::evaluate(a, b, 0.5);
            if p <= q {
                p <= half.lower
            } else {
                q >= half.upper
            }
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
/// `1 - y` can give the second-nearest `x`. Where the tails at the two
/// doubles differ by clearly more than their own error (deviates `1e-12`
/// apart or more), [`nearer`] decides between the two from the tails or the
/// deviates.
///
/// `1 - y` is rounded once: `0.5 + (0.5 - y)`, rounded twice, gave 1 for
/// `y` just above `2^-54`, where `1 - 2^-53` is nearer, and returned it
/// unchecked. Where one of the two doubles is 1 (`y < 2^-53`), the nearer
/// is the one the single rounding gives: 1 exactly when `y <= 2^-54`.
fn complement_root(a: f64, b: f64, p: f64, q: f64, y: f64) -> f64 {
    let x = 1.0 - y;
    // Exact (Sterbenz): `x` is in [1/2, 1].
    let back = 1.0 - x;
    if back == y {
        return x;
    }
    let other = if back < y { x.next_down() } else { x.next_up() };
    if x >= 1.0 || other >= 1.0 {
        return x;
    }
    let (lo, hi) = if other < x { (other, x) } else { (x, other) };
    let (z_lo, z_hi) = (beta_deviate(a, b, lo).0, beta_deviate(a, b, hi).0);
    if z_hi - z_lo < 1e-12 {
        // Across the spacing `ln T` changes by less than about `1e-12`
        // (`d ln T/dz` is near 1 for a tail up to 1/2), too little against
        // the tails' few ulps of error to choose reliably; either double is
        // then within an ulp of the root. (With the threshold at `1e-8`,
        // roots above 1/2 for parameters up to about `1e15` were often the
        // farther double although the tails told them apart.)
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
    nearer(lo, hi, (z_lo, z_hi), || (tail(lo), tail(hi)), target, lower)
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
    // As for the gamma function, an estimate that underflows (`ln a +
    // ln B(a, b)` cancels for a tiny `a`) starts the solver at the least
    // subnormal rather than returning 0.
    let start = if start > 0.0 && start <= 0.5 {
        start
    } else if start == 0.0 {
        LEAST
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
