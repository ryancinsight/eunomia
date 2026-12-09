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

// Prior 64-bit quotient guard, retained only as a measured benchmark
// control. Exceptional inputs always delegate to the production evaluator.
#[inline(always)]
fn previous_guard(a: f64, n: f64, d: f64, y: f64) -> f64 {
    const LOWER: u64 = 960 << 52;
    const WIDTH: u64 = 1 << 59;
    const SIGN: u64 = 1 << 63;
    let q = n / d;
    let scale = ((a.to_bits() & !SIGN) | (n.to_bits() & SIGN)).wrapping_sub(LOWER);
    let ratio = q.to_bits().wrapping_sub(LOWER);
    let excess = 7.0_f64.to_bits().wrapping_sub(y.to_bits() & !SIGN);
    if (scale | ratio | (excess & SIGN)) < WIDTH {
        a * q.powf(y)
    } else {
        scaled_power_ratio_unit(a, n, d, y)
    }
}

// Separate predivision schedule with the same normal-range proof.
#[inline(always)]
fn predivision_guard(a: f64, n: f64, d: f64, y: f64) -> f64 {
    const LOWER: u32 = 960 << 20;
    const WIDTH: u32 = 1 << 27;
    const SIGN: u32 = 1 << 31;
    let scale = ((a.to_bits() >> 32) as u32 & !SIGN).wrapping_sub(LOWER);
    let numerator = ((n.to_bits() >> 32) as u32).wrapping_sub(LOWER);
    let denominator = ((d.to_bits() >> 32) as u32).wrapping_sub(LOWER);
    let exponent = (y.to_bits() >> 32) as u32 & !SIGN;
    let excess = 0x401b_ffff_u32.wrapping_sub(exponent);
    // |y| < 7 and the original operands in the window guarantee normal
    // intermediates and result even for a ratio spanning 128 binades.
    if (scale | numerator | denominator | (excess & SIGN)) < WIDTH {
        a * (n / d).powf(y)
    } else {
        scaled_power_ratio_unit(a, n, d, y)
    }
}

fn guard_comparison(inputs: &[(f64, f64, f64, f64)]) {
    for &(a, n, d, y) in inputs {
        let expected = (a * (n / d).powf(y)).to_bits();
        assert_eq!(previous_guard(a, n, d, y).to_bits(), expected);
        assert_eq!(predivision_guard(a, n, d, y).to_bits(), expected);
        assert_eq!(scaled_power_ratio_unit(a, n, d, y).to_bits(), expected);
    }
    let mut samples = [[0.0; 16]; 4];
    for trial in 0..20 {
        for offset in 0..4 {
            let path = (trial + offset) % 4;
            let ns = match path {
                0 => paired_sample(inputs, |a, n, d, y| a * (n / d).powf(y)),
                1 => paired_sample(inputs, scaled_power_ratio_unit),
                2 => paired_sample(inputs, previous_guard),
                _ => paired_sample(inputs, predivision_guard),
            };
            if trial >= 4 {
                samples[path][trial - 4] = ns;
            }
        }
    }
    let [legacy, high_word, prior, predivision] = samples.map(|mut x| {
        x.sort_by(f64::total_cmp);
        (x[7] + x[8]) * 0.5
    });
    eprintln!(
        "guard comparison ns/eval: legacy={legacy:.3} high_word={high_word:.3} prior={prior:.3} predivision={predivision:.3}"
    );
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
    guard_comparison(&inputs);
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
