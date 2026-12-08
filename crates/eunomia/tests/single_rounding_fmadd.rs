//! Single-rounding `scalar_fmadd` for the narrow formats: every case pins the
//! correctly rounded `a * b + c` against an exact integer or rational oracle,
//! including the double-rounding witnesses where an `f32` intermediate fused
//! multiply-add followed by narrowing rounds the wrong way.

use eunomia::{Bf16, Bf4, Bf8, NumericElement, F16, F32, F4, F64, F8};

#[test]
fn f16_fmadd_rounds_once() {
    // The exact result 1.5014647841453552 is below the midpoint 1.50146484375:
    // the `f32` intermediate lands on the tie and rounds to even (0x3e02).
    let witness = NumericElement::scalar_fmadd(F16(0x3e00), F16(0x3c01), F16(0x8001));
    assert_eq!(witness.to_bits(), 0x3e01);
    // Exact ties round to even in both directions.
    assert_eq!(
        NumericElement::scalar_fmadd(F16(0x3c00), F16(0x3c00), F16(0x1000)).to_bits(),
        0x3c00
    );
    assert_eq!(
        NumericElement::scalar_fmadd(F16(0x3c00), F16(0x3c00), F16(0x8c00)).to_bits(),
        0x3c00
    );
    // Subnormal inputs stay exact; a product below the least subnormal is zero.
    assert_eq!(
        NumericElement::scalar_fmadd(F16(1), F16(0x3c00), F16(0)).to_bits(),
        1
    );
    assert_eq!(
        NumericElement::scalar_fmadd(F16(1), F16(1), F16(0)).to_bits(),
        0
    );
    // Cancellation is exact, with the IEEE zero sign.
    assert_eq!(
        NumericElement::scalar_fmadd(F16(0x4000), F16(0x4040), F16(0xc440)).to_bits(),
        0
    );
    assert_eq!(
        NumericElement::scalar_fmadd(F16(0x8000), F16(0x3c00), F16(0x8000)).to_bits(),
        0x8000
    );
    // Overflow is infinity, NaN propagates, and infinities cancel to NaN.
    assert_eq!(
        NumericElement::scalar_fmadd(F16(0x7bff), F16(0x4000), F16(0)).to_bits(),
        0x7c00
    );
    assert!(NumericElement::scalar_fmadd(F16(0x7e00), F16(0x3c00), F16(0)).is_nan());
    assert!(NumericElement::scalar_fmadd(F16(0x7c00), F16(0), F16(0x3c00)).is_nan());
    assert!(NumericElement::scalar_fmadd(F16(0x7c00), F16(0x3c00), F16(0xfc00)).is_nan());
    assert_eq!(
        NumericElement::scalar_fmadd(F16(0x7c00), F16(0x3c00), F16(0x3c00)).to_bits(),
        0x7c00
    );
}

#[test]
fn bf16_fmadd_rounds_once() {
    // The exact product is the midpoint; the negative 2^-133 addend moves the
    // exact sum just below the tie, so the single rounding selects 0x3fc1
    // while the `f32` intermediate rounds the tie to even (0x3fc2).
    let witness = NumericElement::scalar_fmadd(Bf16(0x3fc0), Bf16(0x3f81), Bf16(0x8001));
    assert_eq!(witness.to_bits(), 0x3fc1);
    // Exact ties round to even in both directions (half a Bf16 ulp is 2^-8).
    assert_eq!(
        NumericElement::scalar_fmadd(Bf16(0x3f80), Bf16(0x3f80), Bf16(0x3b80)).to_bits(),
        0x3f80
    );
    assert_eq!(
        NumericElement::scalar_fmadd(Bf16(0x3f80), Bf16(0x3f80), Bf16(0xbb00)).to_bits(),
        0x3f80
    );
    // Subnormal inputs stay exact.
    assert_eq!(
        NumericElement::scalar_fmadd(Bf16(1), Bf16(0x3f80), Bf16(0)).to_bits(),
        1
    );
    // Cancellation is exact, with the IEEE zero sign.
    assert_eq!(
        NumericElement::scalar_fmadd(Bf16(0x4000), Bf16(0x4040), Bf16(0xc0c0)).to_bits(),
        0
    );
    // Overflow is infinity and NaN propagates.
    assert_eq!(
        NumericElement::scalar_fmadd(Bf16(0x7f7f), Bf16(0x4000), Bf16(0)).to_bits(),
        0x7f80
    );
    assert!(NumericElement::scalar_fmadd(Bf16(0x7fc0), Bf16(0x3f80), Bf16(0)).is_nan());
}

#[test]
fn bf8_fmadd_rounds_once() {
    // 480 is the exact midpoint of 448 and 512: a zero addend ties to even
    // (512), while -2^-16 selects 448.
    assert_eq!(
        NumericElement::scalar_fmadd(Bf8(0x3e), Bf8(0x5d), Bf8(0)).0,
        0x60
    );
    assert_eq!(
        NumericElement::scalar_fmadd(Bf8(0x3e), Bf8(0x5d), Bf8(0x81)).0,
        0x5f
    );
    assert_eq!(
        NumericElement::scalar_fmadd(Bf8(0x3e), Bf8(0x5d), Bf8(0x82)).0,
        0x5f
    );
    // The negative image mirrors: -480 + 2^-16 selects -448.
    assert_eq!(
        NumericElement::scalar_fmadd(Bf8(0xbe), Bf8(0x5d), Bf8(0x01)).0,
        0xdf
    );
    // Overflow is infinity and NaN propagates.
    assert_eq!(
        NumericElement::scalar_fmadd(Bf8(0x7b), Bf8(0x40), Bf8(0)).0,
        0x7c
    );
    assert!(NumericElement::scalar_fmadd(Bf8(0x7f), Bf8(0x3c), Bf8(0)).is_nan());
}

#[test]
fn finite_only_fmadd_saturates() {
    // F8: 1.5 * 1.125 is the exact midpoint of 1.625 and 1.75 (tie to even);
    // a minimum-subnormal back-off selects the lower neighbor.
    assert_eq!(
        NumericElement::scalar_fmadd(F8(0x3c), F8(0x39), F8(0)).0,
        0x3e
    );
    assert_eq!(
        NumericElement::scalar_fmadd(F8(0x3c), F8(0x39), F8(0x81)).0,
        0x3d
    );
    // Finite-only overflow saturates instead of producing infinity.
    assert_eq!(
        NumericElement::scalar_fmadd(F8(0x77), F8(0x40), F8(0)).0,
        0x77
    );
    assert!(NumericElement::scalar_fmadd(F8(0x7f), F8(0x38), F8(0)).is_nan());
    // Bf4: 2 * 1.5 is exact; 3 * 3 overflows the finite range and saturates.
    assert_eq!(
        NumericElement::scalar_fmadd(Bf4(0x04), Bf4(0x03), Bf4(0)).0,
        0x05
    );
    assert_eq!(
        NumericElement::scalar_fmadd(Bf4(0x05), Bf4(0x05), Bf4(0)).0,
        0x05
    );
    // F4: exact products round-trip; overflow saturates at 8.
    assert_eq!(
        NumericElement::scalar_fmadd(F4(0x03), F4(0x03), F4(0)).0,
        0x03
    );
    assert_eq!(
        NumericElement::scalar_fmadd(F4(0x04), F4(0x05), F4(0x03)).0,
        0x06
    );
    assert!(NumericElement::scalar_fmadd(F4(0x07), F4(0x03), F4(0)).is_nan());
}

#[test]
fn native_widths_keep_native_single_rounding() {
    assert_eq!(
        NumericElement::scalar_fmadd(F32(2.0), F32(3.0), F32(1.0)),
        F32(7.0)
    );
    assert_eq!(
        NumericElement::scalar_fmadd(F64(2.0), F64(3.0), F64(1.0)),
        F64(7.0)
    );
}
