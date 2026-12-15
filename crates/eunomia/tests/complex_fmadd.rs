use eunomia::{Bf16, Bf4, Bf8, Complex, NumericElement, F16, F32, F4, F64, F8};

macro_rules! assert_native_underflow {
    ($float:ty) => {{
        let tiny = <$float>::from_bits(1);
        let a = Complex::new(tiny, tiny);
        let b = Complex::new(0.5, 0.5);
        // Both imaginary products are half of the minimum subnormal.
        let q = a.scalar_fmadd(b, Complex::new(0.0, 0.0));
        assert_eq!([q.re.to_bits(), q.im.to_bits()], [0, 1]);

        // A negative nonzero result at the zero midpoint rounds to -0.
        let q =
            Complex::new(-tiny, 0.0).scalar_fmadd(Complex::new(0.5, 0.0), Complex::new(0.0, 0.0));
        assert_eq!(q.re.to_bits(), (-0.0 as $float).to_bits());
    }};
}

#[test]
fn native_complex_fmadd_rounds_joint_underflow_once() {
    assert_native_underflow!(f32);
    assert_native_underflow!(f64);
}

macro_rules! assert_native_midpoint {
    ($float:ty) => {{
        let tiny = <$float>::from_bits(1);
        let half_ulp = <$float>::EPSILON * 0.5;
        let one_bits = (1.0 as $float).to_bits();
        for (term, expected) in [(-tiny, one_bits), (0.0, one_bits), (tiny, one_bits + 1)] {
            // The second real product puts 1 + half_ulp on either side of its tie.
            let q = Complex::new(1.0, -term)
                .scalar_fmadd(Complex::new(1.0, 1.0), Complex::new(half_ulp, 0.0));
            assert_eq!(q.re.to_bits(), expected);
        }

        // Exact cancellation of two overflowing products leaves the addend.
        let q = Complex::new(<$float>::MAX, <$float>::MAX)
            .scalar_fmadd(Complex::new(2.0, 2.0), Complex::new(tiny, 0.0));
        assert_eq!(
            [q.re.to_bits(), q.im.to_bits()],
            [1, <$float>::INFINITY.to_bits()]
        );

        // Two same-sign products can overflow their partial sum and still
        // leave a finite result after adding the third term.
        let q = Complex::new(<$float>::MAX, -<$float>::MAX)
            .scalar_fmadd(Complex::new(1.0, 1.0), Complex::new(-<$float>::MAX, 0.0));
        assert_eq!(q.re.to_bits(), <$float>::MAX.to_bits());
    }};
}

#[test]
fn native_complex_fmadd_preserves_midpoint_side_and_overflow_cancellation() {
    assert_native_midpoint!(f32);
    assert_native_midpoint!(f64);
}

#[test]
fn wrapped_native_components_use_the_same_rounding() {
    let q = Complex::new(F32(f32::from_bits(1)), F32(f32::from_bits(1))).scalar_fmadd(
        Complex::new(F32(0.5), F32(0.5)),
        Complex::new(F32(0.0), F32(0.0)),
    );
    assert_eq!([q.re.0.to_bits(), q.im.0.to_bits()], [0, 1]);

    let q = Complex::new(F64(f64::from_bits(1)), F64(f64::from_bits(1))).scalar_fmadd(
        Complex::new(F64(0.5), F64(0.5)),
        Complex::new(F64(0.0), F64(0.0)),
    );
    assert_eq!([q.re.0.to_bits(), q.im.0.to_bits()], [0, 1]);
}

macro_rules! assert_reduced_underflow {
    ($float:ident, $half:expr) => {{
        let q = Complex::new($float(1), $float(1)).scalar_fmadd(
            Complex::new($float($half), $float($half)),
            Complex::new($float(0), $float(0)),
        );
        assert_eq!([q.re.0, q.im.0], [0, 1]);
    }};
}

#[test]
fn reduced_complex_fmadd_rounds_directly_to_the_component_format() {
    assert_reduced_underflow!(F16, 0x3800);
    assert_reduced_underflow!(Bf16, 0x3f00);
    assert_reduced_underflow!(Bf8, 0x38);
    assert_reduced_underflow!(Bf4, 0x01);
    assert_reduced_underflow!(F8, 0x30);
    assert_reduced_underflow!(F4, 0x02);

    // 1.5 * (1 + 2^-7) is a Bf16 midpoint. The second product
    // subtracts a minimum subnormal, so choose the lower neighbor.
    let q = Complex::new(Bf16(0x3fc0), Bf16(1)).scalar_fmadd(
        Complex::new(Bf16(0x3f81), Bf16(0x3f80)),
        Complex::new(Bf16(0), Bf16(0)),
    );
    assert_eq!(q.re.0, 0x3fc1);

    // With F4's one-bit significand, 3 ties between 2 and 4. The upper
    // endpoint is even on the lower endpoint's grid.
    let q = Complex::new(F4(3), F4(0))
        .scalar_fmadd(Complex::new(F4(4), F4(0)), Complex::new(F4(3), F4(0)));
    assert_eq!(q.re.0, 5);
}

#[test]
fn complex_fmadd_applies_special_values_per_component() {
    let q = Complex::new(f64::INFINITY, f64::INFINITY)
        .scalar_fmadd(Complex::new(1.0, 1.0), Complex::new(0.0, 0.0));
    assert!(q.re.is_nan());
    assert_eq!(q.im, f64::INFINITY);

    // Finite-only F8 keeps the exact cancellation in re and saturates im.
    let max = F8(0x77);
    let q = Complex::new(max, max)
        .scalar_fmadd(Complex::new(F8(0x40), F8(0x40)), Complex::new(F8(1), F8(0)));
    assert_eq!([q.re.0, q.im.0], [1, max.0]);
}

#[test]
fn complex_fmadd_preserves_a_small_factor_through_overflow_cancellation() {
    // The second factor in each real product pair underflowed during
    // normalization in the earlier implementation.
    let a = Complex::new(2.0_f32.powi(127), 3.0 * 2.0_f32.powi(-25));
    let b = Complex::new(2.0, a.re);
    assert_eq!(a.scalar_fmadd(b, Complex::ZERO).re, f32::MAX);
    let q = a.scalar_fmadd(b, Complex::new(-f32::MAX, 0.0));
    assert_eq!(q.re, 2.0_f32.powi(102));

    let a = Complex::new(2.0_f64.powi(1023), 3.0 * 2.0_f64.powi(-54));
    let b = Complex::new(2.0, a.re);
    assert_eq!(a.scalar_fmadd(b, Complex::ZERO).re, f64::MAX);
    let q = a.scalar_fmadd(b, Complex::new(-f64::MAX, 0.0));
    assert_eq!(q.re, 2.0_f64.powi(969));
}

/// #349: the correctly rounded product takes a certified error-free path and
/// falls back to the exact kernel near a midpoint. Each expected value is
/// derived by hand from the exact products.
#[test]
fn native_product_fast_path_keeps_single_rounding_and_zero_signs() {
    let epsilon = f64::EPSILON;

    // (1 + 2⁻⁵²)² - 1.5·2⁻⁵² = 1 + 2⁻⁵³ + 2⁻¹⁰⁴, just above the midpoint
    // between 1 and 1 + 2⁻⁵²: the product residual decides the rounding.
    // Rounding the first product first lands on the tie and returns 1.
    let a = Complex::new(1.0 + epsilon, 1.5 * epsilon);
    let b = Complex::new(1.0 + epsilon, 1.0);
    assert_eq!(a.mul_correctly_rounded(b).re, 1.0 + epsilon);
    // The ordinary formula rounds the first product to the tie and returns 1.
    assert_eq!((a * b).re, 1.0);

    // Products sixty binades apart: re = 1 - 2⁻¹²⁰ rounds to 1, im = 2⁻⁵⁹.
    let tiny = 2.0_f64.powi(-60);
    let q = Complex::new(1.0, tiny).mul_correctly_rounded(Complex::new(1.0, tiny));
    assert_eq!([q.re, q.im], [1.0, 2.0 * tiny]);

    // z·conj(z): the imaginary products cancel exactly to +0.
    let q = Complex::new(3.0_f64, 4.0).mul_correctly_rounded(Complex::new(3.0, -4.0));
    assert_eq!([q.re.to_bits(), q.im.to_bits()], [25.0_f64.to_bits(), 0]);
    let q = Complex::new(3.0_f32, -4.0).mul_correctly_rounded(Complex::new(3.0, 4.0));
    assert_eq!([q.re.to_bits(), q.im.to_bits()], [25.0_f32.to_bits(), 0]);

    // Signed-zero products: re = (-0) - (-0) = +0, im = (-0) + (-0) = -0.
    let q = Complex::new(-0.0_f64, -0.0).mul_correctly_rounded(Complex::new(1.0, 0.0));
    assert_eq!([q.re.to_bits(), q.im.to_bits()], [0, (-0.0_f64).to_bits()]);
    let q =
        Complex::new(F64(-0.0), F64(-0.0)).mul_correctly_rounded(Complex::new(F64(1.0), F64(0.0)));
    assert_eq!(
        [q.re.0.to_bits(), q.im.0.to_bits()],
        [0, (-0.0_f64).to_bits()]
    );
}
