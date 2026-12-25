//! Independent binary64 anchors for the modified Bessel kernels.
use eunomia::{RealField, F64};

#[test]
fn native_k_matches_high_precision_and_preserves_range() {
    for (x, a, b) in [
        (0.1_f64, 2.427069024702017, 9.853844780870606),
        (2.0, 0.11389387274953344, 0.13986588181652243),
        (5.0, 0.0036910983340425942, 0.004044613445452164),
        (10.0, 1.7780062316167654e-5, 1.8648773453825585e-5),
        (
            59.03464307646509,
            3.742612100466921e-27,
            3.774178518877675e-27,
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
    assert!((tiny.bessel_k0() - 744.5560034370395).abs() < 2e-13);
    assert_eq!(tiny.bessel_k1(), f64::INFINITY);
}
