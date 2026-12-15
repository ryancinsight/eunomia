//! Principal values from Python cmath and analytic limits.
use core::f64::consts::{FRAC_PI_2, PI};
use eunomia::{Bf16, Complex, F16};
#[test]
fn independent_values() {
    let inputs = [Complex::new(0.25_f64, -0.5), Complex::new(-2.0, 0.75)];
    macro_rules! check {
        ($op:ident,$expected:expr) => {{
            for (z, (x, y)) in inputs.into_iter().zip($expected) {
                let w = z.$op();
                assert!(
                    (w.re - x).abs() < 2e-14 && (w.im - y).abs() < 2e-14,
                    "{} {w:?}",
                    stringify!($op)
                );
            }
        }};
    }
    check!(
        exp2,
        [
            (1.118_499_362_848_947_7, -0.403_946_453_975_762_8),
            (0.216_972_135_732_833_6, 0.124_189_743_197_789_22)
        ]
    );
    check!(
        exp_m1,
        [
            (0.126_838_314_709_181_4, -0.615_594_576_977_006_6),
            (-0.900_976_679_689_884_7, 0.092_249_774_652_811_4)
        ]
    );
    check!(
        ln_1p,
        [
            (0.297_353_553_873_346_4, -0.380_506_377_112_364_9),
            (0.223_143_551_314_209_76, 2.498_091_544_796_509)
        ]
    );
    check!(
        log2,
        [
            (-0.839_035_952_556_318_9, -1.597_277_964_688_108_8),
            (1.094_912_279_440_008_6, 4.014_763_475_011_43)
        ]
    );
    check!(
        log10,
        [
            (-0.252_574_989_159_952_97, -0.480_828_578_784_234),
            (0.329_601_438_732_265_5, 1.208_564_231_474_600_6)
        ]
    );
    check!(
        tan,
        [
            (0.198_055_449_951_349_58, -0.485_487_281_024_135_3),
            (0.445_501_321_436_741_76, 1.253_427_171_334_683_8)
        ]
    );
    check!(
        sinh,
        [
            (0.221_688_164_149_574_82, -0.494_485_780_933_195),
            (-2.653_733_389_380_83, 2.564_458_405_835_377)
        ]
    );
    check!(
        cosh,
        [
            (0.905_150_150_559_606_8, -0.121_108_796_043_811_65),
            (2.752_756_709_690_945_3, -2.472_208_631_182_566)
        ]
    );
    check!(
        asin,
        [
            (0.224_328_452_634_667_5, -0.492_675_683_420_770_6),
            (-1.171_062_488_448_351_6, 1.410_578_897_558_334)
        ]
    );
    check!(
        acos,
        [
            (1.346_467_874_160_229_2, 0.492_675_683_420_770_6),
            (2.741_858_815_243_248, -1.410_578_897_558_334)
        ]
    );
    check!(
        atan,
        [
            (0.314_398_143_207_716_5, -0.500_370_000_052_531_1),
            (-1.149_203_829_710_703_7, 0.138_250_137_204_175_87)
        ]
    );
    check!(
        asinh,
        [
            (0.281_396_056_245_292_74, -0.501_608_853_275_500_8),
            (-1.492_521_031_988_021_8, 0.326_770_402_782_327_4)
        ]
    );
    check!(
        acosh,
        [
            (0.492_675_683_420_770_6, -1.346_467_874_160_229_2),
            (1.410_578_897_558_334, 2.741_858_815_243_248)
        ]
    );
    check!(
        atanh,
        [
            (0.200_586_618_131_234_32, -0.484_254_490_329_966_2),
            (-0.452_890_524_131_058_7, 1.371_535_103_961_686_5)
        ]
    );
}
#[test]
fn cuts_and_limits() {
    for y in [0.0_f64, -0.0] {
        let z = Complex::new(-2.0, y);
        assert_eq!(z.ln_1p().im, PI.copysign(y));
        assert_eq!(z.acosh().im, PI.copysign(y));
        assert_eq!(z.atanh().im, FRAC_PI_2.copysign(y));
        assert_eq!(z.asin().im.is_sign_negative(), y.is_sign_negative());
        assert_ne!(z.acos().im.is_sign_negative(), y.is_sign_negative());
        let w = Complex::new(y, 2.0);
        assert_eq!(w.atan().re, FRAC_PI_2.copysign(y));
        assert_eq!(w.asinh().re.is_sign_negative(), y.is_sign_negative());
        let inf = Complex::new(f64::INFINITY, y);
        for a in [inf.exp(), inf.exp2(), inf.exp_m1(), inf.sinh(), inf.cosh()] {
            assert_eq!(a.im.to_bits(), y.to_bits());
        }
    }
    assert!(Complex::new(f64::MAX, f64::NAN).atanh().im.is_nan());
    assert_eq!(
        Complex::new(-0.0_f64, f64::INFINITY).sinh().re.to_bits(),
        (-0.0_f64).to_bits()
    );
    assert_eq!(
        Complex::new(f64::INFINITY, f64::NAN).cosh().re,
        f64::INFINITY
    );
    assert_eq!(Complex::new(0.0, f64::MAX).atanh().im, FRAC_PI_2);
    assert_eq!(Complex::new(1.0_f64, 0.0).atanh().re, f64::INFINITY);
    assert!(Complex::new(f64::NAN, 0.0).exp2().re.is_nan());
    let z = Complex::new(1e-30_f64, -1e-31);
    assert_eq!(z.exp_m1(), z);
    assert_eq!(z.ln_1p(), z);
    assert!(Complex::new(1.0_f64, 20.0).tan().re > 0.0);
    assert!(Complex::new(1.0_f64, 1e-9).log2().re > 0.0);
}
#[test]
fn rounds_once() {
    macro_rules! check {($t:ty,$($op:ident),*)=>{{
 let z=Complex::new(0.25_f32,-0.5);
 let small=Complex::new(<$t>::from_f32(z.re),<$t>::from_f32(z.im));
 $(let w=z.$op();assert_eq!(small.$op(),Complex::new(<$t>::from_f32(w.re),<$t>::from_f32(w.im)));)*
 }};}
    check!(
        F16, exp2, exp_m1, ln_1p, log2, log10, tan, sinh, cosh, asin, acos, atan, asinh, acosh,
        atanh
    );
    check!(
        Bf16, exp2, exp_m1, ln_1p, log2, log10, tan, sinh, cosh, asin, acos, atan, asinh, acosh,
        atanh
    );
}

#[test]
fn inverse_distances_survive_underflow_and_overflow() {
    let tiny = f64::from_bits(1);
    for y in [tiny, -tiny] {
        let at_cut = Complex::new(1.0, y).acos();
        assert_eq!(at_cut.re, tiny.sqrt());
        assert_eq!(at_cut.im, -tiny.sqrt().copysign(y));
        let near_pole = Complex::new(1.0, y).atanh();
        assert!((near_pole.re - (core::f64::consts::LN_2 - tiny.ln()) * 0.5).abs() < 1e-12);
        assert_eq!(Complex::new(0.25, y).asin().im, y);
        assert_eq!(Complex::new(2.0, y).acosh().im, y);
    }
    // A normal squared ordinate can still underflow after division by a large distance.
    let wide = Complex::new(1e100_f64, 1e-150);
    assert!((wide.acosh().im * 1e250 - 1.0).abs() < 1e-15);
    assert!((wide.acos().re * 1e250 - 1.0).abs() < 1e-15);
    let wide32 = Complex::new(1e15_f32, 1e-15);
    assert!((wide32.acosh().im * 1e30 - 1.0).abs() < 1e-6);
    let z = Complex::new(1e150_f64, 1e150);
    assert!((z.acosh().im - core::f64::consts::FRAC_PI_4).abs() < 1e-15);
    assert!((z.atanh().re * 2e150 - 1.0).abs() < 1e-15);
    let small = Complex::new(1.0_f32, f32::from_bits(1));
    assert_eq!(small.acosh().re, small.im.sqrt());
}
