//! Accuracy of the principal complex square root in each component.
use eunomia::{Bf16, Complex, ComplexField, FloatElement, NumericElement, F16, F64};

/// Bits of the operand and of its root, from 60-digit arithmetic.
const REFERENCE: [[u64; 4]; 16] = [
    // sqrt(1.0 + 1e-08i)
    [
        0x3ff0_0000_0000_0000,
        0x3e45_798e_e230_8c3a,
        0x3ff0_0000_0000_0000,
        0x3e35_798e_e230_8c3a,
    ],
    // sqrt(-1.0 + 1e-08i)
    [
        0xbff0_0000_0000_0000,
        0x3e45_798e_e230_8c3a,
        0x3e35_798e_e230_8c3a,
        0x3ff0_0000_0000_0000,
    ],
    // sqrt(1.0 + -1e-12i)
    [
        0x3ff0_0000_0000_0000,
        0xbd71_9799_812d_ea11,
        0x3ff0_0000_0000_0000,
        0xbd61_9799_812d_ea11,
    ],
    // sqrt(36982.758620689645 + 0.00038669007593568724i)
    [
        0x40e2_0ed8_469e_e583,
        0x3f39_5795_3ad6_3d47,
        0x4068_09e3_7ae5_c735,
        0x3eb0_de1a_fca6_4dbb,
    ],
    // sqrt(-158485.9068827744 + 0.0014063299805680304i)
    [
        0xc103_58af_414b_c18b,
        0x3f57_0a93_5187_f88e,
        0x3ebd_a227_f7a8_680d,
        0x4078_e1a5_6a87_169c,
    ],
    // sqrt(3.0 + 0.004i)
    [
        0x4008_0000_0000_0000,
        0x3f70_624d_d2f1_a9fc,
        0x3ffb_b67b_4faa_6c78,
        0x3f52_eb29_fc9a_6804,
    ],
    // sqrt(-3e-07 + 2.5e-06i)
    [
        0xbe94_21f5_f40d_8376,
        0x3ec4_f8b5_88e3_68f1,
        0x3f51_40eb_1e20_d735,
        0x3f53_72a3_0436_061b,
    ],
    // sqrt(1e+300 + 1e+280i)
    [
        0x7e37_e43c_8800_759c,
        0x7a11_a0fc_668a_ac70,
        0x5f13_8d35_2e50_96af,
        0x5adc_da62_055b_2d9e,
    ],
    // sqrt(-1e+300 + -1e+290i)
    [
        0xfe37_e43c_8800_759c,
        0xfc24_85ce_9e7a_065f,
        0x5cf0_cb70_d24b_7379,
        0xdf13_8d35_2e50_96af,
    ],
    // sqrt(1.7976931348623157e+308 + 1.7976931348623157e+308i)
    [
        0x7fef_ffff_ffff_ffff,
        0x7fef_ffff_ffff_ffff,
        0x5ff1_9435_caff_a9f8,
        0x5fdd_2031_38f6_c828,
    ],
    // sqrt(1e-300 + 1e-310i)
    [
        0x01a5_6e1f_c2f8_f359,
        0x0000_1268_8b70_e62b,
        0x20ca_2fe7_6a3f_9475,
        0x1ea6_7e9c_127b_6e61,
    ],
    // sqrt(-3e-308 + 2e-320i)
    [
        0x8015_9283_684d_ba77,
        0x0000_0000_0000_0fd0,
        0x1d6b_3c65_8d43_2106,
        0x2002_9412_42d7_4217,
    ],
    // sqrt(5e-324 + 5e-324i)
    [
        0x0000_0000_0000_0001,
        0x0000_0000_0000_0001,
        0x1e61_9435_caff_a9f9,
        0x1e4d_2031_38f6_c828,
    ],
    // sqrt(2.0 + 1e-160i)
    [
        0x4000_0000_0000_0000,
        0x1eb6_7e9c_127b_6e74,
        0x3ff6_a09e_667f_3bcd,
        0x1e9f_cfe7_6481_c4b2,
    ],
    // sqrt(7e-200 + -7e-190i)
    [
        0x1695_6ebf_d2a5_18b7,
        0x98a8_f36a_b7a4_a11e,
        0x2c43_faf6_da61_0a97,
        0xac43_faf6_da58_75bb,
    ],
    // sqrt(0.1 + 1.3i)
    [
        0x3fb9_9999_9999_999a,
        0x3ff4_cccc_cccc_cccd,
        0x3fea_cf50_36d8_2ec5,
        0x3fe8_d3a4_517d_8877,
    ],
];

fn ulps(actual: f64, expected: f64) -> u64 {
    assert_eq!(actual.is_sign_negative(), expected.is_sign_negative());
    actual.to_bits().abs_diff(expected.to_bits())
}

#[test]
fn both_components_are_accurate() {
    for bits in REFERENCE {
        let [x, y, re, im] = bits.map(f64::from_bits);
        let z = Complex::new(x, y);
        let wrapped = Complex::new(F64(x), F64(y)).sqrt();
        for root in [
            z.sqrt(),
            ComplexField::sqrt(z),
            NumericElement::sqrt(z),
            Complex::new(wrapped.re.0, wrapped.im.0),
        ] {
            assert!(ulps(root.re, re) <= 2, "{z:?}: {root:?}");
            assert!(ulps(root.im, im) <= 2, "{z:?}: {root:?}");
        }
    }
}

#[test]
fn nearly_real_operand_keeps_its_imaginary_part() {
    // The difference |z| - |re| rounds to zero here; the smaller component does not.
    assert_eq!(Complex::new(1.0_f64, 1e-9).sqrt().im, 5e-10);
    assert_eq!(Complex::new(-1.0_f64, 1e-9).sqrt().re, 5e-10);
    assert_eq!(Complex::new(1.0_f32, 1e-5).sqrt().im, 5e-6);
}

#[test]
fn exact_squares_and_the_imaginary_axis_are_exact() {
    for (u, v) in [(3.0_f64, 2.0), (2.0, -1.0), (1.0, 4.0), (0.375, 11.5)] {
        let square = Complex::new(u * u - v * v, 2.0 * u * v);
        assert_eq!(square.sqrt(), Complex::new(u, v));
    }
    let diagonal = Complex::new(0.0_f64, 0.3).sqrt();
    assert_eq!(diagonal.re, diagonal.im);
}

#[test]
fn narrow_formats_round_the_wide_root() {
    fn check<T: FloatElement>(root: impl Fn(T, T) -> Complex<T>) {
        for re in [-300.0, -1.25, 0.007_812_5, 1.0, 96.0] {
            for im in [-0.0625, 0.007_812_5, 1.5, 224.0] {
                let wide = Complex::new(re, im).sqrt();
                let narrow = root(T::from_f64(re), T::from_f64(im));
                assert_eq!(narrow.re.to_f64(), T::from_f64(wide.re).to_f64());
                assert_eq!(narrow.im.to_f64(), T::from_f64(wide.im).to_f64());
            }
        }
    }
    check::<f32>(|re, im| Complex::new(re, im).sqrt());
    check::<F16>(|re, im| Complex::new(re, im).sqrt());
    check::<Bf16>(|re, im| Complex::new(re, im).sqrt());
}
