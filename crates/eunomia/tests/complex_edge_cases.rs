#[path = "complex_edge_cases/integer_arithmetic.rs"]
mod integer_arithmetic;

use core::cmp::Ordering;
use core::ops::Neg;

use eunomia::{
    Bf16, Bf4, Bf8, Complex, ComplexField, FloatElement, NumericElement, RealElement, F16, F32, F4,
    F64, F8,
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
fn complex_operator_evaluates_the_ordinary_formula() {
    // `*` rounds each real product, as `num_complex` and the FFT libraries
    // do: half the smallest subnormal rounds to zero in both components, and
    // the overflowing real products leave `inf - inf`.
    let s = f64::from_bits(1);
    let a = Complex::new(s, s);
    let b = Complex::new(0.5, 0.5);
    let expected = Complex::new(0.0, 0.0);
    assert_eq!(a * b, expected);
    assert_eq!(&a * &b, expected);
    assert_eq!(a * &b, expected);
    assert_eq!(&a * b, expected);
    let mut assigned = a;
    assigned *= b;
    assert_eq!(assigned, expected);

    let x = 2.0_f64.powi(600);
    let huge = Complex::new(x, x) * Complex::new(x, x);
    assert!(huge.re.is_nan());
    assert_eq!(huge.im, f64::INFINITY);

    // Reduced formats take the same formula.
    let tiny = Complex::new(F16::from_bits(1), F16::from_bits(1))
        * Complex::new(F16::from_f32(0.5), F16::from_f32(0.5));
    assert_eq!(tiny, Complex::new(F16::ZERO, F16::ZERO));
    assert_eq!(
        Complex::new(F16::from_f32(2.0), F16::from_f32(3.0))
            * Complex::new(F16::from_f32(4.0), F16::from_f32(-1.0)),
        Complex::new(F16::from_f32(11.0), F16::from_f32(10.0))
    );
}

#[test]
fn correctly_rounded_products_keep_representable_components() {
    let s = f64::from_bits(1);
    let a = Complex::new(s, s);
    let b = Complex::new(0.5, 0.5);
    assert_eq!(a.mul_correctly_rounded(b), Complex::new(0.0, s));

    let x = 2.0_f64.powi(600);
    let huge = Complex::new(x, x);
    assert_eq!(
        huge.mul_correctly_rounded(huge),
        Complex::new(0.0, f64::INFINITY)
    );

    let s = f32::from_bits(1);
    assert_eq!(
        Complex::new(s, s).mul_correctly_rounded(Complex::new(0.5, 0.5)),
        Complex::new(0.0, s)
    );
    assert_eq!(
        Complex::new(F16::from_bits(1), F16::from_bits(1))
            .mul_correctly_rounded(Complex::new(F16::from_f32(0.5), F16::from_f32(0.5))),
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
    let (left, right) = (Complex::new(1.0 + d, 1.0), Complex::new(1.0 - d, 1.0));
    assert_eq!(left.mul_correctly_rounded(right).re, -2.0_f64.powi(-54));
    // The ordinary formula rounds `1 - 2⁻⁵⁴` to 1 and loses the whole result.
    assert_eq!((left * right).re, 0.0);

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
