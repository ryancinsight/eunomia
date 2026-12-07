//! Contract of [`FloatElement::powi`]: the base raised to a signed exponent
//! in the element type, including the reciprocal and underflow-preserving
//! paths of negative exponents.
//!
//! Two independent references. For `±2`, `±1/2` and `±1/4` the correctly rounded
//! value is known in closed form: `2^k` is an exact `f64` over `-1074..=1023`,
//! and rounding it into the format is the conversion, not the squaring loop.
//! For other bases the result is pinned bit for bit to the loop `powi` ran
//! before its kernel moved, except a finite-only format's negative exponent
//! whose upward power clamps, which `powi_saturation` holds to the exact power,
//! and a subnormal upward power, whose rounding the reciprocal carried: those
//! rows leave the pin and `powi_subnormal::check_row` holds each to its derived
//! bound here, on every format that has such a row (`F4` has none). The reduced
//! reciprocal underflow path is compared with the native f64 reference. Every
//! pinned observation is the exact `f64` widening of the result, compared by
//! bit pattern, so the sign of zero and of infinity is asserted and no pinned
//! assertion carries a tolerance.

use eunomia::{Bf16, Bf4, Bf8, FloatElement, NumericElement, F16, F32, F4, F64, F8};

use super::powi_subnormal::{check_row, Format};

/// Run a generic check on every shipped `FloatElement` implementor.
macro_rules! every_format {
    ($check:ident) => {
        $check::<F4>();
        $check::<Bf4>();
        $check::<F8>();
        $check::<Bf8>();
        $check::<F16>();
        $check::<Bf16>();
        $check::<F32>();
        $check::<f32>();
        $check::<F64>();
        $check::<f64>();
    };
}

pub(super) fn make<T: FloatElement>(value: f64) -> T {
    <T as FloatElement>::from_f64(value)
}

/// `2^exponent` as an `f64`, built from its bit pattern: a normal for
/// `-1022 <= exponent <= 1023`, else the subnormal with that single bit set.
pub(super) fn power_of_two(exponent: i32) -> f64 {
    if exponent >= -1022 {
        let field = u64::try_from(1023 + exponent).expect("invariant: exponent at least -1022");
        f64::from_bits(field << 52)
    } else {
        let shift = u32::try_from(1074 + exponent).expect("invariant: exponent at least -1074");
        f64::from_bits(1_u64 << shift)
    }
}

pub(super) fn assert_bits<T>(actual: f64, expected: f64, what: &str) {
    assert_eq!(
        actual.to_bits(),
        expected.to_bits(),
        "{}: {what}: got {actual:e}, expected {expected:e}",
        core::any::type_name::<T>()
    );
}

/// Exponent magnitudes at the edges of the shipped formats' normal, subnormal
/// and overflow ranges; each is used with both signs.
const EDGE_EXPONENTS: [i32; 24] = [
    0, 1, 2, 3, 7, 8, 15, 16, 17, 24, 25, 126, 127, 128, 133, 134, 149, 150, 1023, 1024, 1074,
    1075, 1076, 2000,
];

fn exponents() -> impl Iterator<Item = i32> + Clone {
    EDGE_EXPONENTS
        .into_iter()
        .flat_map(|edge| [edge, -edge])
        .chain([i32::MIN, i32::MIN + 1, i32::MAX - 1, i32::MAX])
}

/// `±2^k` rounded to nearest even into `T`, seen as an `f64`.
fn rounded_power_of_two<T: FloatElement>(negative: bool, exponent: i32) -> f64 {
    // Past `f64`'s range the magnitude is infinite above it and, below it, no
    // more than the tie under `f64`'s least subnormal, which rounds to zero in
    // every shipped format.
    let magnitude = match exponent {
        -1074..=1023 => power_of_two(exponent),
        1024.. => f64::INFINITY,
        _ => 0.0,
    };
    NumericElement::to_f64(make::<T>(if negative { -magnitude } else { magnitude }))
}

fn check_powers_of_two<T: FloatElement>() {
    for (log2, magnitude) in [(1, 2.0), (-1, 0.5), (-2, 0.25)] {
        for exponent in exponents() {
            for negative in [false, true] {
                let base = make::<T>(if negative { -magnitude } else { magnitude });
                assert_bits::<T>(
                    NumericElement::to_f64(FloatElement::powi(base, exponent)),
                    rounded_power_of_two::<T>(
                        negative && exponent % 2 != 0,
                        exponent.saturating_mul(log2),
                    ),
                    &format!("{}{magnitude}^{exponent}", if negative { "-" } else { "" }),
                );
            }
        }
    }
}

/// The squaring loop `powi` ran before its kernel moved: the upward power.
fn previous_upward<T: FloatElement>(mut base: T, mut exponent: u32) -> T {
    let mut accumulator = <T as NumericElement>::ONE;
    while exponent > 0 {
        if exponent & 1 == 1 {
            accumulator *= base;
        }
        base *= base;
        exponent >>= 1;
    }
    accumulator
}

/// `powi` as it stood before its kernel moved: the squaring loop forms one
/// square past the last exponent bit.
fn previous_powi<T: FloatElement>(base: T, n: i32) -> T {
    let exponent = n.unsigned_abs();
    let accumulator = previous_upward(base, exponent);
    if n >= 0 {
        accumulator
    } else if !NumericElement::is_finite(accumulator) && !NumericElement::is_nan(accumulator) {
        previous_upward(<T as NumericElement>::ONE / base, exponent)
    } else {
        <T as NumericElement>::ONE / accumulator
    }
}

/// The previous loop inverted a clamped power: a finite-only format with a
/// negative exponent whose upward power is its largest finite value. Those
/// rows are held to the exact power by `powi_saturation`, not to the loop.
fn inverts_clamped_power<T: FloatElement>(base: T, n: i32) -> bool {
    let infinite = NumericElement::to_f64(make::<T>(f64::INFINITY)).is_infinite();
    let upward = NumericElement::to_f64(previous_upward(base, n.unsigned_abs())).abs();
    n < 0 && !infinite && upward == NumericElement::to_f64(<T as NumericElement>::MAX_VALUE)
}

/// The exponent `emax` of the largest finite value of `T`: the least normal exponent is `1 - emax`.
pub(super) fn largest_exponent<T: FloatElement>() -> i32 {
    (0..=1023)
        .rev()
        .find(|&k| NumericElement::to_f64(make::<T>(power_of_two(k))) == power_of_two(k))
        .expect("invariant: every format holds 2^0")
}

/// The previous loop's upward power is a nonzero subnormal of `T`, a rounding it inverted.
fn inverts_subnormal_power<T: FloatElement>(base: T, n: i32) -> bool {
    let upward = previous_upward(base, n.unsigned_abs());
    n < 0
        && NumericElement::is_finite(upward)
        && FloatElement::binary_exponent(upward)
            .is_some_and(|exponent| exponent < 1 - largest_exponent::<T>())
}

fn check_previous_powi<T: FloatElement>() {
    let format = Format::of::<T>();
    let bases = [
        1.5,
        -1.25,
        0.75,
        3.0,
        -0.5,
        2.0,
        -1.0,
        0.5,
        1.000_000_1,
        0.0,
        -0.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ];
    for base in bases {
        let base = make::<T>(base);
        for exponent in exponents().chain(-70..=70) {
            if inverts_subnormal_power(base, exponent) {
                check_row::<T>(
                    &format,
                    NumericElement::to_f64(base),
                    exponent.unsigned_abs(),
                );
                continue;
            }
            if inverts_clamped_power(base, exponent) {
                continue;
            }
            let got = NumericElement::to_f64(FloatElement::powi(base, exponent));
            let upward = previous_upward(base, exponent.unsigned_abs());
            let mut expected = previous_powi(base, exponent).to_f64();
            if exponent < 0
                && T::BYTE_WIDTH < f32::BYTE_WIDTH
                && !T::INFINITY.is_finite()
                && base.is_finite()
                && base.abs() > T::ONE
            {
                // Any nonzero reduced result has ample headroom for the
                // positive power in binary64, including at its underflow tie.
                let wide = base.to_f64().powi(exponent);
                let min_normal = power_of_two(1 - largest_exponent::<T>());
                if wide.abs() < min_normal || (T::ONE / upward).to_f64().abs() < min_normal {
                    expected = make::<T>(wide).to_f64();
                }
            }
            assert!(
                got.to_bits() == expected.to_bits() || (got.is_nan() && expected.is_nan()),
                "{}: {}^{exponent}: got {got:e}, expected {expected:e}",
                core::any::type_name::<T>(),
                NumericElement::to_f64(base)
            );
        }
    }
}

#[test]
fn powi_of_two_is_the_rounded_power_for_every_exponent_sign() {
    every_format!(check_powers_of_two);
}

#[test]
fn powi_preserves_unaffected_paths_and_widens_reduced_underflow() {
    every_format!(check_previous_powi);
}

#[test]
fn reduced_powi_crosses_the_true_subnormal_threshold() {
    // Exact rational powers, rounded in units of the format's least subnormal.
    // (1024/1025)^17752 * 2^24 is between 0.5006 and 0.5007.
    assert_eq!(F16::from_bits(0x3c01).powi(-17752).to_bits(), 1);
    assert_eq!(F16::from_bits(0xbc01).powi(-17753).to_bits(), 0x8001);
    assert_eq!(F16::from_bits(0x3c01).powi(-17754).to_bits(), 0);

    // (128/129)^11936 * 2^133 is between 0.4970 and 0.4971.
    assert_eq!(Bf16::from_bits(0x3f81).powi(-11935).to_bits(), 1);
    assert_eq!(Bf16::from_bits(0x3f81).powi(-11936).to_bits(), 0);
    assert_eq!(Bf16::from_bits(0xbf81).powi(-11937).to_bits(), 0x8000);

    // 48^-3 * 2^16 is exactly 16/27, above the half-subnormal midpoint.
    assert_eq!(Bf8(0x52).powi(-3).0, 1);
    assert_eq!(Bf8(0xd2).powi(-3).0, 0x81);
    assert_eq!(Bf8(0xd2).powi(-4).0, 0);
}
