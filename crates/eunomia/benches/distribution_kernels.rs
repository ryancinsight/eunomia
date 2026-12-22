//! The gamma and beta densities and their logarithms, `erfcx` and the inverse
//! error functions, `f64`, one call per iteration.
//!
//! Each case names the path it takes (see
//! `docs/design/distribution-kernels.md`).
//!
//! ```text
//! cargo bench -p eunomia --bench distribution_kernels
//! ```

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use eunomia::FloatElement;
use std::time::Duration;

fn distribution_benchmarks(c: &mut Criterion) {
    let mut group = c.benchmark_group("distribution_kernels");
    group.sample_size(20);
    group.warm_up_time(Duration::from_millis(200));
    group.measurement_time(Duration::from_secs(1));

    let gamma_cases: [(&str, f64, f64); 4] = [
        ("small_a2.5_x1.5", 2.5, 1.5),
        ("small_a0.5_x1e-300", 0.5, 1e-300),
        ("exponent_a100_x95", 100.0, 95.0),
        ("exponent_a1e8_x1e8p3e4", 1e8, 1e8 + 3e4),
    ];
    for (name, a, x) in gamma_cases {
        group.bench_function(format!("gamma_p_derivative_{name}"), |b| {
            b.iter(|| black_box(FloatElement::gamma_p_derivative(black_box(a), black_box(x))));
        });
        group.bench_function(format!("ln_gamma_p_derivative_{name}"), |b| {
            b.iter(|| {
                black_box(FloatElement::ln_gamma_p_derivative(
                    black_box(a),
                    black_box(x),
                ))
            });
        });
    }

    let beta_cases: [(&str, f64, f64, f64); 4] = [
        ("small_a2.5_b3.5_x0.2", 2.5, 3.5, 0.2),
        ("small_a0.5_b0.7_x1e-300", 0.5, 0.7, 1e-300),
        ("exponent_a300_b500_x0.4", 300.0, 500.0, 0.4),
        ("exponent_a1e6_b1e22_x1e-16", 1e6, 1e22, 1e-16),
    ];
    for (name, a, b_param, x) in beta_cases {
        group.bench_function(format!("ibeta_derivative_{name}"), |b| {
            b.iter(|| {
                black_box(FloatElement::ibeta_derivative(
                    black_box(a),
                    black_box(b_param),
                    black_box(x),
                ))
            });
        });
        group.bench_function(format!("ln_ibeta_derivative_{name}"), |b| {
            b.iter(|| {
                black_box(FloatElement::ln_ibeta_derivative(
                    black_box(a),
                    black_box(b_param),
                    black_box(x),
                ))
            });
        });
    }

    for (name, x) in [
        ("piece_x0.7", 0.7),
        ("asymptotic_x30", 30.0),
        ("negative_x-3", -3.0),
    ] {
        group.bench_function(format!("erfcx_{name}"), |b| {
            b.iter(|| black_box(FloatElement::erfcx(black_box(x))));
        });
    }
    for (name, p) in [("central_p0.5", 0.5), ("tail_p0.999999", 0.999_999)] {
        group.bench_function(format!("erf_inv_{name}"), |b| {
            b.iter(|| black_box(FloatElement::erf_inv(black_box(p))));
        });
    }
    for (name, q) in [
        ("central_q0.3", 0.3),
        ("tail_q1e-10", 1e-10),
        ("subnormal_q1e-320", 1e-320),
    ] {
        group.bench_function(format!("erfc_inv_{name}"), |b| {
            b.iter(|| black_box(FloatElement::erfc_inv(black_box(q))));
        });
    }
    group.finish();
}

criterion_group!(benches, distribution_benchmarks);
criterion_main!(benches);
