//! Exhaustive and randomized sweeps of every storage format against the
//! integer oracle in the parent test.

use super::*;

#[test]
fn byte_formats_round_once_exhaustively() {
    let mut rng = Rng(0x0285_0001);
    let factors = factors(&mut rng, 256);
    let mut tally = Tally::default();
    sweep(
        &Case {
            name: "F8",
            format: F8_FORMAT,
            values: all_bytes(F8),
        },
        &factors,
        &mut tally,
    );
    tally.assert_clean("F8");
    let mut tally = Tally::default();
    sweep(
        &Case {
            name: "F4",
            format: F4_FORMAT,
            values: all_bytes(F4),
        },
        &factors,
        &mut tally,
    );
    tally.assert_clean("F4");
    let mut tally = Tally::default();
    sweep(
        &Case {
            name: "Bf8",
            format: BF8_FORMAT,
            values: all_bytes(Bf8),
        },
        &factors,
        &mut tally,
    );
    tally.assert_clean("Bf8");
    let mut tally = Tally::default();
    sweep(
        &Case {
            name: "Bf4",
            format: BF4_FORMAT,
            values: all_bytes(Bf4),
        },
        &factors,
        &mut tally,
    );
    tally.assert_clean("Bf4");
}

#[test]
fn f16_rounds_once_for_every_value() {
    let mut rng = Rng(0x0285_0016);
    let factors = factors(&mut rng, 4);
    let mut tally = Tally::default();
    sweep(
        &Case {
            name: "F16",
            format: F16_FORMAT,
            values: all_halves(F16),
        },
        &factors,
        &mut tally,
    );
    tally.assert_clean("F16");
}

#[test]
fn bf16_rounds_once_for_every_value() {
    let mut rng = Rng(0x0285_0b16);
    let factors = factors(&mut rng, 4);
    let mut tally = Tally::default();
    sweep(
        &Case {
            name: "Bf16",
            format: BF16_FORMAT,
            values: all_halves(Bf16),
        },
        &factors,
        &mut tally,
    );
    tally.assert_clean("Bf16");
}

fn random_f32(rng: &mut Rng) -> f32 {
    loop {
        let value = f32::from_bits(u32::try_from(rng.next() >> 32).expect("invariant: in range"));
        if value.is_finite() {
            return value;
        }
    }
}

#[test]
fn binary32_rounds_once_on_random_operands() {
    let mut rng = Rng(0x0285_0032);
    let mut tally = Tally::default();
    for _ in 0..200_000 {
        let anywhere = random_f32(&mut rng);
        // A value in [1, 2), the issue's double-rounding sample.
        let unit = f32::from_bits(
            u32::try_from(rng.next() >> 41).expect("invariant: in range") | 0x3F80_0000,
        );
        for (value, factor) in [(anywhere, rng.wide_factor(120)), (unit, rng.near_one())] {
            let wide = f64::from(value);
            let expected = exact_product(wide, factor, F32_FORMAT);
            let product = value.scale_by_factor(factor);
            tally.record(same(f64::from(product), expected), || {
                format!("f32({wide:e}) * {factor:e} = {product:e}, want {expected:e}")
            });
            let wrapped = F32(value).scale_by_factor(factor).0;
            tally.record(same(f64::from(wrapped), expected), || {
                format!("F32({wide:e}) * {factor:e} = {wrapped:e}, want {expected:e}")
            });
            let expected = exact_quotient(wide, factor, F32_FORMAT);
            let quotient = value.divide_by_factor(factor);
            tally.record(same(f64::from(quotient), expected), || {
                format!("f32({wide:e}) / {factor:e} = {quotient:e}, want {expected:e}")
            });
            let wrapped = F32(value).divide_by_factor(factor).0;
            tally.record(same(f64::from(wrapped), expected), || {
                format!("F32({wide:e}) / {factor:e} = {wrapped:e}, want {expected:e}")
            });
        }
    }
    tally.assert_clean("f32/F32");
}

#[test]
fn binary32_si_prefixes_round_once() {
    let mut rng = Rng(0x0285_0033);
    let prefixes = si_prefixes();
    let mut tally = Tally::default();
    for _ in 0..20_000 {
        let value = random_f32(&mut rng);
        let wide = f64::from(value);
        for &factor in &prefixes {
            let expected = exact_product(wide, factor, F32_FORMAT);
            let product = value.scale_by_factor(factor);
            tally.record(same(f64::from(product), expected), || {
                format!("f32({wide:e}) * {factor:e} = {product:e}, want {expected:e}")
            });
            let expected = exact_quotient(wide, factor, F32_FORMAT);
            let quotient = value.divide_by_factor(factor);
            tally.record(same(f64::from(quotient), expected), || {
                format!("f32({wide:e}) / {factor:e} = {quotient:e}, want {expected:e}")
            });
        }
    }
    tally.assert_clean("f32 SI prefixes");
}

#[test]
fn complex32_components_round_once() {
    // The coefficient underflowed (1e-50) or overflowed (1e50) `f32`.
    let phasor = Complex32::new(1.0e30, -3.0e30);
    let scaled = phasor.scale_by_factor(1.0e-50);
    assert_eq!(
        f64::from(scaled.re),
        exact_product(f64::from(1.0e30_f32), 1.0e-50, F32_FORMAT)
    );
    assert_eq!(
        f64::from(scaled.im),
        exact_product(f64::from(-3.0e30_f32), 1.0e-50, F32_FORMAT)
    );
    assert!(scaled.re > 0.0 && scaled.im < 0.0);
    let divided = phasor.divide_by_factor(1.0e50);
    assert_eq!(
        f64::from(divided.re),
        exact_quotient(f64::from(1.0e30_f32), 1.0e50, F32_FORMAT)
    );
    assert_eq!(
        f64::from(divided.im),
        exact_quotient(f64::from(-3.0e30_f32), 1.0e50, F32_FORMAT)
    );

    let mut rng = Rng(0x0285_0c32);
    let mut tally = Tally::default();
    for _ in 0..100_000 {
        let re = random_f32(&mut rng);
        let im = random_f32(&mut rng);
        let factor = if rng.next() & 1 == 0 {
            rng.wide_factor(120)
        } else {
            rng.near_one()
        };
        let value = Complex32::new(re, im);
        let product = value.scale_by_factor(factor);
        let quotient = value.divide_by_factor(factor);
        for (component, result, expected) in [
            (
                "re *",
                product.re,
                exact_product(f64::from(re), factor, F32_FORMAT),
            ),
            (
                "im *",
                product.im,
                exact_product(f64::from(im), factor, F32_FORMAT),
            ),
            (
                "re /",
                quotient.re,
                exact_quotient(f64::from(re), factor, F32_FORMAT),
            ),
            (
                "im /",
                quotient.im,
                exact_quotient(f64::from(im), factor, F32_FORMAT),
            ),
        ] {
            tally.record(same(f64::from(result), expected), || {
                format!("Complex32({re:e}, {im:e}) {component} {factor:e} = {result:e}, want {expected:e}")
            });
        }
    }
    tally.assert_clean("Complex32");
}
