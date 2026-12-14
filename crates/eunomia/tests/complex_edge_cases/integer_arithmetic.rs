use core::ops::Neg;

use eunomia::{Complex, NumericElement, RealElement, I16, I32, I8};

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
#[allow(
    clippy::op_ref,
    reason = "exercise the public reference operator implementations"
)]
fn integer_quotient_uses_widened_components_for_ordinary_operators() {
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
}

#[test]
#[should_panic(expected = "complex integer division by zero or quotient out of range")]
fn wrapping_integer_complex_division_rejects_zero() {
    // #283: the wrapping components panic on a zero divisor like their scalar
    // `/`, instead of fabricating a zero quotient.
    let _ = Complex::new(I8(8), I8(3)) / Complex::ZERO;
}

#[test]
fn wrapping_integer_complex_checked_division_by_zero_is_none() {
    assert_eq!(
        Complex::new(I32(5), I32(1)).checked_div(Complex::ZERO),
        None
    );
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
