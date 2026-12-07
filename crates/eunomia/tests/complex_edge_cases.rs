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

#[test]
#[allow(
    clippy::op_ref,
    reason = "exercise the public reference operator implementations"
)]
fn integer_quotient_uses_widened_components_for_ordinary_operators() {
    use eunomia::I8;

    let a = Complex::new(I8(100), I8(20));
    let b = Complex::new(I8(20), I8(4));
    let expected = Complex::new(I8(5), I8(0));
    assert_eq!(a.checked_div(b), Some(expected));
    assert_eq!(a / b, expected);
    assert_eq!(&a / &b, expected);
    assert_eq!(&a / b, expected);
    assert_eq!(a / &b, expected);
    let mut assigned = a;
    assigned /= b;
    assert_eq!(assigned, expected);

    let a = Complex::new(100_i8, 20);
    let b = Complex::new(20_i8, 4);
    assert_eq!(a / b, Complex::new(5, 0));

    assert_eq!(
        Complex::new(I8(101), I8(-27)) / Complex::new(I8(20), I8(5)),
        Complex::new(I8(4), I8(-2))
    );
    let large = Complex::new(i64::MIN, i64::MIN);
    assert_eq!(large / large, Complex::new(1, 0));
    let wrapped_overflow = Complex::new(I8(i8::MIN), I8(0)) / Complex::new(I8(-1), I8(0));
    assert_eq!(wrapped_overflow, Complex::new(I8(i8::MIN), I8(0)));
    assert_eq!(Complex::new(I8(8), I8(3)) / Complex::ZERO, Complex::ZERO);
}

#[test]
#[should_panic(expected = "complex integer division by zero or quotient out of range")]
fn primitive_integer_complex_division_rejects_zero() {
    let _ = Complex::new(12_i8, -3) / Complex::ZERO;
}

#[test]
#[should_panic(expected = "complex integer division by zero or quotient out of range")]
fn primitive_integer_complex_division_rejects_quotient_overflow() {
    let _ = Complex::new(i8::MIN, 0) / Complex::new(-1_i8, 0);
}

#[test]
fn integer_complex_geometry_widens_before_roots() {
    use eunomia::I8;

    assert_eq!(
        NumericElement::abs(Complex::new(I8(12), I8(5))),
        Complex::new(I8(13), I8(0))
    );
    assert_eq!(
        NumericElement::abs(Complex::new(12_i8, -5)),
        Complex::new(13, 0)
    );
    assert_eq!(
        NumericElement::abs(Complex::new(i64::MIN, i64::MIN)),
        Complex::new(i64::MAX, 0)
    );
    assert_eq!(
        NumericElement::sqrt(Complex::new(3_i32, 4)),
        Complex::new(2, 1)
    );
    assert_eq!(
        NumericElement::sqrt(Complex::new(3_i32, -4)),
        Complex::new(2, -1)
    );
    assert_eq!(
        NumericElement::sqrt(Complex::new(-4_i32, 0)),
        Complex::new(0, 2)
    );
    assert_eq!(
        NumericElement::sqrt(Complex::new(1_i64 << 60, 0)),
        Complex::new(1 << 30, 0)
    );
    assert_eq!(
        NumericElement::sqrt(Complex::new(1_i8, -1)),
        Complex::new(1, 0)
    );
}

#[test]
#[allow(
    clippy::op_ref,
    reason = "exercise the public reference operator implementations"
)]
fn complex_products_keep_representable_components() {
    let s = f64::from_bits(1);
    let a = Complex::new(s, s);
    let b = Complex::new(0.5, 0.5);
    let expected = Complex::new(0.0, s);
    assert_eq!(a * b, expected);
    assert_eq!(&a * &b, expected);
    assert_eq!(a * &b, expected);
    assert_eq!(&a * b, expected);
    let mut assigned = a;
    assigned *= b;
    assert_eq!(assigned, expected);

    let x = 2.0_f64.powi(600);
    let huge = Complex::new(x, x);
    assert_eq!(huge * huge, Complex::new(0.0, f64::INFINITY));

    let s = f32::from_bits(1);
    assert_eq!(
        Complex::new(s, s) * Complex::new(0.5, 0.5),
        Complex::new(0.0, s)
    );
    assert_eq!(
        Complex::new(F16::from_bits(1), F16::from_bits(1))
            * Complex::new(F16::from_f32(0.5), F16::from_f32(0.5)),
        Complex::new(F16::ZERO, F16::from_bits(1))
    );

    assert_eq!(
        Complex::new(2.0_f64, 3.0) * Complex::new(4.0, -1.0),
        Complex::new(11.0, 10.0)
    );
    let nonfinite = Complex::new(f64::INFINITY, 0.0) * Complex::new(0.0, 1.0);
    assert!(nonfinite.re.is_nan());
    assert_eq!(nonfinite.im, f64::INFINITY);

    let d = 2.0_f64.powi(-27);
    let rounded_products_cancel = Complex::new(1.0 + d, 1.0) * Complex::new(1.0 - d, 1.0);
    assert_eq!(rounded_products_cancel.re, -2.0_f64.powi(-54));

    let zero_products = Complex::new(-0.0_f64, 0.0) * Complex::new(1.0, 1.0);
    assert_eq!(zero_products.re.to_bits(), (-0.0_f64).to_bits());
    assert_eq!(zero_products.im.to_bits(), 0);
}

#[test]
fn complex_operators_keep_the_fallback_for_external_owned_components() {
    #[derive(Clone, Debug, PartialEq)]
    struct Scalar(i32);
    macro_rules! impl_op {
        ($op:ident,$method:ident,$token:tt) => {
            impl core::ops::$op for Scalar {
                type Output = Self;
                fn $method(self, rhs: Self) -> Self {
                    Self(self.0 $token rhs.0)
                }
            }
        };
    }
    impl_op!(Add,add,+);
    impl_op!(Sub,sub,-);
    impl_op!(Mul,mul,*);
    impl_op!(Div,div,/);

    let z = Complex::new(Scalar(2), Scalar(3));
    let w = Complex::new(Scalar(0), Scalar(1));
    assert_eq!(z.clone() * w.clone(), Complex::new(Scalar(-3), Scalar(2)));
    assert_eq!(z / w, Complex::new(Scalar(3), Scalar(-2)));
}

#[test]
fn integral_axis_powers_reduce_phase_without_rounding_the_argument() {
    let axes = [
        Complex::new(1.0_f64, 0.0),
        Complex::new(0.0, 1.0),
        Complex::new(-1.0, 0.0),
        Complex::new(0.0, -1.0),
    ];
    for (index, z) in axes.into_iter().enumerate() {
        for n in [2.0_f64.powi(53), -2.0_f64.powi(53), f64::MAX, -f64::MAX] {
            assert_eq!(z.powf(n), axes[0]);
            assert_eq!(ComplexField::powf(z, n), axes[0]);
        }
        for n in [1_i32, -1, 2, -2, 3, -3, 5, -5] {
            let quarter_turns = usize::try_from(n.rem_euclid(4)).expect("residue fits usize");
            assert_eq!(z.powf(f64::from(n)), axes[(index * quarter_turns) % 4]);
        }
    }

    let z = Complex::new(0.0_f32, 1.0);
    assert_eq!(z.powf(2.0_f32.powi(24)), Complex::ONE);
    let z = Complex::new(0.0_f64, -2.0);
    assert_eq!(z.powf(-3.0), Complex::new(0.0, -0.125));
    let z = Complex::new(0.0_f64, 1.0);
    let root = z.powf(0.5);
    assert!((root.re - core::f64::consts::FRAC_1_SQRT_2).abs() <= f64::EPSILON);
    assert!((root.im - core::f64::consts::FRAC_1_SQRT_2).abs() <= f64::EPSILON);
}

#[test]
#[allow(clippy::op_ref, reason = "qualify all public reference operators")]
fn unsigned_complex_division_widens_before_truncating_components() {
    let a = Complex::new(100_u8, 80);
    let b = Complex::new(20_u8, 10);
    let expected = Complex::new(5, 1);
    assert_eq!(a / b, expected);
    assert_eq!(&a / b, expected);
    assert_eq!(a / &b, expected);
    assert_eq!(&a / &b, expected);
    let mut assigned = a;
    assigned /= b;
    assert_eq!(assigned, expected);
    assert_eq!(
        Complex::new(3_u8, 1) / Complex::new(3, 2),
        Complex::new(0, 0)
    );

    let full = Complex::new(u64::MAX, u64::MAX);
    assert_eq!(full / full, Complex::new(1, 0));
    let full = Complex::new(u128::MAX, u128::MAX);
    assert_eq!(full / full, Complex::new(1, 0));
    assert_eq!(full / Complex::new(1, 1), Complex::new(u128::MAX, 0));
    let fifth = u128::MAX / 5;
    assert_eq!(
        Complex::new(u128::MAX, u128::MAX - 2) / Complex::new(2, 1),
        Complex::new(3 * fifth - 1, fifth - 1)
    );
}

#[test]
#[should_panic(expected = "complex integer division by zero or quotient out of range")]
fn unsigned_complex_division_rejects_zero_divisors() {
    let _ = Complex::new(1_u128, 1) / Complex::new(0, 0);
}

#[test]
#[should_panic(expected = "complex integer division by zero or quotient out of range")]
fn unsigned_complex_division_rejects_negative_integral_components() {
    let _ = Complex::new(5_u8, 0) / Complex::new(0, 1);
}

#[test]
#[allow(clippy::op_ref, reason = "qualify all public reference operators")]
fn signed_complex_products_allow_cancellation_of_out_of_range_terms() {
    let a = Complex::new(12_i8, 1);
    let b = Complex::new(11_i8, 6);
    let expected = Complex::new(126, 83);
    assert_eq!(a * b, expected);
    assert_eq!(&a * b, expected);
    assert_eq!(a * &b, expected);
    assert_eq!(&a * &b, expected);
    let mut assigned = a;
    assigned *= b;
    assert_eq!(assigned, expected);

    let scale = 1_i128 << 120;
    let a = Complex::new(12 * scale, scale);
    let b = Complex::new(11_i128, 6);
    let expected = Complex::new(126 * scale, 83 * scale);
    assert_eq!(a * b, expected);
    assert_eq!(-a * b, -expected);
}

#[test]
fn out_of_range_signed_complex_products_follow_primitive_overflow_checks() {
    let x = core::hint::black_box(100_i8);
    let scalar = std::panic::catch_unwind(|| x * 2).ok();
    let complex = std::panic::catch_unwind(|| Complex::new(x, 0) * Complex::new(2, 0))
        .ok()
        .map(|value| value.re);
    assert_eq!(complex, scalar);
}

#[test]
fn squared_magnitude_rounds_after_adding_both_squares() {
    let x = 5.0_f64 * 2.0_f64.powi(-540);
    let z = Complex::new(x, x);
    assert_eq!(z.norm_sqr().to_bits(), 1);
    assert_eq!(ComplexField::modulus_squared(z).to_bits(), 1);
    let x = 3.0_f32 * 2.0_f32.powi(-77);
    let z = Complex::new(x, x);
    assert_eq!(z.norm_sqr().to_bits(), 1);
    assert_eq!(ComplexField::modulus_squared(z).to_bits(), 1);
    let x = F16::from_f32(5.0 * 2.0_f32.powi(-15));
    assert_eq!(Complex::new(x, x).norm_sqr().to_bits(), 1);

    assert_eq!(Complex::new(3.0_f64, -4.0).norm_sqr(), 25.0);
    assert_eq!(Complex::new(-0.0_f64, -0.0).norm_sqr().to_bits(), 0);
    assert_eq!(Complex::new(f64::MAX, 1.0).norm_sqr(), f64::INFINITY);
    assert!(Complex::new(f64::NAN, 1.0).norm_sqr().is_nan());
}

#[test]
fn integral_axis_powers_keep_the_transverse_zero_sign() {
    for negative in [false, true] {
        let zero = if negative { -0.0_f64 } else { 0.0 };
        let positive_axis = Complex::new(2.0_f64, zero);
        let negative_axis = Complex::new(-2.0_f64, zero);
        for base in [positive_axis, negative_axis] {
            assert_eq!(base.powf(1.0).im.to_bits(), zero.to_bits());
            assert_eq!(
                ComplexField::powf(base, -1.0).im.to_bits(),
                (-zero).to_bits()
            );
            assert_eq!(base.powf(0.0).im.to_bits(), 0);
        }
        assert_eq!(positive_axis.powf(2.0).im.to_bits(), zero.to_bits());
        assert_eq!(negative_axis.powf(2.0).im.to_bits(), (-zero).to_bits());
        assert_eq!(negative_axis.powf(-2.0).im.to_bits(), zero.to_bits());
        assert_eq!(negative_axis.powf(3.0).arg().is_sign_negative(), negative);

        let imaginary_axis = Complex::new(zero, 2.0_f64);
        assert_eq!(imaginary_axis.powf(1.0).re.to_bits(), zero.to_bits());
        assert_eq!(imaginary_axis.powf(2.0).im.to_bits(), zero.to_bits());
    }
}

#[test]
#[allow(clippy::op_ref, reason = "qualify the public reference operators")]
fn i128_complex_division_keeps_wide_products_and_the_full_signed_range() {
    let a = Complex::new(1_i128 << 126, 0);
    let b = Complex::new(2_i128, 0);
    let expected = Complex::new(1_i128 << 125, 0);
    assert_eq!(a / b, expected);
    assert_eq!(&a / &b, expected);
    let mut assigned = a;
    assigned /= b;
    assert_eq!(assigned, expected);
    assert_eq!(a / expected, Complex::new(2, 0));
    assert_eq!(
        Complex::new(-7_i128, 2) / Complex::new(2, 1),
        Complex::new(-2, 2)
    );

    let min = Complex::new(i128::MIN, 0);
    assert_eq!(min / Complex::new(1, 0), min);
    assert_eq!(min / Complex::new(0, -1), Complex::new(0, i128::MIN));
    let extreme = Complex::new(i128::MIN, i128::MIN);
    assert_eq!(extreme / extreme, Complex::new(1, 0));
}

#[test]
#[should_panic(expected = "complex integer division by zero or quotient out of range")]
fn i128_complex_division_rejects_an_unrepresentable_final_component() {
    let _ = Complex::new(i128::MIN, 0) / Complex::new(-1_i128, 0);
}

#[test]
#[should_panic(expected = "complex integer division by zero or quotient out of range")]
fn i128_complex_division_rejects_a_zero_divisor() {
    let _ = Complex::new(1_i128, 2) / Complex::new(0_i128, 0);
}

#[test]
#[allow(clippy::op_ref, reason = "qualify the public reference operators")]
fn unsigned_complex_products_widen_before_cancellation() {
    let a = Complex::new(12_u8, 1);
    let b = Complex::new(22_u8, 11);
    let expected = Complex::new(253, 154);
    assert_eq!(a * b, expected);
    assert_eq!(&a * b, expected);
    assert_eq!(a * &b, expected);
    assert_eq!(&a * &b, expected);
    let mut assigned = a;
    assigned *= b;
    assert_eq!(assigned, expected);

    let scale = 1_u128 << 120;
    assert_eq!(
        Complex::new(12 * scale, scale) * Complex::new(22_u128, 11),
        Complex::new(253 * scale, 154 * scale)
    );

    let x = core::hint::black_box(12_u8);
    let scalar = std::panic::catch_unwind(|| x - 22).ok();
    let complex = std::panic::catch_unwind(|| Complex::new(x, 22) * Complex::new(1, 1))
        .ok()
        .map(|value| value.re);
    assert_eq!(complex, scalar);
}

#[test]
fn positive_complex_powers_keep_finite_components_when_another_overflows() {
    let mixed = Complex::new(2.0_f64.powi(600), 2.0_f64.powi(-200));
    let square = Complex::new(f64::INFINITY, 2.0_f64.powi(401));
    assert_eq!(mixed * mixed, square);
    assert_eq!(mixed.powi(2), square);

    let axis = Complex::new(2.0_f64.powi(600), 0.0);
    assert_eq!(axis.powi(4), Complex::new(f64::INFINITY, 0.0));
    let imaginary = Complex::new(0.0, 2.0_f64.powi(600));
    assert_eq!(imaginary.powi(3), Complex::new(0.0, f64::NEG_INFINITY));
    assert_eq!(axis.powi(i32::MAX), Complex::new(f64::INFINITY, 0.0));

    let widely_separated = Complex::new(2.0_f64.powi(530), f64::from_bits(1));
    assert_eq!(
        widely_separated.powi(3),
        Complex::new(f64::INFINITY, 3.0 * 2.0_f64.powi(-14))
    );
    assert_eq!(
        widely_separated.powi(4),
        Complex::new(f64::INFINITY, 2.0_f64.powi(518))
    );
    let mixed = Complex::new(2.0_f32.powi(80), 2.0_f32.powi(-30));
    assert_eq!(mixed.powi(2), Complex::new(f32::INFINITY, 2.0_f32.powi(51)));
    let capped = Complex::new(Bf4::from_f32(2.0), Bf4::from_f32(3.0));
    let fourth = capped.powi(4);
    assert_eq!(fourth.re.to_f32(), -3.0);
    assert_eq!(fourth.im.to_f32(), -3.0);
}

#[test]
fn reduced_complex_trig_retains_amplified_factors() {
    for re in [3.0_f64, -3.0] {
        for im in [1.5_f64, -1.5] {
            let z = Complex::new(Bf4::from_f64(re), Bf4::from_f64(im));
            let sine = z.sin();
            let cosine = z.cos();
            assert_eq!(sine.re.0, Bf4::from_f64(re.sin() * im.cosh()).0);
            assert_eq!(sine.im.0, Bf4::from_f64(re.cos() * im.sinh()).0);
            assert_eq!(cosine.re.0, Bf4::from_f64(re.cos() * im.cosh()).0);
            assert_eq!(cosine.im.0, Bf4::from_f64(-re.sin() * im.sinh()).0);
        }
    }
    let zero = Bf4::from_f64(-0.0);
    assert_eq!(Complex::new(zero, Bf4::from_f64(1.5)).sin().re.0, zero.0);
}

#[test]
fn complex_extrema_ignore_nan_pairs_consistently_in_reductions() {
    let lo = Complex::new(1.0_f64, 0.0);
    let hi = Complex::new(10.0_f64, 0.0);
    for nan in [Complex::new(f64::NAN, 0.0), Complex::new(100.0, f64::NAN)] {
        assert_eq!(hi.max_scalar(nan).max_scalar(lo), hi);
        assert_eq!(hi.max_scalar(nan.max_scalar(lo)), hi);
        assert_eq!(lo.min_scalar(nan).min_scalar(hi), lo);
        assert_eq!(lo.min_scalar(nan.min_scalar(hi)), lo);
    }
    let left_nan = Complex::new(f64::from_bits(0x7ff8_0000_0000_0001), -0.0);
    let right_nan = Complex::new(0.0, f64::NAN);
    assert_eq!(
        left_nan.min_scalar(right_nan).re.to_bits(),
        left_nan.re.to_bits()
    );
    assert_eq!(
        left_nan.max_scalar(right_nan).re.to_bits(),
        left_nan.re.to_bits()
    );
}
