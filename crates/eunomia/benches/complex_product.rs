//! Public complex product throughput for the native components (#349).
//!
//! The `*` operator evaluates the ordinary formula; the `exact_*` entries
//! measure [`Complex::mul_correctly_rounded`]. For the correctly rounded
//! product the ordinary, mixed-scale and real-axis inputs take the first
//! certified error-free path, the cancellation input the second, and the tie
//! input falls back to the exact wide-accumulator kernel.
//!
//! `f64_direct_dft_row` is the product-and-sum loop of a direct DFT, the
//! reference transform of FFT test suites. Those suites run unoptimized, where
//! the cost of a product is the kernel's call structure rather than its
//! arithmetic, so also run this group in the test profile:
//!
//! ```text
//! cargo bench -p eunomia --bench complex_product --profile dev -- f64_direct_dft_row
//! ```

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use eunomia::{Complex, F64};
use std::time::Duration;

fn product_benchmarks(c: &mut Criterion) {
    let mut group = c.benchmark_group("complex_product");
    group.sample_size(20);
    group.warm_up_time(Duration::from_millis(200));
    group.measurement_time(Duration::from_secs(1));

    let ordinary64 = (Complex::new(3.25_f64, -0.75), Complex::new(1.5, 2.25));
    let ordinary32 = (Complex::new(3.25_f32, -0.75), Complex::new(1.5, 2.25));
    let wrapped64 = (
        Complex::new(F64(3.25), F64(-0.75)),
        Complex::new(F64(1.5), F64(2.25)),
    );
    // Products eleven decades apart: before #349 their exact sum took the
    // format-wide accumulator, the case Leto's Hermitian QR hit.
    let mixed64 = (Complex::new(3.25_f64, -0.75e-11), Complex::new(1.5, 2.25));
    let real_axis64 = (Complex::new(0.1_f64, 0.0), Complex::new(0.7, -0.3));
    // `(1 + ε)(1 - ε) - 1·1 = -ε²`: the products cancel to their residuals,
    // which the second certificate places.
    let cancel64 = (
        Complex::new(1.0 + f64::EPSILON, 1.0),
        Complex::new(1.0 - f64::EPSILON, 1.0),
    );
    // `1 + 2^-53` in the imaginary part is an exact tie: the exact kernel.
    let tie64 = (
        Complex::new(1.0_f64, f64::EPSILON / 2.0),
        Complex::new(1.0, 1.0),
    );

    macro_rules! measure {
        ($name:literal, $exact:literal, $pair:ident) => {
            group.bench_function($name, |b| {
                b.iter(|| black_box(black_box($pair.0) * black_box($pair.1)));
            });
            group.bench_function($exact, |b| {
                b.iter(|| black_box(black_box($pair.0).mul_correctly_rounded(black_box($pair.1))));
            });
        };
    }
    measure!("f64_ordinary", "exact_f64_ordinary", ordinary64);
    measure!("f32_ordinary", "exact_f32_ordinary", ordinary32);
    measure!("F64_ordinary", "exact_F64_ordinary", wrapped64);
    measure!("f64_mixed_scale", "exact_f64_mixed_scale", mixed64);
    measure!("f64_real_axis", "exact_f64_real_axis", real_axis64);
    measure!("f64_cancellation", "exact_f64_cancellation", cancel64);
    measure!("f64_tie", "exact_f64_tie", tie64);

    // A dependent chain of products, as in a Givens or Householder update.
    let rotation = Complex::new(0.6_f64, 0.8);
    group.bench_function("f64_chain_64", |b| {
        b.iter(|| {
            let mut z = black_box(Complex::new(1.0_f64, 0.5));
            for _ in 0..64 {
                z *= black_box(rotation);
            }
            z
        });
    });

    // One output bin of a 150-point direct DFT: 150 products against the
    // roots of unity and their running sum.
    let signal: Vec<Complex<f64>> = (0..150_u16)
        .map(|k| {
            let k = f64::from(k);
            Complex::new((0.19 * k).sin(), (0.31 * k).cos())
        })
        .collect();
    let roots: Vec<Complex<f64>> = (0..150_u16)
        .map(|k| {
            let turn = -core::f64::consts::TAU * f64::from(k) / 150.0;
            Complex::new(turn.cos(), turn.sin())
        })
        .collect();
    group.bench_function("f64_direct_dft_row", |b| {
        b.iter(|| {
            let mut sum = Complex::new(0.0_f64, 0.0);
            for (&x, &w) in black_box(&signal).iter().zip(black_box(&roots)) {
                sum += x * w;
            }
            sum
        });
    });
    group.bench_function("exact_f64_direct_dft_row", |b| {
        b.iter(|| {
            let mut sum = Complex::new(0.0_f64, 0.0);
            for (&x, &w) in black_box(&signal).iter().zip(black_box(&roots)) {
                sum += x.mul_correctly_rounded(w);
            }
            sum
        });
    });
    group.finish();
}

criterion_group!(benches, product_benchmarks);
criterion_main!(benches);
