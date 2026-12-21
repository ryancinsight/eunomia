//! Correctly rounded dot product throughput (#316).
//!
//! For each length, three measurements per format:
//!
//! - `naive`: `left.iter().zip(right).map(|(a, b)| a * b).sum()`, the
//!   sequential rounded baseline (not correctly rounded);
//! - `fused`: `fused_dot` on well-conditioned data, which the certified
//!   error-free kernel places (the fast path);
//! - `fused_ill`: `fused_dot` on `GenDot` data with condition number about
//!   `2^100` (`2^40` for `f32`), where the certificate fails and the exact long
//!   accumulator runs (the certificate's cost included).
//! - `compensated`, `compensated_ill`: `compensated_dot` on the `fused` and
//!   `fused_ill` data, one pass of the certified kernel with no accumulator;
//!
//! A second group per format measures the fixed cost on short rows
//! (`n ∈ {1, 2, 3, 4, 8}`), where a consumer such as first-order uncertainty
//! propagation calls `fused_dot` many times:
//!
//! - `short`: well-conditioned nonzero integers, `[1, 2, …]·[4, 5, …]`;
//! - `short_zero`: an exact zero total, `[1, 2, …]·[n, 0, …, 0, -1]`;
//! - `short_cancel`: `[2^p, 1, -2^p, 2, 3, …]·[1, 1, …]` (`p` the format's
//!   precision), whose result needs the residual `1` (one term and two terms:
//!   `[2^p]` and `[2^p, -2^p]`);
//! - `short_underflow`: `[t, 1, 2, …]·[t, 0, 0, …]` with `t·t` below the least
//!   subnormal, so the total rounds to `+0`.
//!
//! ```text
//! cargo bench -p eunomia --bench fused_dot
//! ```

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use eunomia::{RealElement, RealField};
use std::time::Duration;

const LENGTHS: [usize; 5] = [4, 16, 64, 256, 1024];

const SHORT_LENGTHS: [usize; 5] = [1, 2, 3, 4, 8];

/// The short-row cases for length `n`, as `f64` pairs: `precision` is `2^p`,
/// `tiny` a factor whose square underflows the format.
fn short_cases(n: usize, precision: f64, tiny: f64) -> [(&'static str, Vec<f64>, Vec<f64>); 4] {
    let count = |offset: f64| {
        (0..n)
            .map(|index| index as f64 + offset)
            .collect::<Vec<_>>()
    };
    let nonzero = (count(1.0), count(4.0));
    let mut zero_right = vec![0.0; n];
    zero_right[0] = n as f64;
    zero_right[n - 1] -= 1.0;
    let zero = (count(1.0), zero_right);
    let cancel_left = match n {
        1 => vec![precision],
        2 => vec![precision, -precision],
        _ => [precision, 1.0, -precision]
            .into_iter()
            .chain((3..n).map(|index| index as f64 - 1.0))
            .collect(),
    };
    let cancel = (cancel_left, vec![1.0; n]);
    let mut under_left = count(0.0);
    under_left[0] = tiny;
    let mut under_right = vec![0.0; n];
    under_right[0] = tiny;
    let underflow = (under_left, under_right);
    [
        ("short", nonzero.0, nonzero.1),
        ("short_zero", zero.0, zero.1),
        ("short_cancel", cancel.0, cancel.1),
        ("short_underflow", underflow.0, underflow.1),
    ]
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Uniform in `[-1, 1)·2^exponent`.
    fn uniform(&mut self, exponent: i32) -> f64 {
        let unit = (self.next() >> 11) as f64 / (1_u64 << 52) as f64 - 1.0;
        unit * 2.0_f64.powi(exponent)
    }
}

/// Ogita–Rump–Oishi `GenDot`, with the exact partial sums from `fused_dot`.
fn gen_dot<T: RealElement + Copy>(
    random: &mut Random,
    length: usize,
    condition: i32,
    from: impl Fn(f64) -> T,
    to: impl Fn(T) -> f64,
) -> (Vec<T>, Vec<T>) {
    let half = length / 2;
    let mut left = Vec::with_capacity(length);
    let mut right = Vec::with_capacity(length);
    for index in 0..half {
        let exponent = if index == 0 {
            condition / 2 + 1
        } else if index + 1 == half {
            0
        } else {
            (random.next() % (condition as u64 / 2 + 1)) as i32
        };
        left.push(from(random.uniform(exponent)));
        right.push(from(random.uniform(exponent)));
    }
    let tail = length - half;
    for index in 0..tail {
        let exponent = (condition / 2) * (tail - 1 - index) as i32 / (tail as i32 - 1).max(1);
        let x = from(random.uniform(exponent) + 2.0_f64.powi(exponent - 60));
        left.push(x);
        let partial = to(T::fused_dot(&left[..left.len() - 1], &right));
        right.push(from((random.uniform(exponent) - partial) / to(x)));
    }
    for index in (1..length).rev() {
        let other = (random.next() % (index as u64 + 1)) as usize;
        left.swap(index, other);
        right.swap(index, other);
    }
    (left, right)
}

macro_rules! format_group {
    ($c:ident, $name:literal, $ty:ty, $condition:expr) => {{
        let mut group = $c.benchmark_group($name);
        group.sample_size(30);
        group.warm_up_time(Duration::from_millis(300));
        group.measurement_time(Duration::from_secs(1));
        let mut random = Random(0x0316_0316);
        for length in LENGTHS {
            group.throughput(Throughput::Elements(length as u64));
            let left: Vec<$ty> = (0..length).map(|_| random.uniform(0) as $ty).collect();
            let right: Vec<$ty> = (0..length).map(|_| random.uniform(0) as $ty).collect();
            let (ill_left, ill_right) = gen_dot::<$ty>(
                &mut random,
                length,
                $condition,
                |value| value as $ty,
                |value| f64::from(value),
            );
            group.bench_with_input(BenchmarkId::new("naive", length), &length, |b, _| {
                b.iter(|| {
                    let sum: $ty = black_box(&left)
                        .iter()
                        .zip(black_box(&right))
                        .map(|(a, b)| a * b)
                        .sum();
                    black_box(sum)
                });
            });
            group.bench_with_input(BenchmarkId::new("fused", length), &length, |b, _| {
                b.iter(|| black_box(<$ty>::fused_dot(black_box(&left), black_box(&right))));
            });
            group.bench_with_input(BenchmarkId::new("fused_ill", length), &length, |b, _| {
                b.iter(|| {
                    black_box(<$ty>::fused_dot(
                        black_box(&ill_left),
                        black_box(&ill_right),
                    ))
                });
            });
            group.bench_with_input(BenchmarkId::new("compensated", length), &length, |b, _| {
                b.iter(|| black_box(<$ty>::compensated_dot(black_box(&left), black_box(&right))));
            });
            group.bench_with_input(
                BenchmarkId::new("compensated_ill", length),
                &length,
                |b, _| {
                    b.iter(|| {
                        black_box(<$ty>::compensated_dot(
                            black_box(&ill_left),
                            black_box(&ill_right),
                        ))
                    });
                },
            );
            group.bench_with_input(BenchmarkId::new("fused_sum", length), &length, |b, _| {
                b.iter(|| black_box(<$ty>::fused_sum(black_box(&left))));
            });
        }
        group.finish();
    }};
}

macro_rules! short_group {
    ($c:ident, $name:literal, $ty:ty, $precision:expr, $tiny:expr) => {{
        let mut group = $c.benchmark_group($name);
        group.sample_size(30);
        group.warm_up_time(Duration::from_millis(300));
        group.measurement_time(Duration::from_secs(1));
        for length in SHORT_LENGTHS {
            for (case, left, right) in short_cases(length, $precision, $tiny) {
                let left: Vec<$ty> = left.into_iter().map(|value| value as $ty).collect();
                let right: Vec<$ty> = right.into_iter().map(|value| value as $ty).collect();
                group.bench_with_input(BenchmarkId::new(case, length), &length, |b, _| {
                    b.iter(|| black_box(<$ty>::fused_dot(black_box(&left), black_box(&right))));
                });
            }
        }
        group.finish();
    }};
}

fn dot_benchmarks(c: &mut Criterion) {
    format_group!(c, "fused_dot_f64", f64, 100);
    format_group!(c, "fused_dot_f32", f32, 40);
    short_group!(c, "fused_dot_short_f64", f64, 2.0_f64.powi(53), 1e-300);
    short_group!(c, "fused_dot_short_f32", f32, 2.0_f64.powi(24), 1e-30);
}

criterion_group!(benches, dot_benchmarks);
criterion_main!(benches);
