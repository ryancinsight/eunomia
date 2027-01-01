//! Inverses of the incomplete gamma and beta functions: against mpmath roots
//! at exact binary targets, round trips, and domain edges.
//!
//! The error of a root is measured in ulps of the root and divided by its
//! conditioning `max(1, |t / (x T'(x))|)`: a target known to a few ulps fixes
//! the root only to that many ulps times the conditioning (for small `a` the
//! lower tail is close to `x^a`, so the root is `t^(1/a)` and inherits `1/a`
//! times the target's error). The bounds are measured maxima rounded up plus
//! one, as in `incomplete.rs`.

use eunomia::FloatElement;

use super::incomplete::{ulp, Worst};
use super::incomplete_inverse_fixtures as fixtures;

/// The least positive double, the unit of a subnormal root's error.
const LEAST: f64 = 5e-324;

/// `|t / (x T'(x))|` for the gamma tail at its root, from logarithms (an
/// estimate to a few digits is all the bound needs).
fn gamma_conditioning(a: f64, t: f64, x: f64) -> f64 {
    let log_density_x = a * libm::log(x) - x - libm::lgamma(a);
    libm::exp(libm::log(t) - log_density_x)
}

fn beta_conditioning(a: f64, b: f64, t: f64, x: f64) -> f64 {
    // For the generator's narrow_beta_root cases the relative width is at
    // most 1/sqrt(min(a,b)). Score them in raw ulps: the log-density at
    // the rounded root can lose all precision through cancellation.
    if a.min(b) >= 1e24 {
        return 1.0;
    }
    let log_density_x =
        a * libm::log(x) + (b - 1.0) * libm::log1p(-x) - FloatElement::ln_beta(a, b);
    let conditioning = libm::exp(libm::log(t) - log_density_x);
    assert!(
        conditioning.is_finite(),
        "non-finite beta conditioning for a = {a:e}, b = {b:e}, t = {t:e}, x = {x:e}"
    );
    conditioning
}

#[test]
fn gamma_inverses_match_mpmath_roots() {
    // Measured: 1.26 and 1.40 conditioned ulps.
    let mut worst = Worst::new("gamma_p_inv/gamma_q_inv", &[("lower", 3.0), ("upper", 3.0)]);
    for row in &fixtures::GAMMA_INVERSE {
        let [a, t, upper, hi, lo] = *row;
        let upper = upper == 1.0;
        let x = if upper {
            FloatElement::gamma_q_inv(a, t)
        } else {
            FloatElement::gamma_p_inv(a, t)
        };
        let context = format!("a = {a:e}, t = {t:e}, upper = {upper}: x = {x:e}, root {hi:e}");
        if hi == 0.0 || hi < f64::MIN_POSITIVE {
            assert!(x < 2.0 * f64::MIN_POSITIVE, "{context}");
            continue;
        }
        let error = ((x - hi) - lo).abs() / ulp(hi);
        let conditioning = gamma_conditioning(a, t, hi).max(1.0);
        worst.record(
            if upper { "upper" } else { "lower" },
            error / conditioning,
            &context,
        );
    }
    worst.report();
}

#[test]
fn beta_inverses_match_mpmath_roots() {
    // Measured: 3.91 and 2.46 conditioned ulps; 1.50 for the 44 subnormal
    // roots, in units of the least subnormal over the conditioning.
    let mut worst = Worst::new(
        "ibeta_inv/ibetac_inv",
        &[("lower", 5.0), ("upper", 4.0), ("subnormal root", 3.0)],
    );
    for row in &fixtures::BETA_INVERSE {
        let [a, b, t, upper, hi, lo] = *row;
        let upper = upper == 1.0;
        let x = if upper {
            FloatElement::ibetac_inv(a, b, t)
        } else {
            FloatElement::ibeta_inv(a, b, t)
        };
        let context =
            format!("a = {a:e}, b = {b:e}, t = {t:e}, upper = {upper}: x = {x:e}, root {hi:e}");
        if hi == 0.0 {
            assert!(x < 2.0 * f64::MIN_POSITIVE, "{context}");
            continue;
        }
        if hi == 1.0 {
            // The reference rounds to one. Its rounded complement is zero,
            // where the log-density cannot give a finite error bound.
            assert_eq!(x, 1.0, "{context}");
            continue;
        }
        if hi < f64::MIN_POSITIVE {
            // A subnormal root, in units of the least subnormal, over the
            // conditioning scaled to that unit: a target known to a relative
            // `2^-52` fixes the root to `conditioning * hi * 2^-52`.
            let error = ((x - hi) - lo).abs() / LEAST;
            let allowed = (beta_conditioning(a, b, t, hi) * hi * f64::EPSILON / LEAST).max(1.0);
            worst.record("subnormal root", error / allowed, &context);
            continue;
        }
        let error = ((x - hi) - lo).abs() / ulp(hi);
        // Near 1 the root is a rounded 1 - y; its conditioning is in y.
        let conditioning = if hi > 0.5 {
            let y = 1.0 - hi;
            beta_conditioning(b, a, t, y).max(1.0) * (y / hi).max(f64::EPSILON)
        } else {
            beta_conditioning(a, b, t, hi)
        }
        .max(1.0);
        worst.record(
            if upper { "upper" } else { "lower" },
            error / conditioning,
            &context,
        );
    }
    worst.report();
}

/// From `a = 1e25` (and `a, b` from `1e25` for the beta function) the
/// distribution is no wider than about `1000` spacings of its root, and the
/// fixtures' roots are the normal quantile with its first Cornish-Fisher
/// term, accurate to far below an ulp: the inverses return the correctly
/// rounded root there, also where the tails at the neighbouring doubles have
/// saturated to 0 and 1.
#[test]
fn narrow_distribution_roots_are_correctly_rounded() {
    let mut checked = 0;
    for row in &fixtures::GAMMA_INVERSE {
        let [a, t, upper, hi, _] = *row;
        if a < 1e24 {
            continue;
        }
        let x = if upper == 1.0 {
            FloatElement::gamma_q_inv(a, t)
        } else {
            FloatElement::gamma_p_inv(a, t)
        };
        assert_eq!(x, hi, "a = {a:e}, t = {t:e}, upper = {upper}");
        checked += 1;
    }
    for row in &fixtures::BETA_INVERSE {
        let [a, b, t, upper, hi, _] = *row;
        if a.min(b) < 1e24 {
            continue;
        }
        let x = if upper == 1.0 {
            FloatElement::ibetac_inv(a, b, t)
        } else {
            FloatElement::ibeta_inv(a, b, t)
        };
        assert_eq!(x, hi, "a = {a:e}, b = {b:e}, t = {t:e}, upper = {upper}");
        checked += 1;
    }
    assert!(checked >= 40, "{checked}");
}

/// The returned root brackets the target between its neighbours, allowing
/// the forward functions their few ulps: `x` is within one ulp of a root of
/// the computed function.
#[test]
fn inverse_round_trips_bracket_the_target() {
    let slack = 1.0 + 16.0 * f64::EPSILON;
    let below = |x: f64| f64::from_bits(x.to_bits() - 1);
    let above = |x: f64| f64::from_bits(x.to_bits() + 1);
    for a in [1e-3, 0.2, 1.0, 3.5, 47.0, 1e4, 1e7] {
        for t in [1e-300, 1e-80, 1e-12, 1e-3, 0.2, 0.5] {
            let x = FloatElement::gamma_p_inv(a, t);
            if x > f64::MIN_POSITIVE {
                let (lo, hi) = (
                    FloatElement::gamma_p(a, below(x)),
                    FloatElement::gamma_p(a, above(x)),
                );
                assert!(
                    lo <= t * slack && t <= hi * slack,
                    "P inv {a} {t}: {x:e} {lo:e} {hi:e}"
                );
            }
            let x = FloatElement::gamma_q_inv(a, t);
            if x > f64::MIN_POSITIVE && x.is_finite() {
                let (hi, lo) = (
                    FloatElement::gamma_q(a, below(x)),
                    FloatElement::gamma_q(a, above(x)),
                );
                assert!(
                    lo <= t * slack && t <= hi * slack,
                    "Q inv {a} {t}: {x:e} {lo:e} {hi:e}"
                );
            }
        }
    }
    for (a, b) in [
        (1e-3, 2.0),
        (0.5, 0.5),
        (2.5, 7.0),
        (60.0, 0.25),
        (400.0, 900.0),
        (1e5, 3e5),
    ] {
        for t in [1e-300, 1e-60, 1e-6, 0.1, 0.5] {
            let x = FloatElement::ibeta_inv(a, b, t);
            if x > f64::MIN_POSITIVE && x < 1.0 {
                let lo = FloatElement::ibeta(a, b, below(x));
                let hi = FloatElement::ibeta(a, b, above(x));
                assert!(
                    lo <= t * slack && t <= hi * slack,
                    "I inv {a} {b} {t}: {x:e}"
                );
            }
            let x = FloatElement::ibetac_inv(a, b, t);
            if x > f64::MIN_POSITIVE && x < 1.0 {
                let hi = FloatElement::ibetac(a, b, below(x));
                let lo = FloatElement::ibetac(a, b, above(x));
                assert!(
                    lo <= t * slack && t <= hi * slack,
                    "1 - I inv {a} {b} {t}: {x:e}"
                );
            }
        }
    }
}

#[test]
fn inverse_domain_edges() {
    let nan = f64::NAN;
    let inf = f64::INFINITY;
    for (a, t) in [
        (nan, 0.5),
        (1.0, nan),
        (0.0, 0.5),
        (-1.0, 0.5),
        (inf, 0.5),
        (1.0, -0.1),
        (1.0, 1.5),
    ] {
        assert!(FloatElement::gamma_p_inv(a, t).is_nan(), "P inv {a} {t}");
        assert!(FloatElement::gamma_q_inv(a, t).is_nan(), "Q inv {a} {t}");
        assert!(FloatElement::ibeta_inv(a, 1.0, t).is_nan(), "I inv {a} {t}");
        assert!(
            FloatElement::ibetac_inv(1.0, a, t).is_nan(),
            "1 - I inv {a} {t}"
        );
    }
    assert_eq!(FloatElement::gamma_p_inv(2.0, 0.0), 0.0);
    assert_eq!(FloatElement::gamma_p_inv(2.0, 1.0), inf);
    assert_eq!(FloatElement::gamma_q_inv(2.0, 1.0), 0.0);
    assert_eq!(FloatElement::gamma_q_inv(2.0, 0.0), inf);
    assert_eq!(FloatElement::ibeta_inv(2.0, 3.0, 0.0), 0.0);
    assert_eq!(FloatElement::ibeta_inv(2.0, 3.0, 1.0), 1.0);
    assert_eq!(FloatElement::ibetac_inv(2.0, 3.0, 0.0), 1.0);
    assert_eq!(FloatElement::ibetac_inv(2.0, 3.0, 1.0), 0.0);
    // Closed forms: Q(1, x) = e^-x and I_x(1, 1) = x.
    let x = FloatElement::gamma_q_inv(1.0, 1e-300);
    assert!(
        (x / (300.0 * core::f64::consts::LN_10) - 1.0).abs() < 4.0 * f64::EPSILON,
        "{x}"
    );
    assert_eq!(FloatElement::ibeta_inv(1.0, 1.0, 0.375), 0.375);
    // f32 rounds the f64 root once.
    let wide = FloatElement::gamma_q_inv(3.5_f64, 1e-30);
    assert_eq!(FloatElement::gamma_q_inv(3.5_f32, 1e-30_f32).to_bits(), {
        let target = f64::from(1e-30_f32);
        (FloatElement::gamma_q_inv(3.5_f64, target) as f32).to_bits()
    });
    assert!(wide > 0.0);
}
