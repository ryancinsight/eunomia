//! Regression tests: float conversions must quiet signaling NaNs, matching
//! the hardware conversion instructions (`vcvtps2ph` / `vcvtph2ps` and their
//! `bfloat16` analogues).
//!
//! The software kernel previously propagated the payload without setting the
//! quiet bit, so an `f32` signaling NaN narrowed to a *signaling* `F16` NaN
//! (e.g. `0x7F80_0001` -> `0x7C01` instead of the hardware `0x7E00`), and an
//! `F16` signaling NaN widened to an `f32` that was still signaling
//! (`0x7C01` -> `0x7F80_2000` instead of `0x7FC0_2000`). Every assertion in
//! this file except the explicitly labelled quiet-NaN pins fails on that
//! kernel.

use eunomia::{Bf16, F16};

/// Narrowing an `f32` signaling NaN sets the binary16 quiet bit (bit 9),
/// exactly as `vcvtps2ph` does.
#[test]
fn narrow_f32_signaling_nan_is_quieted() {
    // Lowest-payload sNaN: the payload right-aligns to zero, so the quiet
    // bit is the only mantissa bit set.
    assert_eq!(F16::from_f32(f32::from_bits(0x7F80_0001)).to_bits(), 0x7E00);
    // A larger sNaN payload keeps its surviving payload bits below the
    // quiet bit.
    assert_eq!(F16::from_f32(f32::from_bits(0x7FA0_0000)).to_bits(), 0x7F00);
}

/// Widening an `F16` signaling NaN sets the `f32` quiet bit (bit 22),
/// exactly as `vcvtph2ps` does.
#[test]
fn widen_f16_signaling_nan_is_quieted() {
    assert_eq!(F16::from_bits(0x7C01).to_f32().to_bits(), 0x7FC0_2000);
    assert_eq!(F16::from_bits(0x7D00).to_f32().to_bits(), 0x7FE0_0000);
}

/// Pin (passes before and after the fix): a NaN that is already quiet keeps
/// its encoding class — quieting must not disturb it.
#[test]
fn widen_f16_quiet_nan_is_unchanged() {
    assert_eq!(F16::from_bits(0x7E00).to_f32().to_bits(), 0x7FC0_0000);
    assert_eq!(F16::from_f32(f32::from_bits(0x7FC0_0001)).to_bits(), 0x7E00);
}

/// The kernel is generic over `(E, M)`, so the same quieting applies to
/// `bfloat16` (quiet bit = bit 6 of the 7-bit mantissa) with no format
/// specific code.
#[test]
fn bf16_signaling_nan_is_quieted_both_ways() {
    assert_eq!(
        Bf16::from_f32(f32::from_bits(0x7F80_0001)).to_bits(),
        0x7FC0
    );
    assert_eq!(Bf16::from_bits(0x7F81).to_f32().to_bits(), 0x7FC1_0000);
}
