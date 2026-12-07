use eunomia::Complex;

#[test]
fn binary64_normal_results_across_scales() {
    for k in [600, -600, 0] {
        let s = 2.0_f64.powi(k);
        let z = Complex::new(s, s);
        let quotient = z.div_scaled(z);
        let inverse = Complex::new(1.0, 0.0).div_scaled(z);
        let half_recip = 2.0_f64.powi(-k - 1);
        eprintln!("f64 k={k}: z/z={quotient:?}, 1/z={inverse:?}");
        assert_eq!(quotient, Complex::new(1.0, 0.0));
        assert_eq!(inverse, Complex::new(half_recip, -half_recip));
    }
    let a = Complex::new(f64::MAX, f64::MAX);
    eprintln!(
        "f64 MAX numerator: {:?}",
        a.div_scaled(Complex::new(1.0, 1.0))
    );
    assert_eq!(
        a.div_scaled(Complex::new(1.0, 1.0)),
        Complex::new(f64::MAX, 0.0)
    );
}

#[test]
fn binary32_normal_results_across_scales() {
    let mut all_correct = true;
    for k in [90, -90, 0] {
        let s = 2.0_f32.powi(k);
        let z = Complex::new(s, s);
        let quotient = z.div_scaled(z);
        let inverse = Complex::new(1.0, 0.0).div_scaled(z);
        let expected = Complex::new(2.0_f32.powi(-k - 1), -2.0_f32.powi(-k - 1));
        eprintln!("f32 k={k}: z/z={quotient:?}, 1/z={inverse:?}, expected reciprocal={expected:?}");
        all_correct &= quotient == Complex::new(1.0, 0.0) && inverse == expected;
    }
    assert!(all_correct);
}

#[test]
fn mixed_component_range_retains_subnormal_outputs() {
    let x = Complex::new(2.0_f64.powi(900), 2.0_f64.powi(-900));
    assert_eq!(x.div_scaled(Complex::new(1.0, 0.0)), x);
    let z = Complex::new(2.0_f64.powi(-1022), 0.0);
    let q = z.div_scaled(Complex::new(2.0_f64.powi(52), 2.0_f64.powi(52)));
    assert_eq!(q.re.to_bits(), 0); // real is exactly half a smallest subnormal.
    assert_eq!(q.im.to_bits(), 1 << 63);
    let z = Complex::new(2.0_f64.powi(-1021), 0.0);
    let q = z.div_scaled(Complex::new(2.0_f64.powi(52), 2.0_f64.powi(52)));
    assert_eq!(q.re.to_bits(), 1);
    assert_eq!(q.im.to_bits(), (1 << 63) | 1);
}

#[test]
fn zero_and_nonfinite_fallback_matches_current_operator() {
    let z = Complex::new(1.0_f64, 1.0);
    for rhs in [
        Complex::new(0.0, 0.0),
        Complex::new(f64::INFINITY, 0.0),
        Complex::new(0.0, f64::NAN),
    ] {
        let old = z / rhs;
        let new = z.div_scaled(rhs);
        assert_eq!(
            (new.re.is_nan(), new.im.is_nan()),
            (old.re.is_nan(), old.im.is_nan())
        );
    }
}

#[test]
fn mixed_sign_nonzero_quotient() {
    // (-1 + 2i)(1 - 2i) = 3 + 4i.
    let z = Complex::new(3.0_f64, 4.0);
    assert_eq!(
        z.div_scaled(Complex::new(1.0, -2.0)),
        Complex::new(-1.0, 2.0)
    );
}
