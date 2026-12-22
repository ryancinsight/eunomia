//! Regularized incomplete gamma and beta functions, `ln_beta` and the
//! inverses, `f64`, one call per iteration.
//!
//! Each case names the expansion it lands in (see
//! `docs/design/incomplete-gamma-beta.md`): typical parameters near the
//! centre of the distribution, deep tails, and large parameters where the
//! uniform asymptotic expansions keep the work bounded.
//!
//! ```text
//! cargo bench -p eunomia --bench incomplete_gamma_beta
//! ```

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use eunomia::FloatElement;
use std::time::Duration;

fn incomplete_benchmarks(c: &mut Criterion) {
    let mut group = c.benchmark_group("incomplete_gamma_beta");
    group.sample_size(20);
    group.warm_up_time(Duration::from_millis(200));
    group.measurement_time(Duration::from_secs(1));

    let gamma_cases: [(&str, f64, f64); 11] = [
        ("p_series_a2.5_x1.5", 2.5, 1.5),
        ("q_fraction_a2.5_x9", 2.5, 9.0),
        // The fraction's slowest end, x just above 1.1 (112 levels); for
        // a <= 0.3 the small-a form takes it.
        ("q_fraction_a0.5_x1.1", 0.5, 1.1),
        ("q_small_a_a0.05_x1.1", 0.05, 1.1),
        ("q_fraction_a0.05_x1.8", 0.05, 1.8),
        ("q_fraction_a100_x141", 100.0, 141.0),
        ("q_small_a_a0.01_x0.8", 0.01, 0.8),
        ("q_deep_tail_a3_x700", 3.0, 700.0),
        ("temme_a50_x55", 50.0, 55.0),
        ("temme_a1e8_x1e8p3e4", 1e8, 1e8 + 3e4),
        ("p_series_a1e3_x500", 1e3, 500.0),
    ];
    for (name, a, x) in gamma_cases {
        group.bench_function(format!("gamma_{name}"), |b| {
            b.iter(|| black_box(FloatElement::gamma_q(black_box(a), black_box(x))));
        });
    }

    let beta_cases: [(&str, f64, f64, f64); 10] = [
        ("bpser_a0.5_b0.7_x0.3", 0.5, 0.7, 0.3),
        // A skewed pair near its mean, with lambda formed from the exact y.
        (
            "basym_a1e6_b1e22_x1.002e-16",
            1e6,
            1e22,
            1.001_999_999_999_999_9e-16,
        ),
        ("apser_a1e-17_b1e6_x1e-6", 1e-17, 1e6, 1e-6),
        ("apser_a1e-20_b0.5_x0.3", 1e-20, 0.5, 0.3),
        ("bfrac_a2.5_b3.5_x0.2", 2.5, 3.5, 0.2),
        ("bup_bgrat_a30_b20.5_x0.8", 30.0, 20.5, 0.8),
        ("bgrat_a500_b0.5_x0.99", 500.0, 0.5, 0.99),
        ("bfrac_a300_b500_x0.3", 300.0, 500.0, 0.3),
        ("basym_a1e6_b1e6_x0.4999", 1e6, 1e6, 0.4999),
        ("basym_a1e4_b2e4_x0.335", 1e4, 2e4, 0.335),
    ];
    for (name, a, b, x) in beta_cases {
        group.bench_function(format!("ibeta_{name}"), |bencher| {
            bencher.iter(|| {
                black_box(FloatElement::ibeta(
                    black_box(a),
                    black_box(b),
                    black_box(x),
                ))
            });
        });
    }

    group.bench_function("ln_beta_a2.5_b1e6", |b| {
        b.iter(|| black_box(FloatElement::ln_beta(black_box(2.5_f64), black_box(1e6))));
    });

    let inverse_cases: [(&str, f64, f64); 5] = [
        ("gamma_q_inv_a2.5_q0.05", 2.5, 0.05),
        // The root underflows: the least subnormal decides.
        ("gamma_q_inv_a1e-300_q1e-100", 1e-300, 1e-100),
        ("gamma_q_inv_a2.5_q1e-300", 2.5, 1e-300),
        ("gamma_p_inv_a1e6_p1e-10", 1e6, 1e-10),
        ("gamma_p_inv_a0.01_p0.3", 0.01, 0.3),
    ];
    for (name, a, t) in inverse_cases {
        group.bench_function(name, |b| {
            if name.starts_with("gamma_q") {
                b.iter(|| black_box(FloatElement::gamma_q_inv(black_box(a), black_box(t))));
            } else {
                b.iter(|| black_box(FloatElement::gamma_p_inv(black_box(a), black_box(t))));
            }
        });
    }
    let beta_inverse_cases: [(&str, f64, f64, f64); 6] = [
        ("ibeta_inv_a2.5_b3.5_p0.05", 2.5, 3.5, 0.05),
        ("ibetac_inv_a2.5_b3.5_q1e-300", 2.5, 3.5, 1e-300),
        ("ibeta_inv_a1e5_b2e5_p1e-10", 1e5, 2e5, 1e-10),
        // Distributions narrower than the spacing of their roots: the
        // deviate places the root, and the nearer double is chosen.
        ("ibetac_inv_a1e30_b1e30_q0.3", 1e30, 1e30, 0.3),
        ("ibetac_inv_a1e60_b1e290_q0.3", 1e60, 1e290, 0.3),
        ("ibetac_inv_a1e-300_b10_q1e-100", 1e-300, 10.0, 1e-100),
    ];
    for (name, a, bb, t) in beta_inverse_cases {
        group.bench_function(name, |b| {
            if name.starts_with("ibetac") {
                b.iter(|| {
                    black_box(FloatElement::ibetac_inv(
                        black_box(a),
                        black_box(bb),
                        black_box(t),
                    ))
                });
            } else {
                b.iter(|| {
                    black_box(FloatElement::ibeta_inv(
                        black_box(a),
                        black_box(bb),
                        black_box(t),
                    ))
                });
            }
        });
    }
    group.finish();
}

criterion_group!(benches, incomplete_benchmarks);
criterion_main!(benches);
