//! Independent mpmath (80 decimal digits) anchors and dense differential tests.
use eunomia::{cylindrical_j0, cylindrical_j1};

#[test]
fn native_j_matches_binary64_references() {
    for (x, a, b) in [
        (2.0_f64, 0.223_890_779_141_235_67, 0.576_724_807_756_873_4),
        (5.0, -0.177_596_771_314_338_3, -0.327_579_137_591_465_23),
        (8.0, 0.171_650_807_137_553_9, 0.234_636_346_853_914_63),
        (10.0, -0.245_935_764_451_348_35, 0.043_472_746_168_861_44),
        (1e16, 8.661_427_680_921_677e-10, 7.931_694_266_803_265e-9),
    ] {
        let tolerance = 1e-15 * (core::f64::consts::FRAC_2_PI / x).sqrt();
        for sign in [-1.0, 1.0] {
            assert!((cylindrical_j0(sign * x) - a).abs() <= tolerance);
            assert!((cylindrical_j1(sign * x) - sign * b).abs() <= tolerance);
        }
    }
}

#[test]
fn every_panel_and_boundary_agrees_with_libm() {
    for i in 2..=32 {
        let x = f64::from(i);
        for t in [x.next_down(), x, x.next_up()]
            .into_iter()
            .chain((1..256).map(|k| x + f64::from(k) / 256.0))
        {
            let tol = 1e-15 * (core::f64::consts::FRAC_2_PI / t).sqrt();
            assert!((cylindrical_j0(t) - libm::j0(t)).abs() <= tol);
            assert!((cylindrical_j1(t) - libm::j1(t)).abs() <= tol);
        }
    }
    assert_eq!(cylindrical_j1(-0.0).to_bits(), (-0.0_f64).to_bits());
}
