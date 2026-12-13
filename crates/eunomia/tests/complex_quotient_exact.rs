//! Exact finite-complex quotient fixtures for #320 and #255.
//! Independent oracle: integer inputs in a common minimum-subnormal unit;
//! exact rational cross products; binary search over destination encodings;
//! compare rational against the midpoint of adjacent representable values.
//! No production quotient, exponent normalization, or integer division is
//! used to derive expected bits. Native random cases exercise the extreme
//! path; reduced cases exercise direct destination-format rounding.
//!
//! The fixture tables live in one submodule per format family; this root holds
//! the one assertion loop they share. `scripts/check_complex_quotient_fixtures.py`
//! re-derives every table from exact rationals.

#[path = "complex_quotient_exact/binary32.rs"]
mod binary32;
#[path = "complex_quotient_exact/binary64.rs"]
mod binary64;
#[path = "complex_quotient_exact/reduced.rs"]
mod reduced;

use core::fmt::Debug;
use core::ops::Div;

use eunomia::Complex;

/// One fixture: numerator and divisor `[re, im, re, im]` encodings, then the
/// expected quotient `[re, im]` encodings.
type Case<B> = ([B; 4], [B; 2]);

/// Divide each fixture's operands, decoded into component type `T`, and
/// compare the quotient's encoding with the expected bits.
fn assert_quotients<B, T>(cases: &[Case<B>], decode: impl Fn(B) -> T, encode: impl Fn(T) -> B)
where
    B: Copy + PartialEq + Debug,
    Complex<T>: Div<Output = Complex<T>>,
{
    for (index, &([ar, ai, br, bi], expected)) in cases.iter().enumerate() {
        let q = Complex::new(decode(ar), decode(ai)) / Complex::new(decode(br), decode(bi));
        assert_eq!([encode(q.re), encode(q.im)], expected, "fixture {index}");
    }
}
