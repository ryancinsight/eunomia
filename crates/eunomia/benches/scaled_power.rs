use criterion::{black_box, criterion_group, criterion_main, Criterion};
use eunomia::scaled_power::scaled_power_ratio_unit;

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
