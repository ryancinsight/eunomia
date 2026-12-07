use core::cmp::Ordering;
use core::ops::Neg;

use eunomia::{
    Bf16, Bf4, Bf8, Complex, ComplexField, FloatElement, NumericElement, RealElement, F16, F32, F4,
    F64, F8, I16, I32, I8,
};

#[test]
fn complex_order_is_consistent_with_equality() {
    let value = Complex::new(3.0_f64, -0.0);
    let positive_zero = Complex::new(3.0_f64, 0.0);
    for (a, b) in [
        (value, value),
        (value, positive_zero),
        (positive_zero, value),
    ] {
        assert_eq!(a, b);
        assert_eq!(a.partial_cmp(&b), Some(Ordering::Equal));
        assert!(a <= b);
        assert!(a >= b);
    }
    assert_eq!(value.partial_cmp(&Complex::new(4.0, 0.0)), None);
    let unordered = Complex::new(3.0, f64::NAN);
    assert_eq!(unordered.partial_cmp(&unordered), None);
    assert_ne!(unordered, Complex::new(3.0, f64::NAN));
}

fn assert_sign_mask<T: FloatElement + RealElement + Neg<Output = T>>() {
    let positive = <T as FloatElement>::from_f64(1.0);
    let negative = -positive;
    let zero = T::ZERO;
    let negative_zero = -zero;
    for z in [
        Complex::new(positive, negative),
        Complex::new(zero, negative_zero),
    ] {
        let flipped = z.bitxor(Complex::<T>::SIGN_MASK);
        let negated = -z;
        assert_eq!(flipped.re.to_f64().to_bits(), negated.re.to_f64().to_bits());
        assert_eq!(flipped.im.to_f64().to_bits(), negated.im.to_f64().to_bits());
    }
}

#[test]
fn complex_sign_mask_negates_both_float_components() {
    assert_sign_mask::<f32>();
    assert_sign_mask::<f64>();
    assert_sign_mask::<F32>();
    assert_sign_mask::<F64>();
    assert_sign_mask::<F16>();
    assert_sign_mask::<Bf16>();
    assert_sign_mask::<Bf8>();
    assert_sign_mask::<Bf4>();
    assert_sign_mask::<F8>();
    assert_sign_mask::<F4>();
}

fn assert_signed_integer_arithmetic<T: RealElement + Neg<Output = T>>() {
    let value = Complex::new(T::MAX_VALUE, T::MIN_VALUE);
    let one = Complex::new(T::ONE, -T::ONE);
    let two = Complex::new(T::ONE + T::ONE, T::ZERO);
    assert_eq!(value.checked_add(one), None);
    assert_eq!(value.saturating_add(one), value);
    assert_eq!(
        value.wrapping_add(one),
        Complex::new(T::MIN_VALUE, T::MAX_VALUE)
    );
    assert_eq!(
        Complex::new(T::MIN_VALUE, T::MAX_VALUE).wrapping_sub(one),
        value
    );
    assert_eq!(value.checked_mul(two), None);
    assert_eq!(value.saturating_mul(two), value);
    assert_eq!(
        value.wrapping_mul(two),
        Complex::new(-(T::ONE + T::ONE), T::ZERO)
    );
    assert_eq!(value.checked_div(Complex::ZERO), None);
    assert_eq!(
        Complex::new(T::MIN_VALUE, T::ZERO).checked_div(Complex::new(-T::ONE, T::ZERO)),
        None
    );
    let both_min = Complex::new(T::MIN_VALUE, T::MIN_VALUE);
    assert_eq!(both_min.checked_div(both_min), Some(Complex::ONE));
}

#[test]
fn checked_saturating_and_wrapping_complex_operations_use_integer_policy() {
    assert_signed_integer_arithmetic::<i8>();
    assert_signed_integer_arithmetic::<i16>();
    assert_signed_integer_arithmetic::<i32>();
    assert_signed_integer_arithmetic::<i64>();
    assert_signed_integer_arithmetic::<isize>();
    assert_signed_integer_arithmetic::<I8>();
    assert_signed_integer_arithmetic::<I16>();
    assert_signed_integer_arithmetic::<I32>();

    // The imaginary partial products overflow i8 but cancel exactly.
    let lhs = Complex::new(10_i8, 10);
    let rhs = Complex::new(10_i8, -10);
    assert_eq!(lhs.saturating_mul(rhs), Complex::new(127, 0));
    let lhs = Complex::new(12_i8, 1);
    let rhs = Complex::new(11_i8, 6);
    assert_eq!(lhs.checked_mul(rhs), Some(Complex::new(126, 83)));
    let lhs = Complex::new(13_i8, 13);
    let rhs = Complex::new(13_i8, -4);
    assert_eq!(lhs.checked_div(rhs), Some(Complex::new(0, 1)));
    let lhs = Complex::new(20_i8, 1);
    let rhs = Complex::new(20_i8, 1);
    assert_eq!(lhs.checked_div(rhs), Some(Complex::ONE));
    // This real quotient is -1.8, which truncates toward zero.
    assert_eq!(
        Complex::new(-9_i8, 0).checked_div(Complex::new(5, 0)),
        Some(Complex::new(-1, 0))
    );
    // 150 - 150 cancels in the real component, and 50 - 450 in the imaginary
    // component is saturated only after the full combination.
    let lhs = Complex::new(5_i8, -15);
    let rhs = Complex::new(30_i8, -10);
    assert_eq!(lhs.saturating_mul(rhs), Complex::new(0, i8::MIN));
}

#[test]
fn complex_trig_scales_finite_components_past_hyperbolic_overflow() {
    let x = core::f64::consts::FRAC_PI_4;
    for y in [710.75_f64, -710.75] {
        let z = Complex::new(x, y);
        let expected = (y.abs() - 1.5 * core::f64::consts::LN_2).exp();
        for (value, imag_sign) in [(z.sin(), y), (z.cos(), -y)] {
            assert!((value.re / expected - 1.0).abs() < 2e-13);
            assert!((value.im / expected.copysign(imag_sign) - 1.0).abs() < 2e-13);
        }
        assert_eq!(ComplexField::sin(z), z.sin());
        assert_eq!(ComplexField::cos(z), z.cos());
    }

    let z = Complex::new(core::f32::consts::FRAC_PI_4, 89.5_f32);
    let expected = (89.5_f64 - 1.5 * core::f64::consts::LN_2).exp() as f32;
    assert!((z.sin().re / expected - 1.0).abs() < 3.0 * f32::EPSILON);
    assert!((z.cos().im / -expected - 1.0).abs() < 3.0 * f32::EPSILON);

    let z = Complex::new(F8::from_f32(0.125), F8::from_f32(8.0));
    assert_eq!(z.sin().re, F8::from_f64(0.125_f64.sin() * 8.0_f64.cosh()));
}

#[test]
fn complex_trig_keeps_zero_and_tiny_components_when_other_components_overflow() {
    let axis = Complex::new(-0.0_f64, 1000.0);
    assert_eq!(axis.sin().re.to_bits(), (-0.0_f64).to_bits());
    assert_eq!(axis.sin().im, f64::INFINITY);
    assert_eq!(axis.cos().re, f64::INFINITY);
    assert_eq!(axis.cos().im.to_bits(), 0.0_f64.to_bits());

    let mixed = Complex::new(f64::from_bits(1), 1410.0);
    let expected = (1410.0 - 1075.0 * core::f64::consts::LN_2).exp();
    assert!((mixed.sin().re / expected - 1.0).abs() < 2e-13);
    assert_eq!(mixed.sin().im, f64::INFINITY);
    assert_eq!(mixed.cos().re, f64::INFINITY);
    assert!((mixed.cos().im / -expected - 1.0).abs() < 2e-13);
}
