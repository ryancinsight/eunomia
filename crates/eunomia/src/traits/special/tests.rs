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
const GAMMA_FRACTION_BOUND: u32 = 95;
const GAMMA_SMALL_A_BOUND: u32 = 19;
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
    assert!(worst[1] < incgamma::FRACTION_CAP && within(worst[1], GAMMA_FRACTION_BOUND));
    assert!(worst[2] < incgamma::SERIES_CAP && within(worst[2], GAMMA_SMALL_A_BOUND));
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
