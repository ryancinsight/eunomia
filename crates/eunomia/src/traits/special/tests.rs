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
const INVERSE_STEPS_BOUND: u32 = 17;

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

/// The parameter ranges the inverse sweeps draw from: the ordinary range,
/// vanishing parameters (both, or one against any other), skewed pairs (the
/// larger `1e15` to `1e250` times the smaller, which runs from `1e20` to
/// `1e300` where the distribution is far narrower than the spacing of its
/// root, and from 1 to `1e20` with ratios from `1e10`), and the whole range.
#[derive(Clone, Copy, Debug)]
enum Regime {
    Ordinary,
    Tiny,
    TinyAgainstAny,
    SkewedNarrow,
    Skewed,
    Wide,
}

impl Regime {
    const ALL: [Self; 6] = [
        Self::Ordinary,
        Self::Tiny,
        Self::TinyAgainstAny,
        Self::SkewedNarrow,
        Self::Skewed,
        Self::Wide,
    ];

    /// `(a, b)`; the gamma sweeps use `a`.
    fn draw(self, sequence: &mut Sequence) -> (f64, f64) {
        let (a, b) = match self {
            Self::Ordinary => (
                sequence.log_uniform(-3.0, 8.0),
                sequence.log_uniform(-3.0, 6.0),
            ),
            Self::Tiny => (
                sequence.log_uniform(-300.0, -3.0),
                sequence.log_uniform(-300.0, -3.0),
            ),
            Self::TinyAgainstAny => (
                sequence.log_uniform(-300.0, -3.0),
                sequence.log_uniform(-3.0, 300.0),
            ),
            Self::SkewedNarrow | Self::Skewed => {
                let (low, high, ratio) = match self {
                    Self::SkewedNarrow => (20.0, 60.0, (15.0, 250.0)),
                    _ => (0.0, 20.0, (10.0, 280.0)),
                };
                let a = sequence.log_uniform(low, high);
                (a, (a * sequence.log_uniform(ratio.0, ratio.1)).min(1e307))
            }
            Self::Wide => (
                sequence.log_uniform(-300.0, 300.0),
                sequence.log_uniform(-300.0, 300.0),
            ),
        };
        if sequence.unit() < 0.5 {
            (a, b)
        } else {
            (b, a)
        }
    }
}

/// Whether `x` is a root of the computed tail to within its neighbours:
/// the tail at the double below and the one above bracket the target,
/// allowing the forward functions a relative `64 EPSILON`; a root of 0
/// needs the target beyond the tail at the least subnormal, a root of 1
/// (beta) beyond the tail just below 1.
fn brackets(tail: &dyn Fn(f64) -> f64, increasing: bool, target: f64, x: f64, top: f64) -> bool {
    let slack = 64.0 * f64::EPSILON;
    let below = if x > 0.0 { x.next_down() } else { 0.0 };
    let above = if x > 0.0 {
        x.next_up().min(top)
    } else {
        f64::from_bits(1)
    };
    let (low, high) = (tail(below), tail(above));
    if increasing {
        low <= target * (1.0 + slack) && high >= target * (1.0 - slack)
    } else {
        low >= target * (1.0 - slack) && high <= target * (1.0 + slack)
    }
}

/// The inverses take at most [`INVERSE_STEPS_BOUND`] tail evaluations (a
/// quarter more is allowed) on every regime, and each returned root
/// brackets its target between its neighbours. Before the solver stepped
/// on the exponent of skewed narrow pairs and took large downward steps
/// through `exp` (`expm1` rounds to -1 from about -37), some targets ran
/// into the 100-step cap and returned an unconverged value
/// (`ibetac_inv(1e60, 1e290, 0.3)` gave `7.2e-202` for `1e-230`,
/// `gamma_q_inv(1e-300, 1e-100)` `1.4e-120` for a root that underflows).
#[test]
fn inverse_steps_stay_bounded() {
    let mut sequence = Sequence(0x2545_F491_4F6C_DD1D);
    let mut worst = 0_u32;
    let mut worst_case = (Regime::Ordinary, 0.0, 0.0, 0.0);
    let mut by_regime = [0_u32; 6];
    for (index, regime) in Regime::ALL.into_iter().enumerate() {
        let count = if matches!(regime, Regime::Ordinary) {
            20_000
        } else {
            3_000
        };
        for i in 0..count {
            let t = if sequence.unit() < 0.5 {
                sequence.log_uniform(-307.0, -0.302)
            } else {
                0.5 * sequence.unit()
            };
            if !(t > 0.0 && t <= 0.5) {
                continue;
            }
            let lower = i % 2 == 0;
            let (p, q) = if lower {
                (t, 0.5 + (0.5 - t))
            } else {
                (0.5 + (0.5 - t), t)
            };
            let (a, b) = regime.draw(&mut sequence);
            if !matches!(regime, Regime::SkewedNarrow | Regime::Skewed) {
                let (x, steps) = inverse::gamma_inverse(a, p, q);
                let tail = |v: f64| {
                    let (p, q) = incgamma::gamma_pq(a, v);
                    if lower {
                        p
                    } else {
                        q
                    }
                };
                assert!(
                    x.is_finite() && brackets(&tail, lower, t, x, f64::MAX),
                    "{regime:?}: gamma inverse at a = {a:e}, t = {t:e}, lower = {lower}: {x:e}"
                );
                by_regime[index] = by_regime[index].max(steps);
                if steps > worst {
                    worst = steps;
                    worst_case = (regime, a, 0.0, t);
                }
            }
            let (x, steps) = inverse::beta_inverse(a, b, p, q);
            let tail = |v: f64| {
                let (p, q) = incbeta::ibeta_pair(a, b, v);
                if lower {
                    p
                } else {
                    q
                }
            };
            assert!(
                (0.0..=1.0).contains(&x) && brackets(&tail, lower, t, x, 1.0),
                "{regime:?}: beta inverse at a = {a:e}, b = {b:e}, t = {t:e}, lower = {lower}: {x:e}"
            );
            by_regime[index] = by_regime[index].max(steps);
            if steps > worst {
                worst = steps;
                worst_case = (regime, a, b, t);
            }
        }
    }
    std::println!("inverse worst steps: {worst} at {worst_case:?}; by regime {by_regime:?}");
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
                // Every root of `a = f64::MAX` is within about 40 standard
                // deviations (`1.3e154`) of it, far below half its spacing.
                assert!(a < f64::MAX || x == f64::MAX, "{p} {q}: {x}");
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

/// For `min(a, b) <= 1` the tail computed directly is never much above 1/2
/// (the other is `1 -` it): at most 1/2 plus the few per cent by which
/// `small_pair`'s estimate can misjudge it, and about 0.55 where `b0 >= 40`
/// and `b0 x0 > 0.7` (no direct method for the lower tail there). Two places
/// compute the other tail after the first came out above 1/2 (the lower
/// tail by `bpser` reaches about 0.7 where `x0 < 0.1`, `(x0 b0)^a0 <= 0.7`;
/// the upper by `bup` and `bgrat` 0.8 at `x0 = 0.16`): without either, this
/// fails.
#[test]
fn the_tail_computed_directly_stays_near_or_below_one_half() {
    let mut sequence = Sequence(0x0F0F_1234_5678_9ABD);
    let (mut worst, mut worst_large_b) = (0.0_f64, 0.0_f64);
    for _ in 0..200_000 {
        let small = sequence.log_uniform(-3.0, 0.0);
        let other = sequence.log_uniform(-3.0, 4.0);
        let (a, b) = if sequence.unit() < 0.5 {
            (small, other)
        } else {
            (other, small)
        };
        let x = if sequence.unit() < 0.5 {
            sequence.unit()
        } else {
            sequence.log_uniform(-6.0, 0.0)
        };
        if !(x > 0.0 && x < 1.0) {
            continue;
        }
        let e = incbeta::evaluate(a, b, x);
        let swap = x > 0.5;
        let (b0, x0) = if swap { (a, 1.0 - x) } else { (b, x) };
        let lower_first = match e.method {
            incbeta::Method::Tiny => continue,
            incbeta::Method::Bpser | incbeta::Method::BupBpser | incbeta::Method::Fpser => true,
            _ => false,
        };
        let direct = if lower_first == swap {
            e.upper
        } else {
            e.lower
        };
        if b0 >= 40.0 && b0 * x0 > 0.7 && !lower_first {
            worst_large_b = worst_large_b.max(direct);
        } else {
            assert!(
                direct <= 0.501,
                "I_{x}({a}, {b}): {:?} computed {direct} directly",
                e.method
            );
            worst = worst.max(direct);
        }
    }
    std::println!(
        "largest tail computed directly: {worst}; with b0 >= 40, b0 x0 > 0.7: {worst_large_b}"
    );
    assert!(worst_large_b <= 0.56, "{worst_large_b}");
}

/// Where the tails at neighbouring doubles differ by clearly more than
/// their error (the root's conditioning `T/(x T')` is small: parameters
/// from `1e4` near the centre), the inverses return the double at which
/// `|ln(T/t)|` is smallest, with rare exceptions where Halley's last step
/// stops within the evaluation noise of the root but on the farther double
/// (counted, and bounded here): when two adjacent doubles bracket the root
/// the tails decide between them (`nearer`), and a beta root above 1/2,
/// found in `1 - x`, is checked against its other neighbour wherever the
/// deviates of the two differ by `1e-12` or more (`complement_root`).
#[test]
fn well_conditioned_roots_are_the_nearer_double() {
    let mut sequence = Sequence(0x1234_5678_9ABC_DEF1);
    let (mut checked, mut farther) = ([0_u32; 2], [0_u32; 2]);
    for i in 0..3000 {
        let a = sequence.log_uniform(4.0, 22.0);
        let t = sequence.log_uniform(-12.0, -0.302);
        let lower = i % 2 == 0;
        let (p, q) = if lower {
            (t, 0.5 + (0.5 - t))
        } else {
            (0.5 + (0.5 - t), t)
        };
        let distance = |tail: f64| libm::fabs(libm::log(tail / t));
        let (x, _) = inverse::gamma_inverse(a, p, q);
        let tail = |v: f64| {
            let (p, q) = incgamma::gamma_pq(a, v);
            distance(if lower { p } else { q })
        };
        checked[0] += 1;
        if !(tail(x) <= tail(x.next_up()) && tail(x) <= tail(x.next_down())) {
            farther[0] += 1;
        }
        let b = a * sequence.log_uniform(-1.0, 1.0);
        let (x, _) = inverse::beta_inverse(a, b, p, q);
        let deviate = |v: f64| {
            let e = incbeta::beta_exponent(a, b, incbeta::Arg::new(v)).hi;
            libm::sqrt(2.0 * e.max(0.0))
        };
        if x > 0.5 && libm::fabs(deviate(x.next_up()) - deviate(x.next_down())) < 2e-12 {
            continue;
        }
        let tail = |v: f64| {
            let e = incbeta::evaluate(a, b, v);
            distance(if lower { e.lower } else { e.upper })
        };
        checked[1] += 1;
        if !(tail(x) <= tail(x.next_up()) && tail(x) <= tail(x.next_down())) {
            farther[1] += 1;
        }
    }
    std::println!(
        "farther double: gamma {} of {}, beta {} of {}",
        farther[0],
        checked[0],
        farther[1],
        checked[1]
    );
    assert!(checked[1] > 2000, "{checked:?}");
    assert!(
        farther[0] * 100 <= checked[0] && farther[1] * 100 <= checked[1],
        "{farther:?} of {checked:?}"
    );
}

/// Units in the last place between two positive finite doubles.
fn ulps_apart(value: f64, reference: f64) -> u64 {
    value.to_bits().abs_diff(reference.to_bits())
}

/// Deep lower tails with `(a + b) x` below `2^-53 a`, where `(a + b) x` must
/// come from exact products rather than from `a - lambda`'s low word (20
/// ulps measured at the first row when it did not). References are mpmath
/// 1.4.1 `betainc(a, b, 0, x, regularized=True)` at 80 digits, rounded once.
///
/// The second list takes the other side of the prefactor's exponent: `x` is
/// `1 - y` with `y` from `2^-53` to `2^-40` exact, `min(a, b)` small enough
/// that the tail in `x` is the one near 1/2, so `bgrat` computes it from
/// the prefactor at `(x, y)` with `y` the exact input (the `y` side of
/// [`incbeta::beta_exponent`]). References as above (the generator's
/// continued fraction at 80 digits).
#[test]
fn deep_lower_tails_keep_the_small_side_exact() {
    use crate::FloatElement;
    for (a, b, x, reference) in [
        (
            12.206_229_749_052_103,
            4_390.346_394_878_332,
            1.386_465_054_301_962_7e-20,
            1.473_003_497_266_701_4e-207,
        ),
        (
            17.443_485_159_809_487,
            30.871_417_088_505_403,
            1.275_823_696_972_098_6e-17,
            8.119_404_814_075_618e-283,
        ),
        (
            10.696_862_895_588_342,
            0.062_207_084_650_982_79,
            1.215_269_186_648_330_2e-26,
            4.255_562_806_386_509e-280,
        ),
        (15.25, 900.5, 1e-22, 1.559_638_004_009_642_2e-303),
        (11.0, 37.75, 3e-19, 3.752_677_801_068_842e-194),
    ] {
        let value = FloatElement::ibeta(a, b, x);
        assert!(
            ulps_apart(value, reference) <= 2,
            "I_{x}({a}, {b}) = {value}"
        );
    }
    for (a, b, y_exponent, reference) in [
        (30.0, 1e-3, -40, 0.023_484_873_779_410_168),
        (200.0, 0.005, -53, 0.143_018_799_653_707_17),
        (12.5, 0.004, -44, 0.103_947_905_221_678_46),
    ] {
        let x = 1.0 - libm::scalbn(1.0, y_exponent);
        let evaluation = incbeta::evaluate(a, b, x);
        assert!(
            matches!(
                evaluation.method,
                incbeta::Method::Bgrat | incbeta::Method::BupBgrat
            ),
            "I_{x}({a}, {b}): {:?}",
            evaluation.method
        );
        let value = FloatElement::ibeta(a, b, x);
        assert!(
            ulps_apart(value, reference) <= 2,
            "I_{x}({a}, {b}) = {value}"
        );
    }
}

/// Subnormal arguments, where the products and powers of `x` (or of `y`
/// inside `bgrat` and `bup`) would be rounded on the subnormal grid: the
/// reviewer's reproducers, which were wrong by up to the whole value (`1 -
/// I` of 0 for `7.2e-10`, `I` of 1 for 0.691), and their inverses, which
/// returned 0 for roots near `1e-315` and `1e-320`. Forward references are
/// the generator's 80-digit continued fraction, rounded once; the roots are
/// the exact roots of the rounded targets (`1e-315` and `1e-320` rounded
/// to the subnormal grid, within half a spacing).
#[test]
fn subnormal_arguments_keep_full_accuracy() {
    use crate::FloatElement;
    for (a, b, x, lower, upper) in [
        (
            1e-12,
            20.0,
            1e-315,
            0.999_999_999_278_233_5,
            7.217_665_643_770_263e-10,
        ),
        (
            1e-8,
            50.0,
            1e-320,
            0.999_992_676_546_461,
            7.323_453_538_990_885_5e-6,
        ),
        (
            1e-6,
            3.0,
            1e-320,
            0.999_264_943_045_306_2,
            7.350_569_546_937_297e-4,
        ),
        (
            5e-4,
            59.2,
            1e-323,
            0.691_046_038_129_228_6,
            0.308_953_961_870_771_4,
        ),
        (
            0.05,
            24.2,
            1e-323,
            8.514_610_535_392_15e-17,
            0.999_999_999_999_999_9,
        ),
        // `apser`, with `x z` and `b x` formed from the shifted `x`.
        (
            1e-17,
            2.37,
            1e-320,
            0.999_999_999_999_992_7,
            7.356_126_969_269_584e-15,
        ),
        (
            5e-17,
            13.3,
            3.3e-321,
            0.999_999_999_999_963_3,
            3.674_044_344_348_101_5e-14,
        ),
    ] {
        let (i, c) = (FloatElement::ibeta(a, b, x), FloatElement::ibetac(a, b, x));
        assert!(ulps_apart(i, lower) <= 2, "I_{x}({a}, {b}) = {i}");
        assert!(ulps_apart(c, upper) <= 3, "1 - I_{x}({a}, {b}) = {c}");
    }
    // A normal `x` with both parameters tiny, where `b z` underflows in
    // `bgrat` and `BRATIO` returns the `bup` sum alone (6.713251813771324e-16
    // before, 5e9 ulps off).
    let c = FloatElement::ibetac(
        6.993_304_857_039_843e-25,
        1.041_716_455_286_162_7e-9,
        1.470_685_821_362_543_4e-305,
    );
    assert!(ulps_apart(c, 6.713_256_697_580_631e-16) <= 2, "{c}");
    for (a, b, q, root) in [
        (1e-12, 20.0, 7.217_665_643_770_263e-10, 1e-315),
        (1e-8, 50.0, 7.323_453_538_990_885_5e-6, 1e-320),
        (1e-6, 3.0, 7.350_569_546_937_297e-4, 1e-320),
    ] {
        let x = FloatElement::ibetac_inv(a, b, q);
        assert!(x > 0.0 && ulps_apart(x, root) <= 1, "root {x:e}, {root:e}");
        let tail = |v: f64| FloatElement::ibetac(a, b, v);
        assert!(brackets(&tail, false, q, x, 1.0), "root {x:e}");
    }
}

/// Inverse paths that only these inputs reach: an estimate that underflows
/// must still be refined to a nonzero root; a root below half the least
/// subnormal is zero, not the least subnormal; and a downward step of
/// hundreds in `ln x` must go through `exp`, not `expm1`.
#[test]
fn inverse_underflow_paths_give_the_reference_roots() {
    use crate::FloatElement;
    let root = FloatElement::ibetac_inv(
        3.720_715_711_800_647e-18,
        3.063_229_570_707_800_3e246,
        5.804_529_436_357_535e-141,
    );
    assert!(
        ulps_apart(root, 9.047_481_013_126_781e-245) <= 1,
        "root {root}"
    );
    // The power-form estimate underflows (its `ln Gamma(a + 1)` is the
    // difference of two logarithms near 43, whose rounding over
    // `a = 2.4e-19` can be any size), and returning 0 there fails here. The
    // root, from mpmath at 80 digits, is `1.9000546316456013e-251`, with
    // conditioning `Q/a` near 580.
    let root: f64 =
        FloatElement::gamma_q_inv(2.444_376_786_898_892_4e-19, 1.409_744_837_749_06e-16);
    assert!(
        (root / 1.900_054_631_645_601_3e-251 - 1.0).abs() < 1e-12,
        "root {root:e}"
    );
    assert_eq!(FloatElement::gamma_q_inv(1e-300, 1e-100), 0.0);
    assert_eq!(FloatElement::ibetac_inv(1e-300, 10.0, 1e-100), 0.0);
    let (a, b, q) = (
        8.994_096_902_034_793e-119,
        1.024_173_040_879_242e196,
        2.679_227_215_666_42e-67,
    );
    let root = FloatElement::ibetac_inv(a, b, q);
    let tail = |x: f64| FloatElement::ibetac(a, b, x);
    assert!(brackets(&tail, false, q, root, 1.0), "root {root}");
}

/// A tiny parameter against one near `f64::MAX` with a subnormal-scale `x`
/// and `b x` in `(1, 4]`: the scaled ratio `p 2^600 / a` overflows, and the
/// exponent must fall back to the unscaled form (the complement was wrong
/// in its leading digit, and the inverses returned roots probing it).
/// References are mpmath 1.4.1 `betainc(a, b, x, 1, regularized=True)` at
/// 400 digits, rounded once.
#[test]
fn overflowing_scaled_ratios_keep_the_tail() {
    use crate::FloatElement;
    let max = f64::MAX;
    for (a, b, x, reference) in [
        (
            1.960_627_796_577_586e-160,
            max,
            2.225_073_858_507_201e-308,
            7.409_903_387_812_264e-163,
        ),
        (
            1e-160,
            8.988e307,
            2.225_073_858_507_201e-308,
            4.890_752_270_154_218e-162,
        ),
        (
            1.059_517_336_488_144_7e-128,
            max,
            2.225_073_858_507_201e-308,
            4.004_289_398_933_171e-131,
        ),
        (1e-300, max, 1e-308, 6.492_535_566_698_007e-302),
    ] {
        let value = FloatElement::ibetac(a, b, x);
        assert!(
            ulps_apart(value, reference) <= 4,
            "1 - I_{x}({a}, {b}) = {value}"
        );
    }
    let (a, b, q) = (
        2.102_613_698_669_741_2e-184,
        1.176_316_756_069_487_3e308,
        2.800_891_818_085_057_4e-185,
    );
    let root = FloatElement::ibetac_inv(a, b, q);
    let tail = |x: f64| FloatElement::ibetac(a, b, x);
    assert!(root > 0.0 && root < 2e-308, "root {root}");
    assert!(brackets(&tail, false, q, root, 1.0), "root {root}");
}
