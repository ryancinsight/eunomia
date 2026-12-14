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

#[test]
fn approximate_assertions_accept_direct_slice_operands() {
    let left = [1.0_f64, 2.0];
    let right = [3.0_f64, 1.0, 2.0];
    eunomia::assert_relative_eq!(left[..], right[1..]);
    eunomia::assert_abs_diff_eq!(left[..], right[1..]);
}

#[test]
#[should_panic(expected = "left: [1.0]\n right: [2.0]\n epsilon: 0.25\n max_relative: 0.0")]
fn slice_mismatch_reports_values_and_tolerances() {
    let left = [1.0_f64];
    let right = [2.0_f64];
    eunomia::assert_abs_diff_eq!(left[..], right[..], epsilon = 0.25);
}

#[test]
fn absolute_comparisons_accept_eunomia_tolerance_types() {
    use eunomia::{AbsoluteTolerance, F16};

    #[derive(Debug)]
    struct Reading(f64);

    impl RelativeEq for Reading {
        type Epsilon = F16;

        fn default_epsilon() -> F16 {
            F16::ONE
        }

        fn default_max_relative() -> F16 {
            F16::ONE
        }

        fn relative_eq(&self, rhs: &Self, epsilon: F16, max_relative: F16) -> bool {
            self.0.relative_eq(
                &rhs.0,
                f64::from(epsilon.to_f32()),
                f64::from(max_relative.to_f32()),
            )
        }
    }

    let (left, right) = (Reading(10.0), Reading(11.0));
    assert_eq!(<F16 as AbsoluteTolerance>::ZERO_TOLERANCE.to_bits(), 0);
    eunomia::assert_abs_diff_eq!(left, right);
    assert!(eunomia::abs_diff_eq!(left, right, epsilon = F16::ONE));
    assert!(!eunomia::abs_diff_eq!(left, right, epsilon = F16::ZERO));
}
