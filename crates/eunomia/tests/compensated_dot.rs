//! `RealField::compensated_dot`: the double word and its bound.

use eunomia::{RealElement, RealField, F32, F64};

/// `|x - value - tail| ≤ bound`, through the exact dot of the extended rows.
fn holds<T: RealField + RealElement>(left: &[T], right: &[T]) -> bool {
    let dot = T::compensated_dot(left, right);
    let mut extended_left = left.to_vec();
    let mut extended_right = right.to_vec();
    extended_left.extend([dot.value, dot.tail]);
    extended_right.extend([-T::ONE, -T::ONE]);
    T::fused_dot(&extended_left, &extended_right).abs() <= dot.bound
}

#[test]
fn well_conditioned_rows_carry_their_error_in_the_tail() {
    let e = f64::EPSILON;
    let dot = f64::compensated_dot(&[1.0 + e, 1.0], &[1.0 - e, 1.0]);
    assert_eq!((dot.value, dot.tail), (2.0, -(2.0f64).powi(-104)));
    assert!(dot.bound < (2.0f64).powi(-90));
    let dot = F64::compensated_dot(&[F64(1.0 + e), F64(1.0)], &[F64(1.0 - e), F64(1.0)]);
    assert_eq!((dot.value, dot.tail), (F64(2.0), F64(-(2.0f64).powi(-104))));
    // f32 products are exact in f64: (1 + ε)(1 - ε) = 1 - 2^-46.
    let e = f32::EPSILON;
    let dot = f32::compensated_dot(&[1.0 + e, 1.0], &[1.0 - e, 1.0]);
    assert_eq!((dot.value, dot.tail), (2.0, -(2.0f32).powi(-46)));
    // The f64 sum's bound, about 2^-48 relative: a 48-bit double word.
    assert!(dot.bound < (2.0f32).powi(-44));
    let dot = F32::compensated_dot(&[F32(1.0 + e), F32(1.0)], &[F32(1.0 - e), F32(1.0)]);
    assert_eq!(dot.value, F32(2.0));
}

#[test]
fn the_bound_holds_under_cancellation_and_range() {
    let big = 2.0_f64.powi(53);
    let rows: [(&[f64], &[f64]); 6] = [
        (&[big, 1.0, -big], &[1.0, 1.0, 1.0]),
        (&[big, 1.0, 1.0, -big], &[1.0, 1.0, 2.0f64.powi(-60), 1.0]),
        // Products that overflow alone: the exact path.
        (&[f64::MAX, -f64::MAX, 0.5], &[2.0, 2.0, 3.0]),
        (&[1e300, 1e-300, -1e300], &[1e8, 1.0, 1e8]),
        (
            &[2.0f64.powi(-600), 3.0],
            &[2.0f64.powi(-500), 2.0f64.powi(-1070)],
        ),
        (&[0.1, 0.2, 0.3, -0.6], &[0.7, 0.11, 0.13, 0.17]),
    ];
    for (left, right) in rows {
        assert!(holds(left, right), "{left:?}·{right:?}");
    }
    let dot = f64::compensated_dot(&[f64::MAX, -f64::MAX, 0.5], &[2.0, 2.0, 3.0]);
    assert_eq!((dot.value, dot.tail), (1.5, 0.0));
    let rows32: [(&[f32], &[f32]); 3] = [
        (&[16_777_216.0, 1.0, -16_777_216.0], &[1.0, 1.0, 1.0]),
        (&[f32::MAX, -f32::MAX, 0.5], &[2.0, 2.0, 3.0]),
        (&[0.1, 0.2, 0.3, -0.6], &[0.7, 0.11, 0.13, 0.17]),
    ];
    for (left, right) in rows32 {
        assert!(holds(left, right), "{left:?}·{right:?}");
    }
}

#[test]
fn the_tail_of_an_exact_fallback_is_the_rounded_remainder() {
    // A product of 2^1023 is beyond the kernel's range. The exact sum
    // 2^1023 + 2^969 + 1 rounds to 2^1023, and the remainder 2^969 + 1 to
    // 2^969.
    let left = [2.0f64.powi(1000), 2.0f64.powi(969), 1.0];
    let right = [2.0f64.powi(23), 1.0, 1.0];
    let dot = f64::compensated_dot(&left, &right);
    assert_eq!((dot.value, dot.tail), (2.0f64.powi(1023), 2.0f64.powi(969)));
    assert!(holds(&left, &right));
}

#[test]
fn special_values_and_empty_rows() {
    let dot = f64::compensated_dot(&[f64::INFINITY], &[1.0]);
    assert_eq!(
        (dot.value, dot.tail, dot.bound),
        (f64::INFINITY, 0.0, f64::INFINITY)
    );
    let dot = f64::compensated_dot(&[f64::NAN], &[1.0]);
    assert!(dot.value.is_nan() && dot.bound == f64::INFINITY);
    let dot = f32::compensated_dot(&[f32::MAX, f32::MAX], &[2.0, 2.0]);
    assert_eq!((dot.value, dot.bound), (f32::INFINITY, f32::INFINITY));
    let dot = f64::compensated_dot(&[], &[]);
    assert_eq!((dot.value, dot.tail, dot.bound), (0.0, 0.0, 0.0));
}

#[test]
#[should_panic(expected = "equal lengths")]
fn unequal_lengths_panic() {
    let _ = f64::compensated_dot(&[1.0], &[1.0, 2.0]);
}

#[test]
fn a_caller_can_certify_the_rounding() {
    // 1 + 2^-53 + 2^-80 rounds up to 1 + 2^-52, which plain sums miss.
    let left = [1.0, 2.0f64.powi(-53), 2.0f64.powi(-80)];
    let right = [1.0, 1.0, 1.0];
    let dot = f64::compensated_dot(&left, &right);
    let gap = (dot.value - dot.value.next_down()).min(dot.value.next_up() - dot.value);
    let certified = dot.tail.abs() + dot.bound < gap / 2.0;
    let rounded = if certified {
        dot.value
    } else {
        f64::fused_dot(&left, &right)
    };
    assert_eq!(rounded, 1.0 + f64::EPSILON);
}

#[test]
fn the_fallback_bound_covers_a_remainder_rounded_by_half_an_ulp() {
    // The 2^1023 product sends the row to the exact path; the remainder
    // 1 + 2^-53 + 2^-80 rounds to 1 + 2^-52, an error just under half an ulp.
    let left = [2.0f64.powi(1000), 1.0, 2.0f64.powi(-53), 2.0f64.powi(-80)];
    let right = [2.0f64.powi(23), 1.0, 1.0, 1.0];
    let dot = f64::compensated_dot(&left, &right);
    assert_eq!(
        (dot.value, dot.tail),
        (2.0f64.powi(1023), 1.0 + f64::EPSILON)
    );
    assert!(holds(&left, &right));
}

#[test]
fn an_f32_bound_beyond_range_takes_the_exact_path() {
    // Terms of ±2^254 cancel to 1: the f64 sum is exact but its bound is not
    // an f32, so the exact path answers with a tight bound.
    let big = 2.0f32.powi(127);
    let dot = f32::compensated_dot(&[big, -big, 1.0], &[big, big, 1.0]);
    assert_eq!((dot.value, dot.tail), (1.0, 0.0));
    assert!(dot.bound.is_finite() && dot.bound < f32::EPSILON);
}

#[test]
fn exact_zeros_keep_the_ieee_sign() {
    let dot = f64::compensated_dot(&[-0.0, -0.0], &[1.0, 2.0]);
    assert_eq!(dot.value.to_bits(), (-0.0f64).to_bits());
    let dot = f64::compensated_dot(&[1.0, -1.0], &[1.0, 1.0]);
    assert_eq!(dot.value.to_bits(), 0.0f64.to_bits());
    // An exact zero whose lane sum is not zero: (1 + t)(1 - t) - 1 + t² = 0
    // with t = 2^-30 leaves 2^-60 in the lanes and -2^-60 in the tail.
    let t = 2.0f64.powi(-30);
    let (left, right) = ([1.0 + t, -1.0, t], [1.0 - t, 1.0, t]);
    let dot = f64::compensated_dot(&left, &right);
    assert_eq!(dot.value.to_bits(), 0.0f64.to_bits());
    assert!(holds(&left, &right));
    let dot = f32::compensated_dot(&[-0.0, -0.0], &[1.0, 2.0]);
    assert_eq!(dot.value.to_bits(), (-0.0f32).to_bits());
}
