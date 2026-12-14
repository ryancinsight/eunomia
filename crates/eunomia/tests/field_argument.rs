//! #284: the real `ComplexField::argument` equals the argument of the same
//! value embedded as a complex number, for every class of input.

use eunomia::{Complex, ComplexField, RealField, F32, F64};

fn assert_parity<T>(values: &[T])
where
    T: RealField + ComplexField<RealPart = T> + core::fmt::Debug,
    Complex<T>: ComplexField<RealPart = T>,
{
    for &x in values {
        let real = ComplexField::argument(x);
        let complex = ComplexField::argument(<Complex<T> as ComplexField>::from_real(x));
        if complex.is_nan() {
            assert!(real.is_nan(), "argument({x:?}) = {real:?}, complex NaN");
        } else {
            assert_eq!(real, complex, "argument({x:?})");
            assert_eq!(
                real.is_sign_negative(),
                complex.is_sign_negative(),
                "argument({x:?}) zero sign"
            );
        }
    }
}

#[test]
fn real_argument_matches_complex_embedding() {
    assert_parity(&[
        f64::NAN,
        -f64::NAN,
        0.0,
        -0.0,
        1.5,
        -1.5,
        f64::MIN_POSITIVE,
        -f64::MIN_POSITIVE,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ]);
    assert_parity(&[
        f32::NAN,
        -f32::NAN,
        0.0,
        -0.0,
        2.0,
        -2.0,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ]);
    assert_parity(&[
        F64(f64::NAN),
        F64(0.0),
        F64(-0.0),
        F64(3.0),
        F64(-3.0),
        F64(f64::NEG_INFINITY),
    ]);
    assert_parity(&[
        F32(f32::NAN),
        F32(0.0),
        F32(-0.0),
        F32(3.0),
        F32(-3.0),
        F32(f32::NEG_INFINITY),
    ]);
}

#[test]
fn real_argument_special_values() {
    assert!(ComplexField::argument(f64::NAN).is_nan());
    assert!(ComplexField::argument(F64(f64::NAN)).0.is_nan());
    assert_eq!(ComplexField::argument(-0.0f64), core::f64::consts::PI);
    assert_eq!(ComplexField::argument(0.0f32), 0.0);
    assert_eq!(ComplexField::argument(-1.0f32), core::f32::consts::PI);
}
