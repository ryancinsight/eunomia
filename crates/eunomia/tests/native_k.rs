//! Independent binary64 anchors for the modified Bessel kernels.
use eunomia::{RealField, F64};

#[test]
fn native_k_matches_high_precision_and_preserves_range() {
    for (x, a, b) in [
        (0.1_f64, 2.427_069_024_702_017, 9.853_844_780_870_606),
        (2.0, 0.113_893_872_749_533_44, 0.139_865_881_816_522_43),
        (5.0, 0.003_691_098_334_042_594_2, 0.004_044_613_445_452_164),
        (10.0, 1.778_006_231_616_765_4e-5, 1.864_877_345_382_558_5e-5),
        (
            59.034_643_076_465_09,
            3.742_612_100_466_921e-27,
            3.774_178_518_877_675e-27,
        ),
    ] {
        for (actual, wrapped, expected) in [
            (x.bessel_k0(), F64(x).bessel_k0().0, a),
            (x.bessel_k1(), F64(x).bessel_k1().0, b),
        ] {
            assert_eq!(actual.to_bits(), wrapped.to_bits());
            assert!((actual / expected - 1.0).abs() <= 1e-13);
        }
    }
    let tiny = f64::from_bits(1);
    assert!((tiny.bessel_k0() - 744.556_003_437_039_5).abs() < 2e-13);
    assert_eq!(tiny.bessel_k1(), f64::INFINITY);
}
