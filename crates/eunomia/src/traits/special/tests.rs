//! Work bounds and robustness of the incomplete gamma and beta kernels.
//!
//! Accuracy is tested against mpmath fixtures in
//! `tests/float_special/incomplete*.rs`; these tests sweep deterministic
//! pseudo-random grids over the whole parameter range instead, and check that
//! no data-dependent loop comes near its cap, that every valid input gives a
//! finite probability whose two tails sum to one, and that the extreme
//! representable parameters do not break the kernels.

extern crate std;

use super::{incbeta, incgamma, inverse};

/// xorshift64*: a fixed sequence, so the grids are the same on every run.
struct Sequence(u64);

impl Sequence {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let bits = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        bits as f64 / (1_u64 << 53) as f64
    }

    fn log_uniform(&mut self, low: f64, high: f64) -> f64 {
        libm::pow(10.0, low + (high - low) * self.unit())
    }

    fn signed(&mut self) -> f64 {
        2.0 * self.unit() - 1.0
    }
}

/// The largest term counts measured on these grids, stated in
/// `docs/design/incomplete-gamma-beta.md`. The assertion allows a quarter
/// more, so a change that makes any loop materially slower fails here.
const GAMMA_SERIES_BOUND: u32 = 74;
/// The fraction's depth is [`incgamma::fraction_depth`], at most 112.
const GAMMA_FRACTION_BOUND: u32 = 112;
const GAMMA_SMALL_A_BOUND: u32 = 21;
const BETA_TERMS_BOUND: u32 = 113;
const INVERSE_STEPS_BOUND: u32 = 14;

fn within(measured: u32, documented: u32) -> bool {
    measured <= documented + documented / 4
}

#[test]
fn incomplete_gamma_term_counts_stay_bounded() {
    let mut sequence = Sequence(0x9E37_79B9_7F4A_7C15);
    let mut worst = [0_u32; 4];
    for _ in 0..200_000 {
        let a = sequence.log_uniform(-3.0, 8.5);
        let spread = match (sequence.unit() * 4.0) as u32 {
            0 => sequence.log_uniform(-3.0, 1.0) * a,
            1 => a + sequence.signed() * 40.0 * libm::sqrt(a.max(1.0)),
            2 => sequence.log_uniform(-8.0, 4.0),
            _ => a * (1.0 + sequence.signed()),
        };
        let x = spread.abs();
        if x == 0.0 {
            continue;
        }
        let (p, q, n) = incgamma::evaluate(a, x);
        assert!(
            p.is_finite() && q.is_finite() && (0.0..=1.0).contains(&p),
            "{a} {x}"
        );
        assert!((p + q - 1.0).abs() <= 4.0 * f64::EPSILON, "{a} {x} {p} {q}");
        let slot = match incgamma::select(a, x) {
            incgamma::Method::Series => 0,
            incgamma::Method::Fraction => 1,
            incgamma::Method::SmallA => 2,
            incgamma::Method::Temme => 3,
        };
        worst[slot] = worst[slot].max(n);
    }
    std::println!(
        "gamma worst terms: series {} fraction {} small-a {}",
        worst[0],
        worst[1],
        worst[2]
    );
    assert!(worst[0] < incgamma::SERIES_CAP && within(worst[0], GAMMA_SERIES_BOUND));
    assert!(worst[1] <= GAMMA_FRACTION_BOUND);
    assert!(worst[2] < incgamma::SERIES_CAP && within(worst[2], GAMMA_SMALL_A_BOUND));
}

/// [`incgamma::fraction_depth`] is fitted to computed depths; check on
/// random points over the whole fraction region, including the transition
/// `x ~ a` for `a <= 20` and `x ~ 1.4 a` above, that evaluating deeper
/// changes the value by no more than the rounding of the evaluation itself.
#[test]
fn incomplete_gamma_fraction_depth_suffices() {
    let mut sequence = Sequence(0x0123_4567_89AB_CDEF);
    let mut worst = 0.0_f64;
    let mut checked = 0;
    for i in 0..200_000 {
        let a = match i % 3 {
            0 => sequence.log_uniform(-3.0, 1.31),
            1 => sequence.log_uniform(1.3, 8.5),
            _ => sequence.log_uniform(-3.0, 0.0),
        };
        let x = match i % 4 {
            0 => a + sequence.log_uniform(-3.0, 1.0),
            1 => a * (1.0 + sequence.log_uniform(-3.0, 1.5)),
            2 => 1.1 + sequence.log_uniform(-4.0, 0.5),
            _ => sequence.log_uniform(0.0, 6.0),
        };
        if incgamma::select(a, x) != incgamma::Method::Fraction {
            continue;
        }
        let depth = incgamma::fraction_depth(a, x);
        let value = incgamma::fraction_denominator(a, x, depth);
        let deeper = incgamma::fraction_denominator(a, x, depth + 60);
        // The fraction is the reciprocal of the denominator.
        let (value, deeper) = (value.hi + value.lo, deeper.hi + deeper.lo);
        let change = (value / deeper - 1.0).abs() / f64::EPSILON;
        assert!(change <= 2.0, "a = {a}, x = {x}, depth {depth}: {change}");
        worst = worst.max(change);
        checked += 1;
    }
    std::println!("gamma fraction: {checked} points, largest change {worst:.2} eps");
    assert!(checked > 50_000);
}

#[test]
fn incomplete_beta_term_counts_stay_bounded() {
    use incbeta::Method;
    let mut sequence = Sequence(0xD1B5_4A32_D192_ED03);
    let mut worst: std::vec::Vec<(Method, u32)> = std::vec::Vec::new();
    for _ in 0..100_000 {
        let a = sequence.log_uniform(-3.0, 6.5);
        let b = sequence.log_uniform(-3.0, 6.5);
        let mean = a / (a + b);
        let sd = libm::sqrt(a * b / ((a + b) * (a + b) * (a + b + 1.0)));
        let x = match (sequence.unit() * 3.0) as u32 {
            0 => mean + sequence.signed() * 30.0 * sd,
            1 => sequence.unit(),
            _ => sequence.log_uniform(-12.0, 0.0),
        };
        if x <= 0.0 || x >= 1.0 {
            continue;
        }
        let e = incbeta::evaluate(a, b, x);
        assert!(
            e.lower.is_finite() && (0.0..=1.0).contains(&e.lower),
            "{a} {b} {x} {e:?}"
        );
        assert!(
            (e.lower + e.upper - 1.0).abs() <= 4.0 * f64::EPSILON,
            "{a} {b} {x} {e:?}"
        );
        match worst.iter_mut().find(|(m, _)| *m == e.method) {
            Some(entry) => entry.1 = entry.1.max(e.terms),
            None => worst.push((e.method, e.terms)),
        }
    }
    std::println!("beta worst terms by method: {worst:?}");
    let overall = worst.iter().map(|&(_, n)| n).max().unwrap_or(0);
    assert!(overall < incbeta::FRACTION_CAP && within(overall, BETA_TERMS_BOUND));
}

#[test]
fn inverse_steps_stay_bounded() {
    let mut sequence = Sequence(0x2545_F491_4F6C_DD1D);
    let mut worst = 0_u32;
    let mut worst_case = (0.0, 0.0, 0.0);
    for i in 0..20_000 {
        let t = if sequence.unit() < 0.5 {
            sequence.log_uniform(-307.0, -0.302)
        } else {
            sequence.unit()
        };
        if !(t > 0.0 && t < 1.0) {
            continue;
        }
        let (p, q) = if i % 2 == 0 {
            (t, 0.5 + (0.5 - t))
        } else {
            (0.5 + (0.5 - t), t)
        };
        let a = sequence.log_uniform(-3.0, 8.0);
        let (x, steps) = inverse::gamma_inverse(a, p, q);
        assert!(x >= 0.0 && x.is_finite(), "gamma {a} {p} {q} -> {x}");
        if steps > worst {
            worst = steps;
            worst_case = (a, t, 0.0);
        }
        let a = sequence.log_uniform(-3.0, 6.0);
        let b = sequence.log_uniform(-3.0, 6.0);
        let (x, steps) = inverse::beta_inverse(a, b, p, q);
        assert!((0.0..=1.0).contains(&x), "beta {a} {b} {p} {q} -> {x}");
        if steps > worst {
            worst = steps;
            worst_case = (a, b, t);
        }
    }
    std::println!("inverse worst steps: {worst} at {worst_case:?}");
    assert!(worst < inverse::ITERATION_CAP && within(worst, INVERSE_STEPS_BOUND));
}

#[test]
fn extreme_parameters_give_finite_probabilities() {
    let parameters = [
        f64::from_bits(1),
        1e-300,
        f64::MIN_POSITIVE,
        1e-20,
        1e-3,
        0.5,
        1.0,
        7.0,
        1e3,
        1e8,
        1e15,
        1e300,
        f64::MAX,
    ];
    let points = [
        f64::from_bits(1),
        1e-300,
        1e-20,
        1e-5,
        0.25,
        0.5,
        0.75,
        1.0 - 1e-16,
        1.0 - 1e-5,
    ];
    for &a in &parameters {
        for &x in &[
            f64::from_bits(1),
            1e-300,
            1e-10,
            1.0,
            1e3,
            1e8,
            1e300,
            f64::MAX,
        ] {
            let (p, q) = incgamma::gamma_pq(a, x);
            assert!(
                (0.0..=1.0).contains(&p) && (0.0..=1.0).contains(&q),
                "P({a}, {x}) = {p}, {q}"
            );
        }
        for &b in &parameters {
            for &x in &points {
                let (i, ic) = incbeta::ibeta_pair(a, b, x);
                assert!(
                    (0.0..=1.0).contains(&i) && (0.0..=1.0).contains(&ic),
                    "I({a}, {b}, {x}) = {i}, {ic}"
                );
            }
        }
    }
}

/// Where `a + b` overflows, the distribution is a step at its mean
/// `a/(a + b)` far narrower than the spacing of `x` there, so the values are
/// 0, 1/2 or 1 (the expansions themselves would form `a + b`).
#[test]
fn overflowing_parameter_sums_give_the_step() {
    let max = f64::MAX;
    let above_half = 0.5_f64 + f64::EPSILON / 2.0;
    let below_half = 0.5 - f64::EPSILON / 4.0;
    for (a, b, x, lower) in [
        (9e307, 9e307, 0.5, 0.5),
        (max, max, 0.5, 0.5),
        (9e307, 9e307, above_half, 1.0),
        (9e307, 9e307, below_half, 0.0),
        (1.5e308, 1e308, 0.61, 1.0),
        (1.5e308, 1e308, 0.59, 0.0),
        (max, 1e300, 0.75, 0.0),
        (max, 1e300, 1.0 - f64::EPSILON, 1.0),
    ] {
        let (i, ic) = incbeta::ibeta_pair(a, b, x);
        assert_eq!((i, ic), (lower, 1.0 - lower), "I_{x}({a}, {b})");
        // I_x(a, b) = 1 - I_(1-x)(b, a), where 1 - x is exact.
        if x >= 0.5 {
            let (mi, mic) = incbeta::ibeta_pair(b, a, 1.0 - x);
            assert_eq!((mic, mi), (i, ic), "mirror of I_{x}({a}, {b})");
        }
    }
    for (a, b, t, root) in [
        (1e308, 1e308, 0.3, 0.5),
        (1e308, 1e308, 0.5, 0.5),
        (max, max, 1e-300, 0.5),
        (1.5e308, 1e308, 0.3, 0.6),
    ] {
        assert_eq!(super::ibeta_inv(a, b, t), root, "ibeta_inv({a}, {b}, {t})");
        assert_eq!(
            super::ibetac_inv(a, b, t),
            root,
            "ibetac_inv({a}, {b}, {t})"
        );
    }
}

/// [`dw::two_prod`]'s residual is exact for a factor beyond the Veltkamp
/// split's range too, on every target (compared with `std`'s correctly
/// rounded `mul_add`).
#[test]
fn two_prod_is_exact_for_factors_near_the_top_of_the_range() {
    let mut sequence = Sequence(0x2545_F491_4F6C_DD1D);
    for _ in 0..20_000 {
        let big = sequence.log_uniform(299.0, 308.2);
        let sign = if sequence.unit() < 0.5 { -1.0 } else { 1.0 };
        let small = sign * sequence.log_uniform(-300.0, 0.0);
        for (a, b) in [(big, small), (small, big)] {
            let (p, e) = super::dw::two_prod(a, b);
            if p.is_finite() {
                assert_eq!(e, a.mul_add(b, -p), "{a:e} * {b:e}");
            }
        }
    }
}

/// With both parameters from `1e299` up (and with sums that overflow) the
/// distribution is far narrower than the spacing at its mean, so across the
/// doubles around `a/(a + b)` the tails step once from 0 to 1 (through 1/2
/// only at an exact mean), and each inverse returns one of the two doubles
/// at the step. Without an exact residual for `(a + b) x` on targets
/// without fused multiply-add, `a - (a + b) x` was rounding noise there and
/// gave 1/2 or the opposite tail.
#[test]
fn huge_parameters_step_once_at_the_mean() {
    let mut sequence = Sequence(0x6A09_E667_F3BC_C908);
    for i in 0..600 {
        let (a, b) = if i % 3 == 2 {
            // `a + b` overflows: both above `f64::MAX / 2`.
            (
                f64::MAX * (0.5 + 0.5 * sequence.unit()),
                f64::MAX * (0.5 + 0.5 * sequence.unit()),
            )
        } else {
            let scale = sequence.log_uniform(299.5, 306.0);
            (
                scale * (0.1 + sequence.unit()),
                scale * (0.1 + sequence.unit()),
            )
        };
        let mean = (0.5 * a) / (0.5 * a + 0.5 * b);
        let mut xs = std::vec![mean];
        let (mut down, mut up) = (mean, mean);
        for _ in 0..6 {
            down = down.next_down();
            up = up.next_up();
            xs.insert(0, down);
            xs.push(up);
        }
        let mut previous = 0.0;
        for &x in &xs {
            let (lower, upper) = incbeta::ibeta_pair(a, b, x);
            assert!(
                [0.0, 0.5, 1.0].contains(&lower) && lower + upper == 1.0,
                "I_{x:e}({a:e}, {b:e}) = {lower}, {upper}"
            );
            assert!(lower >= previous, "I_x({a:e}, {b:e}) decreases at {x:e}");
            previous = lower;
        }
        assert_eq!(previous, 1.0, "no step near the mean of ({a:e}, {b:e})");
        for t in [1e-300, 0.01, 0.5, 0.9] {
            let root = super::ibeta_inv(a, b, t);
            let (below, _) = incbeta::ibeta_pair(a, b, root.next_down());
            let (above, _) = incbeta::ibeta_pair(a, b, root.next_up());
            assert!(
                below < t && above > t,
                "ibeta_inv({a:e}, {b:e}, {t}) = {root:e} is not at the step"
            );
            let root = super::ibetac_inv(a, b, t);
            let (_, below) = incbeta::ibeta_pair(a, b, root.next_down());
            let (_, above) = incbeta::ibeta_pair(a, b, root.next_up());
            assert!(
                below > t && above < t,
                "ibetac_inv({a:e}, {b:e}, {t}) = {root:e} is not at the step"
            );
        }
    }
}

/// Where the distribution is about as narrow as the spacing of its root
/// (parameters from about `1e25`), the inverses return a double whose
/// neighbours bracket the target. A Halley step of `1e-13` in `ln x`,
/// hundreds of ulps there, was taken for convergence: `gamma_q_inv` was 492
/// ulps from the root at `a = 1.4e29`, `ibeta_inv` 456 at `a, b` near
/// `1e33`.
#[test]
fn inverses_of_narrow_distributions_bracket_the_target() {
    let mut sequence = Sequence(0xBB67_AE85_84CA_A73B);
    for _ in 0..400 {
        let scale = sequence.log_uniform(20.0, 300.0);
        let a = scale * (0.1 + sequence.unit());
        let b = scale * (0.1 + sequence.unit());
        for t in [1e-300, 1e-20, 0.01, 0.3, 0.5] {
            let x = super::gamma_p_inv(a, t);
            let (below, above) = (
                super::gamma_p(a, x.next_down()),
                super::gamma_p(a, x.next_up()),
            );
            assert!(below <= t && t <= above, "gamma_p_inv({a:e}, {t}) = {x:e}");
            let x = super::gamma_q_inv(a, t);
            let (below, above) = (
                super::gamma_q(a, x.next_down()),
                super::gamma_q(a, x.next_up()),
            );
            assert!(below >= t && t >= above, "gamma_q_inv({a:e}, {t}) = {x:e}");
            let x = super::ibeta_inv(a, b, t);
            let (below, above) = (
                super::ibeta(a, b, x.next_down()),
                super::ibeta(a, b, x.next_up()),
            );
            assert!(
                below <= t && t <= above,
                "ibeta_inv({a:e}, {b:e}, {t}) = {x:e}"
            );
            let x = super::ibetac_inv(a, b, t);
            let (below, above) = (
                super::ibetac(a, b, x.next_down()),
                super::ibetac(a, b, x.next_up()),
            );
            assert!(
                below >= t && t >= above,
                "ibetac_inv({a:e}, {b:e}, {t}) = {x:e}"
            );
        }
    }
}

#[test]
fn inverses_at_extreme_parameters_stay_in_range() {
    let parameters = [
        f64::from_bits(1),
        1e-300,
        1e-20,
        1e-3,
        1.0,
        1e3,
        1e15,
        1e100,
        1e300,
        f64::MAX,
    ];
    let targets = [
        f64::from_bits(1),
        1e-300,
        1e-20,
        0.25,
        0.5,
        0.75,
        1.0 - 1e-16,
    ];
    for &a in &parameters {
        for &t in &targets {
            for (p, q) in [(t, 0.5 + (0.5 - t)), (0.5 + (0.5 - t), t)] {
                let (x, steps) = inverse::gamma_inverse(a, p, q);
                assert!(
                    x >= 0.0 && !x.is_nan() && steps <= inverse::ITERATION_CAP,
                    "{a} {p} {q}: {x}"
                );
                for &b in &parameters {
                    let (x, steps) = inverse::beta_inverse(a, b, p, q);
                    assert!(
                        (0.0..=1.0).contains(&x) && steps <= inverse::ITERATION_CAP,
                        "{a} {b} {p} {q}: {x}"
                    );
                }
            }
        }
    }
}
