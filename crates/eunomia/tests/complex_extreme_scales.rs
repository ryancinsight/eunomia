//! Extreme-scale complex contract: quotient-adjacent magnitude, root, exponential,
//! and power behaviors that the naive formulas lose to overflow or underflow.
//! Each case pins a representable result the scaled implementations keep finite.

use eunomia::{Complex, ComplexField, NumericElement};

#[test]
fn norm_and_log_magnitude_survive_extreme_scales() {
    // #257: scaled norm and log-magnitude keep representable magnitudes.
    for k in [-90_i32, -30, 0, 30, 90] {
        let z = Complex::new(2.0_f32.powi(k), 0.0);
        assert_eq!(z.norm(), 2.0_f32.powi(k), "f32 norm at 2^{k}");
        assert_eq!(ComplexField::modulus(z), 2.0_f32.powi(k));
        assert_eq!(z.to_polar().0, 2.0_f32.powi(k));
    }
    for k in [-600_i32, -300, 0, 300, 600] {
        let z = Complex::new(2.0_f64.powi(k), 0.0);
        assert_eq!(z.norm(), 2.0_f64.powi(k), "f64 norm at 2^{k}");
        assert_eq!(ComplexField::modulus(z), 2.0_f64.powi(k));
        assert_eq!(z.to_polar().0, 2.0_f64.powi(k));
    }
    // Mixed components: the smaller one must not vanish or explode.
    let mixed = Complex::new(2.0_f64.powi(300), 2.0_f64.powi(-300));
    assert_eq!(mixed.norm(), 2.0_f64.powi(300));
    // `ln(2^-600) = -600·ln 2`, exactly the scaled log-magnitude.
    let tiny = Complex::new(2.0_f64.powi(-600), 0.0).ln();
    let expected = -600.0 * core::f64::consts::LN_2;
    assert!(
        (tiny.re - expected).abs() <= 1e-12,
        "ln tiny: {} vs {expected}",
        tiny.re
    );
    // `ln|MAX + iMAX| = ln(MAX) + ln 2 / 2`, finite while the norm overflows.
    assert!(Complex::new(f64::MAX, f64::MAX).norm().is_infinite());
    let big = Complex::new(f64::MAX, f64::MAX).ln();
    assert!(
        (big.re - 710.129_286_483_663_9).abs() <= 1e-9,
        "ln big: {}",
        big.re
    );
    // Zero maps to `-inf`, as the scalar logarithm does.
    assert_eq!(Complex::new(0.0_f64, 0.0).ln().re, f64::NEG_INFINITY);
}

#[test]
fn fractional_powers_use_the_scaled_magnitude() {
    // #257: `(MAX + iMAX)^0.5` is finite componentwise. The angle is
    // `π/8`, so the components stand in the ratio `cot(π/8)`; the ballpark
    // pins the `1e154` scale that the naive norm overflows.
    let root = Complex::new(f64::MAX, f64::MAX).powf(0.5);
    let ratio = root.re / root.im;
    assert!(
        (ratio - 2.414_213_562_373_095).abs() <= 1e-12,
        "powf ratio: {ratio}"
    );
    assert!(
        (root.re - 1.473_094_556_9e154).abs() <= 1e143,
        "powf re: {}",
        root.re
    );
    assert!(
        (root.im - 6.101_757_441_3e153).abs() <= 1e143,
        "powf im: {}",
        root.im
    );
    // Ordinary powers keep analytic values: `(3 + 4i)^2 = -7 + 24i`.
    let square = Complex::new(3.0_f64, 4.0).powf(2.0);
    assert!((square.re + 7.0).abs() <= 1e-9, "powf re: {}", square.re);
    assert!((square.im - 24.0).abs() <= 1e-9, "powf im: {}", square.im);
    // `z^0 = 1` on every branch, including the zero base.
    assert_eq!(Complex::new(0.0_f64, 0.0).powf(0.0), Complex::new(1.0, 0.0));
}

#[test]
fn sqrt_keeps_extreme_axes_and_signed_zeros() {
    // #258: exact powers of two round-trip through the scaled form.
    assert_eq!(
        Complex::new(2.0_f64.powi(-600), 0.0).sqrt(),
        Complex::new(2.0_f64.powi(-300), 0.0)
    );
    assert_eq!(
        Complex::new(2.0_f64.powi(600), 0.0).sqrt(),
        Complex::new(2.0_f64.powi(300), 0.0)
    );
    assert_eq!(
        Complex::new(2.0_f32.powi(-90), 0.0).sqrt(),
        Complex::new(2.0_f32.powi(-45), 0.0)
    );
    // No spurious real part on the negative axis; the imaginary sign
    // follows the input's signed zero on every entry point.
    assert_eq!(Complex::new(-4.0_f64, 0.0).sqrt(), Complex::new(0.0, 2.0));
    assert_eq!(Complex::new(-4.0_f64, -0.0).sqrt(), Complex::new(0.0, -2.0));
    assert_eq!(
        ComplexField::sqrt(Complex::new(-4.0_f64, -0.0)),
        Complex::new(0.0, -2.0)
    );
    assert_eq!(
        <Complex<f64> as NumericElement>::sqrt(Complex::new(-4.0_f64, -0.0)),
        Complex::new(0.0, -2.0)
    );
}

#[test]
fn exp_holds_one_exponent_below_overflow() {
    // #261: `e^710` overflows, but both components are representable
    // (about `1.58e308`). The shared exponential factor cancels in the
    // ratio, pinning the phase handling to a few ulps; the bounds pin
    // the `1e308` scale the naive magnitude overflows.
    let big = Complex::new(710.0_f64, core::f64::consts::FRAC_PI_4).exp();
    let ratio = big.re / big.im;
    assert!((ratio - 1.0).abs() <= 1e-14, "exp ratio: {ratio}");
    assert!(
        big.re.is_finite() && big.im.is_finite(),
        "exp finite: {big:?}"
    );
    assert!(
        big.re > 1.5e308 && big.re < f64::MAX,
        "exp scale: {}",
        big.re
    );
    // Zero phase keeps the naive signs: `(e^710, +0)`.
    let real = Complex::new(710.0_f64, 0.0).exp();
    assert!(real.re.is_infinite() && real.re.is_sign_positive());
    assert_eq!(real.im, 0.0);
    // Ordinary ranges are untouched: `e^{iπ} = -1 + 0i`.
    let euler = Complex::new(0.0_f64, core::f64::consts::PI).exp();
    assert!((euler.re + 1.0).abs() < 1e-12 && euler.im.abs() < 1e-12);
}

#[test]
fn tanh_saturates_and_respects_the_pole() {
    // #259: `(400 + 0i)` saturates instead of dividing infinities.
    assert_eq!(Complex::new(400.0_f64, 0.0).tanh(), Complex::new(1.0, 0.0));
    // On the imaginary axis `tanh(iy) = i·tan y`, even next to the pole.
    let pole = Complex::new(0.0_f64, core::f64::consts::FRAC_PI_2).tanh();
    assert_eq!(pole.re, 0.0);
    assert!(
        (pole.im - 1.633_123_935_319_537e16).abs() <= 1.0,
        "tanh pole im: {}",
        pole.im
    );
    // A nonzero real perturbation off the pole stays finite.
    let near = Complex::new(0.5_f64, core::f64::consts::FRAC_PI_2).tanh();
    assert!(near.is_finite(), "near-pole tanh: {near:?}");
    // Ordinary values match the analytic definition.
    let ordinary = Complex::new(1.0_f64, 1.0).tanh();
    let (sinh2, cosh2) = (2.0_f64.sinh(), 2.0_f64.cosh());
    let (sin2, cos2) = (2.0_f64.sin(), 2.0_f64.cos());
    let denom = cosh2 + cos2;
    assert!((ordinary.re - sinh2 / denom).abs() <= 1e-12);
    assert!((ordinary.im - sin2 / denom).abs() <= 1e-12);
}

#[test]
fn negative_powi_reciprocates_first() {
    // #260: representable small results never see the overflowing power.
    // Pin `2^-1024` (subnormal) by bits: the `llvm.powi` lowering overflows
    // the intermediate `2^1024` to infinity before reciprocating on some
    // platforms, yielding `0.0` where the power is representable.
    assert_eq!(
        Complex::new(2.0_f64, 0.0).powi(-1024),
        Complex::new(f64::from_bits(0x0004_0000_0000_0000), 0.0)
    );
    assert_eq!(
        Complex::new(2.0_f64.powi(300), 0.0).powi(-2),
        Complex::new(2.0_f64.powi(-600), 0.0)
    );
    // Mixed bases round-trip through the reciprocal ordering.
    let base = Complex::new(0.5_f64, -1.25);
    let round_trip = base.powi(-3) * base.powi(3);
    assert!(
        (round_trip.re - 1.0).abs() <= 1e-12 && round_trip.im.abs() <= 1e-12,
        "powi round trip: {round_trip:?}"
    );
    // `i32::MIN` stays logarithmic and underflows to zero.
    assert_eq!(
        Complex::new(1.0_f64, 1.0).powi(i32::MIN),
        Complex::new(0.0, 0.0)
    );
    assert_eq!(Complex::new(1.0_f64, 0.0).powi(i32::MIN), Complex::ONE);
}
