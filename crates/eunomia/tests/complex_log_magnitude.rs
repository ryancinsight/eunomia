//! Complex logarithms and powers near the unit circle, against 2000-bit references.
#![allow(
    clippy::unreadable_literal,
    clippy::excessive_precision,
    reason = "reference values as printed by the multiprecision program"
)]
use eunomia::{Complex, F16};

/// `x`, `y` and `ln|x + iy|`.
const PLAIN: [(f64, f64, f64); 12] = [
    (1.0, 1e-08, 5e-17),
    (1.0, 1e-06, 4.9999999999975e-13),
    (1.0, 1e-150, 5e-301),
    (0.6, 0.8, 2.2204460492503132e-17),
    (
        0.5403023058681398,
        0.8414709848078965,
        2.4228383963033683e-17,
    ),
    (-0.7677206627344384, 0.640925170579111, 9.00370284808176e-05),
    (
        0.7648421872844884,
        0.644217687237691,
        -5.606697280842279e-17,
    ),
    (1.4, 1.4, 0.6830458269011855),
    (3e-200, 4e-200, -458.907580686375),
    (1e+300, -1e+299, 690.7805030636403),
    (5e-324, 5e-324, -744.0934983311013),
    (-1.0, 1.1e-16, 6.05e-33),
];
/// The same, where the rounding of `x² + y²` alone costs up to eight units.
const BESIDE: [(f64, f64, f64); 6] = [
    (0.2767, 0.7206, -0.258902251462207),
    (0.3622, 0.7691, -0.16237801510045244),
    (0.5494, 0.7726, -0.05337456188620689),
    (0.7545, 0.7298, 0.048508129992582825),
    (0.3462, 1.0458, 0.09677583122265453),
    (0.5744, 1.039, 0.17160203487945588),
];
/// `x`, `y` and `ln|1 + x + iy|`.
const PLUS_ONE: [(f64, f64, f64); 8] = [
    (-0.9999999990686774, 1.0, 4.336808689942018e-19),
    (-0.4, 0.8, 2.2204460492503132e-17),
    (
        -1.0000004450117257,
        1.0000000445048203,
        4.450491830088625e-08,
    ),
    (-1.0, 1.0000000000009095, 9.094947017725146e-13),
    (1e-09, 1e-05, 1.0499999993975001e-09),
    (-0.2, 0.6, -2.2204460492503132e-17),
    (3.0, -2.0, 1.4978661367769954),
    (1e-200, 1e-90, 5e-181),
];
/// `x`, `y` and `ln|x + iy|` of the rounded inputs.
const SINGLE: [(f32, f32, f32); 4] = [
    (1.0, 0.0001, 4.999999525523435e-09),
    (1.0, 0.001, 4.999997713639459e-07),
    (0.6, 0.8, 2.3841858265427618e-08),
    (1.0, 1e-05, 4.9999997198124646e-11),
];

fn close(got: f64, want: f64) {
    // Three units in the last place, and one step for a subnormal result.
    let allowed = (3.0 * f64::EPSILON * want.abs()).max(5e-324);
    assert!((got - want).abs() <= allowed, "{got:e} {want:e}");
}

#[test]
fn logarithms_keep_their_relative_accuracy() {
    for (x, y, want) in PLAIN.into_iter().chain(BESIDE) {
        for z in [Complex::new(x, y), Complex::new(y, -x)] {
            close(z.ln().re, want);
            close(z.log2().re, want / core::f64::consts::LN_2);
            close(z.log10().re, want / core::f64::consts::LN_10);
        }
    }
    for (x, y, want) in PLUS_ONE {
        close(Complex::new(x, y).ln_1p().re, want);
    }
    for (x, y, want) in SINGLE {
        let got = Complex::new(x, y).ln().re;
        assert_eq!(got.to_bits(), want.to_bits(), "{got:e} {want:e}");
    }
}

/// `(1 + 1e-8 i)^1e16` has the magnitude `sqrt(e)`.
#[test]
fn large_powers_near_the_unit_circle_keep_their_magnitude() {
    let power = Complex::new(1.0_f64, 1e-8).powf(1e16);
    assert!((power.norm() / 1.648_721_270_700_128_2 - 1.0).abs() < 1e-15);
    let power = Complex::new(1.0_f32, 1e-3).powf(1e6);
    let want = (0.5e6 * f64::from(1e-3_f32).powi(2).ln_1p()).exp();
    assert!((f64::from(power.norm()) / want - 1.0).abs() < 2e-7);
}

#[test]
fn special_values_are_unchanged() {
    assert_eq!(Complex::new(0.0, 0.0).ln().re, f64::NEG_INFINITY);
    assert_eq!(Complex::new(f64::INFINITY, 1.0).ln().re, f64::INFINITY);
    assert!(Complex::new(f64::NAN, 1.0).ln().re.is_nan());
    assert_eq!(Complex::new(-1.0, 0.0).ln().re, 0.0);
    assert_eq!(Complex::new(0.0, 1.0).ln().re, 0.0);
}

/// Narrow formats evaluate the real part of `ln` and `log2`, and `powf`, in `f64`.
#[test]
fn narrow_formats_round_the_wide_result() {
    for (x, y) in [
        (1.0_f32, 1e-3_f32),
        (0.6, 0.8),
        (1.452_783_1, -1.297_376_9),
        (-0.25, 0.5),
    ] {
        let (z, wide) = (Complex::new(x, y), Complex::new(f64::from(x), f64::from(y)));
        assert_eq!(z.ln().re.to_bits(), (wide.ln().re as f32).to_bits());
        assert_eq!(z.log2().re.to_bits(), (wide.log2().re as f32).to_bits());
        assert_eq!(z.log10().re.to_bits(), (wide.log10().re as f32).to_bits());
        let (power, want) = (z.powf(7.5), wide.powf(7.5));
        assert!((f64::from(power.re) - want.re).abs() <= 1e-7 * want.norm());
        assert!((f64::from(power.im) - want.im).abs() <= 1e-7 * want.norm());
    }
    let half = Complex::new(F16::from_f32(1.0), F16::from_f32(0.031_25));
    let want = 0.5 * 0.031_25_f64.powi(2).ln_1p();
    assert_eq!(half.ln().re.to_f32(), F16::from_f32(want as f32).to_f32());
}
