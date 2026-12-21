//! Contract for [`RealElement::fused_product_sum`] and
//! [`RealElement::fused_product_difference`]: one rounding of the exact sum.
//!
//! The oracle is independent of the kernel: integer-valued binary64 inputs
//! are summed exactly in `i128`, then the exact value is rounded once by
//! converting the integer (a single correctly rounded conversion).

use eunomia::{RealElement, F32, F64};

/// Exact `a·b ± c·d + e` for integer-valued binary64 inputs below 2^53.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn oracle(left: [f64; 2], right: [f64; 2], addend: f64, subtract: bool) -> f64 {
    let int = |value: f64| value as i128;
    let second = int(left[1]) * int(right[1]);
    let exact =
        int(left[0]) * int(right[0]) + if subtract { -second } else { second } + int(addend);
    exact as f64
}

/// Deterministic integer-valued operands spanning the full 53-bit significand.
fn operands(count: usize) -> impl Iterator<Item = ([f64; 2], [f64; 2], f64)> {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        #[allow(clippy::cast_precision_loss)]
        let magnitude = (state >> 11) as f64;
        if state & 1 == 0 {
            magnitude
        } else {
            -magnitude
        }
    };
    (0..count).map(move |_| ([next(), next()], [next(), next()], next()))
}

#[test]
fn binary64_matches_exact_integer_oracle() {
    for (left, right, addend) in operands(20_000) {
        assert_eq!(
            f64::fused_product_sum(left, right, addend).to_bits(),
            oracle(left, right, addend, false).to_bits(),
            "{left:?} {right:?} {addend}"
        );
        assert_eq!(
            f64::fused_product_difference(left, right, addend).to_bits(),
            oracle(left, right, addend, true).to_bits(),
            "{left:?} {right:?} {addend}"
        );
    }
}

#[test]
fn nearly_cancelling_products_keep_residual_and_sign() {
    // (2^52 + 1)·(2^52 - 1) - (2^52)·(2^52) = -1; the first product rounds alone.
    let p = 4_503_599_627_370_496.0_f64;
    assert_eq!(
        f64::fused_product_difference([p + 1.0, p], [p - 1.0, p], 0.0),
        -1.0
    );
    assert_eq!(
        f64::fused_product_difference([p, p + 1.0], [p, p - 1.0], 0.0),
        1.0
    );
    // Type-7 weights: l/4 + 3u/4 for opposite-sign endpoints near cancellation
    // (tyche #224). Exact value -0.75·2⁻⁵², representable.
    let lower = -f64::from_bits(0x4008_0000_0000_0003);
    let upper = f64::from_bits(0x3FF0_0000_0000_0001);
    let quarter = f64::fused_product_sum([lower, upper], [0.25, 0.75], 0.0);
    assert_eq!(quarter, -0.75 * f64::EPSILON);
}

#[test]
fn intermediate_overflow_does_not_leak_into_representable_sum() {
    let m = f64::MAX;
    assert_eq!(f64::fused_product_difference([m, m], [2.0, 2.0], 1.0), 1.0);
    assert_eq!(f64::fused_product_sum([m, -m], [2.0, 2.0], -1.0), -1.0);
    // A product below the subnormal range survives when the sum is normal.
    let tiny = f64::from_bits(1);
    assert_eq!(f64::fused_product_sum([tiny, 1.0], [0.5, 0.0], 0.0), 0.0);
}

#[test]
fn exact_zero_follows_ieee_signed_zero_rule() {
    assert!(f64::fused_product_sum([0.0, 0.0], [1.0, 1.0], 0.0).is_sign_positive());
    assert!(f64::fused_product_sum([-0.0, -0.0], [1.0, 1.0], -0.0).is_sign_negative());
    assert!(f64::fused_product_difference([1.0, 1.0], [1.0, 1.0], 0.0).is_sign_positive());
}

#[test]
fn binary32_and_wrappers_round_once() {
    for (left, right, addend) in operands(5_000) {
        // Narrow to 24-bit integers so the f32 inputs are exact.
        #[allow(clippy::cast_possible_truncation)]
        let narrow = |value: f64| (value / 2_097_152.0).trunc() as f32;
        let l = [narrow(left[0]), narrow(left[1])];
        let r = [narrow(right[0]), narrow(right[1])];
        let a = narrow(addend);
        let wide = |x: [f32; 2]| [f64::from(x[0]), f64::from(x[1])];
        #[allow(clippy::cast_possible_truncation)]
        let expected = oracle(wide(l), wide(r), f64::from(a), false) as f32;
        let native = f32::fused_product_sum(l, r, a);
        assert_eq!(native.to_bits(), expected.to_bits());
        let wrapped =
            F32::fused_product_sum([F32(l[0]), F32(l[1])], [F32(r[0]), F32(r[1])], F32(a));
        assert_eq!(wrapped.0.to_bits(), native.to_bits());
    }
    let (left, right) = ([3.0, -1.5], [0.25, 0.5]);
    assert_eq!(
        F64::fused_product_sum(
            [F64(left[0]), F64(left[1])],
            [F64(right[0]), F64(right[1])],
            F64(1.0)
        )
        .0,
        f64::fused_product_sum(left, right, 1.0)
    );
}

#[test]
fn integers_use_wrapping_multiply_add() {
    assert_eq!(i32::fused_product_sum([3, 4], [5, 6], 7), 3 * 5 + 4 * 6 + 7);
    assert_eq!(
        u8::fused_product_difference([2, 3], [1, 1], 0),
        2_u8.wrapping_sub(3)
    );
}
