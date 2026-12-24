//! Quotients whose cross products cancel within the ordinary range.
use eunomia::{Complex, F32, F64};

/// Units in the last place between two finite values of the same sign.
fn distance(a: u64, b: u64) -> u64 {
    a.abs_diff(b)
}

/// The operands, then the real and imaginary part rounded once from the exact quotient.
#[test]
fn double_quotient_stays_within_a_few_units() {
    let operands = [
        0x3ff5_bf55_c583_3c10,
        0xbff7_65a2_6693_b4ea,
        0x3fe7_b6cf_ceee_b3f1,
        0x3fe6_0acf_7efa_2aad,
    ];
    let [a, b, c, d] = operands.map(f64::from_bits);
    let want = [0xbecf_7ce0_0be2_07ca, 0xbfff_9271_c01d_ab3c];
    for power in [0, 60, -60, -120, 110] {
        let scale = 2_f64.powi(power);
        let q = Complex::new(a * scale, b * scale) / Complex::new(c * scale, d * scale);
        assert!(distance(q.re.to_bits(), want[0]) <= 2, "{power}");
        assert!(distance(q.im.to_bits(), want[1]) <= 2, "{power}");
    }
    let q = Complex::new(F64(a), F64(b)) / Complex::new(F64(c), F64(d));
    assert!(distance(q.re.0.to_bits(), want[0]) <= 2);
}

#[test]
fn single_quotient_is_rounded_once_at_any_scale() {
    let operands = [0x3f58_ddb0, 0xbf21_601c, 0x3f1d_0908, 0x3f53_db97];
    let [a, b, c, d] = operands.map(f32::from_bits);
    let want = [0xbafa_baac, 0xbf83_3514];
    for power in [0, -40, 40] {
        let scale = 2_f32.powi(power);
        let q = Complex::new(a * scale, b * scale) / Complex::new(c * scale, d * scale);
        assert_eq!([q.re.to_bits(), q.im.to_bits()], want, "{power}");
    }
    let q = Complex::new(F32(a), F32(b)) / Complex::new(F32(c), F32(d));
    assert_eq!([q.re.0.to_bits(), q.im.0.to_bits()], want);
}

/// `z = q w` with every factor short enough to be exact, so `z / w` must return `q`. The
/// skew makes the cross products cancel by several digits.
#[test]
fn exact_products_divide_back() {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut draw = |bits: u32| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> (64 - bits)) as f64 - 2_f64.powi(bits as i32 - 1) + 0.5
    };
    for _ in 0..20_000 {
        let q = Complex::new(draw(12) * 2_f64.powi(-14), draw(16));
        let w = Complex::new(draw(16), draw(16));
        let z = Complex::new(q.re * w.re - q.im * w.im, q.re * w.im + q.im * w.re);
        // Both sums are exact: 32 bits above the point and 16 below.
        let got = z / w;
        for (got, want) in [(got.re, q.re), (got.im, q.im)] {
            assert!(
                (got - want).abs() <= 8.0 * f64::EPSILON * want.abs(),
                "{got} {want}"
            );
        }
    }
}

/// Relative error, in units of `f64::EPSILON`, of `got` against `num / den`.
fn error_of_ratio(got: f64, num: i128, den: i128) -> f64 {
    let split = |v: i128| {
        let high = v as f64;
        (high, (v - high as i128) as f64)
    };
    let ((nh, nl), (dh, dl)) = (split(num), split(den));
    let residual = got.mul_add(dh, -nh) + got.mul_add(dl, -nl);
    (residual / nh / f64::EPSILON).abs()
}

/// Random 53-bit operands, whose sums keep any share of their products. Integers give the
/// exact quotient, and the parts with mild cancellation are counted to show that they occur.
#[test]
fn mild_cancellation_keeps_its_digits() {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut draw = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        i128::from((state >> 11).cast_signed() - (1_i64 << 52))
    };
    let (mut mild, mut worst) = (0, 0.0_f64);
    for _ in 0..100_000 {
        let (a, b, c, d) = (draw(), draw(), draw(), draw());
        // `(a + ib) / (c + id)`, near the unit circle.
        let unit = f64::EPSILON;
        let part = |v: i128| v as f64 * unit;
        let q = Complex::new(part(a), part(b)) / Complex::new(part(c), part(d));
        let den = c * c + d * d;
        for (got, first, second) in [(q.re, a * c, b * d), (q.im, b * c, -(a * d))] {
            let num = first + second;
            let share = num as f64 / (first.abs() + second.abs()) as f64;
            mild += i32::from((1e-3..0.25).contains(&share.abs()));
            worst = worst.max(error_of_ratio(got, num, den));
        }
    }
    assert!(mild > 10_000, "{mild}");
    assert!(worst <= 8.0, "{worst}");
}

/// Operands with the largest error found, then the real part rounded once.
#[test]
fn largest_known_error_stays_within_the_bound() {
    let z = Complex::new(1.140_434_920_956_134_f64, -0.611_965_400_285_825_4);
    let w = Complex::new(1.003_657_826_152_582_6, 1.032_607_840_740_611_2);
    assert!(distance((z / w).re.to_bits(), 0x3fcf_a5ad_12fa_c87a) <= 8);
}
