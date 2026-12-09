use criterion::{black_box, criterion_group, criterion_main, Criterion};
use eunomia::scaled_power::scaled_power_ratio_unit;

fn paired_sample(
    inputs: &[(f64, f64, f64, f64)],
    evaluate: impl Fn(f64, f64, f64, f64) -> f64,
) -> f64 {
    let start = std::time::Instant::now();
    let mut sum = 0.0;
    for _ in 0..128 {
        for &(a, n, d, y) in black_box(inputs) {
            sum += evaluate(a, n, d, y);
        }
    }
    black_box(sum);
    start.elapsed().as_secs_f64() * 1e9 / (inputs.len() as f64 * 128.0)
}

fn paired_timings(inputs: &[(f64, f64, f64, f64)]) {
    let mut legacy = [0.0; 15];
    let mut candidate = [0.0; 15];
    for trial in 0..19 {
        for path in [trial % 2, 1 - trial % 2] {
            let ns = if path == 0 {
                paired_sample(inputs, |a, n, d, y| a * (n / d).powf(y))
            } else {
                paired_sample(inputs, scaled_power_ratio_unit)
            };
            if trial >= 4 {
                if path == 0 {
                    legacy[trial - 4] = ns;
                } else {
                    candidate[trial - 4] = ns;
                }
            }
        }
    }
    legacy.sort_by(f64::total_cmp);
    candidate.sort_by(f64::total_cmp);
    let old = legacy[7];
    let new = candidate[7];
    let delta = 100.0 * (new / old - 1.0);
    eprintln!("paired median ns/eval: legacy={old:.3} range_safe={new:.3} ({delta:+.2}%)");
}

fn bench(c: &mut Criterion) {
    let inputs: Vec<_> = (0..4096)
        .map(|i| {
            (
                0.05 + f64::from(i % 197) * 0.01,
                1e5 + f64::from(i % 997) * 23_000.0,
                1e6,
                0.5 + f64::from(i % 89) * 0.025,
            )
        })
        .collect();
    paired_timings(&inputs);
    let mut g = c.benchmark_group("ordinary_power_ratio");
    g.throughput(criterion::Throughput::Elements(inputs.len() as u64));
    g.bench_function("legacy", |b| {
        b.iter(|| {
            let mut sum = 0.0;
            for &(a, n, d, y) in black_box(&inputs) {
                sum += a * (n / d).powf(y);
            }
            black_box(sum)
        });
    });
    g.bench_function("range_safe", |b| {
        b.iter(|| {
            let mut sum = 0.0;
            for &(a, n, d, y) in black_box(&inputs) {
                sum += scaled_power_ratio_unit(a, n, d, y);
            }
            black_box(sum)
        });
    });
    g.finish();
    c.bench_function("exceptional_power_ratio", |b| {
        b.iter(|| {
            black_box(scaled_power_ratio_unit(
                black_box(f64::MIN_POSITIVE),
                2.0,
                1.0,
                1024.0,
            ))
        });
    });
}
criterion_group!(benches, bench);
criterion_main!(benches);
