//! #334: a glob import of the crate root must leave the element constants
//! unambiguous. This target fails to compile (E0034) if two traits exported
//! from the root again declare an associated item of the same name for the
//! same types.

#[allow(clippy::wildcard_imports)]
use eunomia::*;

#[test]
fn glob_import_keeps_element_zero_unambiguous() {
    assert_eq!(F32::ZERO, F32(0.0));
    assert_eq!(f64::ZERO, 0.0);
    assert_eq!(f32::ONE, 1.0);
    assert_eq!(F8::ZERO.to_f32(), 0.0);
    assert_eq!(I8::ZERO, I8(0));
    assert_eq!(i32::ZERO, 0);
    assert_eq!(<f64 as AbsoluteTolerance>::ZERO_TOLERANCE, 0.0);
    assert_abs_diff_eq!(1.0f64, 1.0 + 1e-12, epsilon = 1e-9);
}
