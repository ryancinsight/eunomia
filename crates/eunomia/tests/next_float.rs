//! Contract for [`RealField::next_up`] and [`RealField::next_down`]: IEEE 754
//! `nextUp`/`nextDown`, checked against the bit-level successor and against
//! `core` for every `RealField` type.

use eunomia::{RealField, F32, F64};

#[test]
fn binary64_steps_match_bit_successor() {
    let cases = [
        0.0,
        -0.0,
        f64::from_bits(1),
        -f64::from_bits(1),
        f64::MIN_POSITIVE,
        1.0,
        -1.0,
        0.1,
        f64::MAX,
        -f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    for x in cases {
        let up = RealField::next_up(x);
        let down = RealField::next_down(x);
        assert_eq!(up.to_bits(), x.next_up().to_bits(), "{x:e}");
        assert_eq!(down.to_bits(), x.next_down().to_bits(), "{x:e}");
        assert_eq!(down.to_bits(), (-RealField::next_up(-x)).to_bits(), "{x:e}");
        if x.is_finite() && x > 0.0 {
            assert_eq!(up.to_bits(), x.to_bits() + 1);
            assert_eq!(down.to_bits(), x.to_bits() - 1);
        }
    }
    assert_eq!(RealField::next_up(f64::MAX), f64::INFINITY);
    assert_eq!(RealField::next_down(f64::NEG_INFINITY), f64::NEG_INFINITY);
    assert!(RealField::next_up(f64::NAN).is_nan());
}

#[test]
fn binary32_and_wrappers_match_native() {
    for x in [
        0.0_f32,
        -0.0,
        f32::from_bits(1),
        1.0,
        -3.5,
        f32::MAX,
        f32::INFINITY,
    ] {
        assert_eq!(RealField::next_up(x).to_bits(), x.next_up().to_bits());
        assert_eq!(RealField::next_down(x).to_bits(), x.next_down().to_bits());
        assert_eq!(
            RealField::next_up(F32(x)).0.to_bits(),
            x.next_up().to_bits()
        );
        assert_eq!(
            RealField::next_down(F32(x)).0.to_bits(),
            x.next_down().to_bits()
        );
        let wide = f64::from(x);
        assert_eq!(
            RealField::next_up(F64(wide)).0.to_bits(),
            wide.next_up().to_bits()
        );
        assert_eq!(
            RealField::next_down(F64(wide)).0.to_bits(),
            wide.next_down().to_bits()
        );
    }
}
