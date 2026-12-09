//! Public quotient throughput on ordinary, cancellation, and extreme inputs.
//! Run the same harness against #317/main and the candidate to compare them.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use eunomia::{Bf16, Complex, F16};
use std::time::Duration;

fn quotient_benchmarks(c: &mut Criterion) {
    let mut group = c.benchmark_group("complex_quotient");
    group.sample_size(10);
    group.warm_up_time(Duration::from_millis(100));
    group.measurement_time(Duration::from_millis(500));

    let ordinary64 = (Complex::new(3.25_f64, -0.75), Complex::new(1.5, 2.25));
    let ordinary32 = (Complex::new(3.25_f32, -0.75), Complex::new(1.5, 2.25));
    let mixed64 = (
        Complex::new(
            f64::from_bits(0x7fe0_0000_0000_0000),
            f64::from_bits(0x3cc0_0000_0000_0000),
        ),
        Complex::new(1.0, 0.0),
    );
    let mixed32 = (
        Complex::new(f32::from_bits(0x7f00_0000), f32::from_bits(0x3480_0000)),
        Complex::new(1.0, 0.0),
    );
    let cancel64 = (
        Complex::new(f64::from_bits(0x3ff0_0000_0000_0001), 1.0),
        Complex::new(1.0, f64::from_bits(0x3fef_ffff_ffff_fffe)),
    );
    let f16_pair = (
        Complex::new(F16::from_f32(3.25), F16::from_f32(-0.75)),
        Complex::new(F16::from_f32(1.5), F16::from_f32(2.25)),
    );
    let bf16_pair = (
        Complex::new(Bf16::from_f32(3.25), Bf16::from_f32(-0.75)),
        Complex::new(Bf16::from_f32(1.5), Bf16::from_f32(2.25)),
    );

    macro_rules! measure {
        ($name:literal, $pair:ident) => {
            group.bench_function($name, |b| {
                b.iter(|| black_box(black_box($pair.0) / black_box($pair.1)));
            });
        };
    }
    measure!("f64_ordinary", ordinary64);
    measure!("f32_ordinary", ordinary32);
    measure!("f64_mixed_scale", mixed64);
    measure!("f32_mixed_scale", mixed32);
    measure!("f64_cancellation", cancel64);
    measure!("f16_ordinary", f16_pair);
    measure!("bf16_ordinary", bf16_pair);
    group.finish();
}

criterion_group!(benches, quotient_benchmarks);
criterion_main!(benches);
