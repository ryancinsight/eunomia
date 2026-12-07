use eunomia::RelativeEq;

#[test]
fn relative_threshold_handles_finite_extremes() {
    assert!(!f32::MAX.relative_eq(&-f32::MAX, 0.0, 1.5));
    assert!(!f64::MAX.relative_eq(&-f64::MAX, 0.0, 1.5));
    assert!(f64::MAX.relative_eq(&-f64::MAX, 0.0, 2.0));
    assert!(!f32::from_bits(1).relative_eq(&0.0, 0.0, 0.75));
    assert!(!f64::from_bits(1).relative_eq(&0.0, 0.0, 0.75));
    assert!(f64::from_bits(1).relative_eq(&0.0, 0.0, 1.0));
}

#[test]
fn exact_threshold_retains_an_operand_below_the_other_ulp() {
    let tiny = f64::from_bits(1);
    for x in [1.0, f64::MAX] {
        assert!(!x.relative_eq(&-tiny, x, 1.0));
        assert!(x.relative_eq(&tiny, 0.0, 1.0));
        assert!(!(-tiny).relative_eq(&x, x, 1.0));
    }
}

#[test]
fn absolute_relative_and_special_value_controls() {
    assert!(8.0_f64.relative_eq(&7.0, 1.0, 0.0));
    assert!(8.0_f64.relative_eq(&7.0, 0.0, 0.125));
    assert!(!8.0_f64.relative_eq(&7.0, 0.0, 0.125_f64.next_down()));
    assert!(f64::INFINITY.relative_eq(&f64::INFINITY, 0.0, 0.0));
    assert!(!f64::INFINITY.relative_eq(&f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY));
    assert!(!f64::NAN.relative_eq(&1.0, f64::INFINITY, f64::INFINITY));
    assert!(1.0_f64.relative_eq(&2.0, f64::NAN, f64::INFINITY));
    assert!(!1.0_f64.relative_eq(&2.0, f64::NAN, -1.0));
    assert!(1.0_f64.relative_eq(&2.0, f64::INFINITY, f64::NAN));
}

#[test]
fn aggregate_cannot_hide_failing_component() {
    let a = [1.0_f64, f64::MAX];
    let b = [1.0, -f64::MAX];
    assert!(!a.relative_eq(&b, 0.0, 1.5));
    assert!(!a[..].relative_eq(&b[..], 0.0, 1.5));
}
