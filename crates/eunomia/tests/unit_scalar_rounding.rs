//! `UnitScalar` applies the `f64` SI coefficient with one rounding (#285).
//!
//! Every result is compared with an integer oracle that shares no code with
//! the implementation: it reads the stored value and the coefficient as exact
//! dyadic rationals, forms the exact product or a sticky quotient in `u128`,
//! and rounds it straight onto the target format's grid with
//! round-to-nearest, ties to even. Overflow goes to infinity in the IEEE
//! formats and saturates in the finite-only ones.

use eunomia::{
    Bf16, Bf4, Bf8, Complex32, FloatElement, NumericElement, UnitScalar, F16, F32, F4, F8,
};

/// A binary format as the oracle sees it: precision `p` (implicit bit
/// included), normal exponent range and overflow policy.
#[derive(Clone, Copy)]
struct Format {
    precision: i32,
    min_exponent: i32,
    max_exponent: i32,
    has_infinity: bool,
}

const F32_FORMAT: Format = Format {
    precision: 24,
    min_exponent: -126,
    max_exponent: 127,
    has_infinity: true,
};
const F16_FORMAT: Format = Format {
    precision: 11,
    min_exponent: -14,
    max_exponent: 15,
    has_infinity: true,
};
const BF16_FORMAT: Format = Format {
    precision: 8,
    min_exponent: -126,
    max_exponent: 127,
    has_infinity: true,
};
const BF8_FORMAT: Format = Format {
    precision: 3,
    min_exponent: -14,
    max_exponent: 15,
    has_infinity: true,
};
const F8_FORMAT: Format = Format {
    precision: 4,
    min_exponent: -6,
    max_exponent: 7,
    has_infinity: false,
};
const F4_FORMAT: Format = Format {
    precision: 1,
    min_exponent: -2,
    max_exponent: 3,
    has_infinity: false,
};
const BF4_FORMAT: Format = Format {
    precision: 2,
    min_exponent: 0,
    max_exponent: 1,
    has_infinity: false,
};

impl Format {
    fn max_finite(self) -> f64 {
        let significand = (1_u64 << self.precision) - 1;
        // Exact: at most 24 significant bits.
        let significand = significand as f64;
        significand * pow2(self.max_exponent + 1 - self.precision)
    }

    fn min_subnormal(self) -> f64 {
        pow2(self.min_exponent + 1 - self.precision)
    }

    /// Rounds `±significand * 2^exponent` to nearest, ties to even. The
    /// significand's lowest bit may be a sticky bit standing for a nonzero
    /// tail, provided it lies at least two bits below the format's quantum.
    fn round(self, negative: bool, significand: u128, exponent: i32) -> f64 {
        let sign = if negative { -1.0 } else { 1.0 };
        if significand == 0 {
            return sign * 0.0;
        }
        let width =
            i32::try_from(u128::BITS - significand.leading_zeros()).expect("invariant: in range");
        assert!(width <= 126, "oracle significand too wide");
        let top = width - 1 + exponent;
        let quantum = (top - (self.precision - 1)).max(self.min_exponent - (self.precision - 1));
        let kept = if quantum <= exponent {
            // Exact on the grid; `kept * 2^quantum` below stays exact.
            significand << (exponent - quantum)
        } else {
            let shift = u32::try_from(quantum - exponent).expect("invariant: in range");
            if shift >= u128::BITS {
                0
            } else {
                let kept = significand >> shift;
                let tail = significand & ((1_u128 << shift) - 1);
                let half = 1_u128 << (shift - 1);
                if tail > half || (tail == half && kept & 1 == 1) {
                    kept + 1
                } else {
                    kept
                }
            }
        };
        if top > self.max_exponent + 1 {
            return sign * self.overflow();
        }
        // `kept` has at most `precision + 1` bits here.
        let magnitude = kept as f64 * pow2(quantum);
        if magnitude > self.max_finite() {
            sign * self.overflow()
        } else {
            sign * magnitude
        }
    }

    fn overflow(self) -> f64 {
        if self.has_infinity {
            f64::INFINITY
        } else {
            self.max_finite()
        }
    }
}

fn pow2(exponent: i32) -> f64 {
    if exponent < -1022 {
        f64::from_bits(1_u64 << (exponent + 1074))
    } else {
        f64::from_bits(u64::try_from(exponent + 1023).expect("invariant: in range") << 52)
    }
}

/// `(negative, significand, exponent)` of a finite nonzero `f64`.
fn decompose(value: f64) -> (bool, u128, i32) {
    let bits = value.to_bits();
    let field = i32::try_from((bits >> 52) & 0x7FF).expect("invariant: in range");
    let fraction = bits & ((1 << 52) - 1);
    let (significand, exponent) = if field == 0 {
        (fraction, -1074)
    } else {
        (fraction | (1 << 52), field - 1075)
    };
    (bits >> 63 == 1, u128::from(significand), exponent)
}

fn exact_product(value: f64, factor: f64, format: Format) -> f64 {
    if value == 0.0 {
        return if value.is_sign_negative() == factor.is_sign_negative() {
            0.0
        } else {
            -0.0
        };
    }
    let (value_negative, value_significand, value_exponent) = decompose(value);
    let (factor_negative, factor_significand, factor_exponent) = decompose(factor);
    format.round(
        value_negative != factor_negative,
        value_significand * factor_significand,
        value_exponent + factor_exponent,
    )
}

fn exact_quotient(value: f64, factor: f64, format: Format) -> f64 {
    if value == 0.0 {
        return if value.is_sign_negative() == factor.is_sign_negative() {
            0.0
        } else {
            -0.0
        };
    }
    // A finite nonzero stored value has a normal `f64` significand in
    // `[2^52, 2^53)`, so the lifted quotient has at least 72 bits: far more
    // than the `p + 2` a sticky bit needs.
    const LIFT: u32 = 72;
    let (value_negative, value_significand, value_exponent) = decompose(value);
    let (factor_negative, factor_significand, factor_exponent) = decompose(factor);
    let lifted = value_significand << LIFT;
    let quotient = lifted / factor_significand;
    let sticky = u128::from(!lifted.is_multiple_of(factor_significand));
    format.round(
        value_negative != factor_negative,
        (quotient << 1) | sticky,
        value_exponent - factor_exponent - i32::try_from(LIFT).expect("invariant: in range") - 1,
    )
}

/// A storage type under test with its oracle format.
struct Case<T> {
    name: &'static str,
    format: Format,
    values: Vec<T>,
}

#[derive(Default)]
struct Tally {
    checked: u64,
    mismatched: u64,
    first: Option<String>,
}

impl Tally {
    fn record(&mut self, matched: bool, describe: impl FnOnce() -> String) {
        self.checked += 1;
        if !matched {
            self.mismatched += 1;
            if self.first.is_none() {
                self.first = Some(describe());
            }
        }
    }

    fn assert_clean(&self, what: &str) {
        assert!(self.checked > 0, "{what}: nothing checked");
        let rate = self.mismatched as f64 / self.checked as f64;
        assert_eq!(
            self.mismatched,
            0,
            "{what}: {} of {} results ({:.3}%) are not the single rounding; first: {}",
            self.mismatched,
            self.checked,
            100.0 * rate,
            self.first.as_deref().unwrap_or("")
        );
    }
}

fn same(result: f64, expected: f64) -> bool {
    result.to_bits() == expected.to_bits()
}

fn sweep<T>(case: &Case<T>, factors: &[f64], tally: &mut Tally)
where
    T: FloatElement + UnitScalar + core::fmt::Debug,
{
    for &value in &case.values {
        let wide = value.to_f64();
        if !wide.is_finite() {
            continue;
        }
        for &factor in factors {
            let product = value.scale_by_factor(factor).to_f64();
            let expected = exact_product(wide, factor, case.format);
            tally.record(same(product, expected), || {
                format!(
                    "{}({wide:e}).scale_by_factor({factor:e}) = {product:e}, want {expected:e}",
                    case.name
                )
            });
            let quotient = value.divide_by_factor(factor).to_f64();
            let expected = exact_quotient(wide, factor, case.format);
            tally.record(same(quotient, expected), || {
                format!(
                    "{}({wide:e}).divide_by_factor({factor:e}) = {quotient:e}, want {expected:e}",
                    case.name
                )
            });
        }
    }
}

/// `SplitMix64`: a deterministic generator with no dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A positive or negative `f64` with a uniformly random significand and
    /// an exponent in `[-span, span]`.
    fn wide_factor(&mut self, span: i32) -> f64 {
        let bits = self.next();
        let modulus = u64::try_from(2 * span + 1).expect("invariant: in range");
        let exponent = i32::try_from(bits % modulus).expect("invariant: in range") - span;
        let fraction = self.next() & ((1 << 52) - 1);
        let sign = if bits >> 63 == 1 { -1.0 } else { 1.0 };
        sign * f64::from_bits((1023_u64 << 52) | fraction) * pow2(exponent)
    }

    /// A factor in `[1, 1.001]`, where rounding the factor first double rounds
    /// most often.
    fn near_one(&mut self) -> f64 {
        let unit = (self.next() >> 11) as f64 / (1_u64 << 53) as f64;
        1.0 + unit * 1.0e-3
    }
}

fn si_prefixes() -> Vec<f64> {
    (-24..=24)
        .flat_map(|k: i32| {
            let power = 10.0_f64.powi(k);
            [power, -power]
        })
        .collect()
}

fn factors(rng: &mut Rng, random: usize) -> Vec<f64> {
    let mut factors = si_prefixes();
    for _ in 0..random {
        factors.push(rng.wide_factor(60));
        factors.push(rng.near_one());
    }
    factors
}

fn all_bytes<T>(from_bits: fn(u8) -> T) -> Vec<T> {
    (0..=u8::MAX).map(from_bits).collect()
}

fn all_halves<T>(from_bits: fn(u16) -> T) -> Vec<T> {
    (0..=u16::MAX).map(from_bits).collect()
}

#[test]
fn oracle_formats_match_the_storage_types() {
    fn check<T: FloatElement>(name: &str, format: Format, max: T, min_subnormal: T) {
        assert_eq!(max.to_f64(), format.max_finite(), "{name} max");
        assert_eq!(
            min_subnormal.to_f64(),
            format.min_subnormal(),
            "{name} min subnormal"
        );
    }
    check("f32", F32_FORMAT, f32::MAX, f32::from_bits(1));
    check("F16", F16_FORMAT, F16(0x7BFF), F16(1));
    check("Bf16", BF16_FORMAT, Bf16(0x7F7F), Bf16(1));
    check("Bf8", BF8_FORMAT, Bf8(0x7B), Bf8(1));
    check("F8", F8_FORMAT, F8(0x77), F8(1));
    check("F4", F4_FORMAT, F4(0x6), F4(1));
    check("Bf4", BF4_FORMAT, Bf4(0x5), Bf4(1));
}

#[test]
fn issue_table_rows_round_once() {
    // F16(1000) / 1e5: the coefficient overflowed binary16 to +inf.
    let quotient = F16::from_f32(1000.0).divide_by_factor(1.0e5);
    assert_eq!(quotient.to_f64(), exact_quotient(1000.0, 1.0e5, F16_FORMAT));
    assert_eq!(quotient.to_bits(), 0x211F);
    // F16(10000) * 1e-8: the coefficient underflowed binary16 to zero.
    let product = F16::from_f32(10_000.0).scale_by_factor(1.0e-8);
    assert_eq!(
        product.to_f64(),
        exact_product(10_000.0, 1.0e-8, F16_FORMAT)
    );
    assert_eq!(product.to_bits(), 0x068E);
    // F8(100) / 1000: the coefficient saturated to 240, giving 0.40625.
    // E4M3 stores 100 as 96 (a tie between 96 and 104, to even), and
    // 96 / 1000 = 0.096 rounds to 0.09375; the stored 104 gives 0.1015625.
    let hundred = F8::from_f32(100.0);
    assert_eq!(hundred.to_f32(), 96.0);
    assert_eq!(hundred.divide_by_factor(1000.0).to_f32(), 0.093_75);
    assert_eq!(
        F8::from_f32(104.0).divide_by_factor(1000.0).to_f32(),
        0.101_562_5
    );
    // F8(0.125) * 1000: the coefficient saturated to 240, giving 30.
    assert_eq!(F8::from_f32(0.125).scale_by_factor(1000.0).to_f32(), 128.0);
}

#[test]
fn finite_only_overflow_saturates_only_when_the_true_result_does() {
    assert_eq!(F8::from_f32(0.5).scale_by_factor(1000.0).to_f32(), 240.0);
    assert_eq!(F8::from_f32(-0.5).scale_by_factor(1000.0).to_f32(), -240.0);
    assert_eq!(F8::from_f32(0.5).divide_by_factor(1.0e-3).to_f32(), 240.0);
    // F8(0.2) holds 0.203125; times 1000 is 203.125, in range, nearest 208.
    assert_eq!(F8::from_f32(0.2).scale_by_factor(1000.0).to_f32(), 208.0);
    assert_eq!(F4::from_f32(1.0).scale_by_factor(1.0e3).to_f32(), 8.0);
    assert_eq!(Bf4::from_f32(1.0).scale_by_factor(1.0e3).to_f32(), 3.0);
    assert_eq!(
        F16::from_f32(1.0).scale_by_factor(1.0e5).to_f32(),
        f32::INFINITY
    );
}

#[test]
fn special_values_follow_the_native_operators() {
    fn check<T>(name: &str)
    where
        T: FloatElement + UnitScalar + core::fmt::Debug,
    {
        let one = T::ONE;
        let zero = T::ZERO;
        let negative_zero = T::ZERO - T::ZERO;
        let negative_zero = if negative_zero.to_f64().is_sign_negative() {
            negative_zero
        } else {
            T::from_f64(-0.0)
        };
        // Division by zero is the native quotient by zero.
        assert_eq!(
            one.divide_by_factor(0.0).to_f64().to_bits(),
            (one / zero).to_f64().to_bits(),
            "{name} 1 / 0"
        );
        assert_eq!(
            one.divide_by_factor(-0.0).to_f64().to_bits(),
            (one / negative_zero).to_f64().to_bits(),
            "{name} 1 / -0"
        );
        assert!(zero.divide_by_factor(0.0).to_f64().is_nan(), "{name} 0 / 0");
        assert!(
            zero.scale_by_factor(f64::INFINITY).to_f64().is_nan(),
            "{name} 0 * inf"
        );
        assert!(
            one.scale_by_factor(f64::NAN).to_f64().is_nan(),
            "{name} 1 * NaN"
        );
        assert!(
            one.divide_by_factor(f64::NAN).to_f64().is_nan(),
            "{name} 1 / NaN"
        );
        // Signed zero.
        assert_eq!(
            zero.scale_by_factor(-1.0e3).to_f64().to_bits(),
            (-0.0_f64).to_bits(),
            "{name} 0 * -1e3"
        );
        assert_eq!(
            negative_zero.divide_by_factor(1.0e3).to_f64().to_bits(),
            (-0.0_f64).to_bits(),
            "{name} -0 / 1e3"
        );
        // A coefficient whose reciprocal overflows `f64` is still applied.
        let tiny = f64::from_bits(1);
        assert_eq!(
            one.divide_by_factor(tiny).to_f64(),
            one.scale_by_factor(f64::MAX).to_f64(),
            "{name} 1 / 2^-1074"
        );
        assert_eq!(
            one.divide_by_factor(f64::INFINITY).to_f64().to_bits(),
            0.0_f64.to_bits(),
            "{name} 1 / inf"
        );
        // Results far below the smallest subnormal round to signed zero.
        assert_eq!(
            one.scale_by_factor(-1.0e-300).to_f64().to_bits(),
            (-0.0_f64).to_bits(),
            "{name} 1 * -1e-300"
        );
    }
    check::<f32>("f32");
    check::<F32>("F32");
    check::<F16>("F16");
    check::<Bf16>("Bf16");
    check::<Bf8>("Bf8");
    check::<F8>("F8");
    check::<F4>("F4");
    check::<Bf4>("Bf4");

    // Infinity and NaN in the IEEE formats.
    assert_eq!(F16::INFINITY.scale_by_factor(1.0e-3), F16::INFINITY);
    assert_eq!(F16::INFINITY.divide_by_factor(-1.0e3), F16::NEG_INFINITY);
    assert!(F16::NAN.scale_by_factor(1.0).is_nan());
    assert!(f32::NAN.divide_by_factor(1.0).is_nan());
}

#[test]
fn byte_formats_round_once_exhaustively() {
    let mut rng = Rng(0x0285_0001);
    let factors = factors(&mut rng, 256);
    let mut tally = Tally::default();
    sweep(
        &Case {
            name: "F8",
            format: F8_FORMAT,
            values: all_bytes(F8),
        },
        &factors,
        &mut tally,
    );
    tally.assert_clean("F8");
    let mut tally = Tally::default();
    sweep(
        &Case {
            name: "F4",
            format: F4_FORMAT,
            values: all_bytes(F4),
        },
        &factors,
        &mut tally,
    );
    tally.assert_clean("F4");
    let mut tally = Tally::default();
    sweep(
        &Case {
            name: "Bf8",
            format: BF8_FORMAT,
            values: all_bytes(Bf8),
        },
        &factors,
        &mut tally,
    );
    tally.assert_clean("Bf8");
    let mut tally = Tally::default();
    sweep(
        &Case {
            name: "Bf4",
            format: BF4_FORMAT,
            values: all_bytes(Bf4),
        },
        &factors,
        &mut tally,
    );
    tally.assert_clean("Bf4");
}

#[test]
fn f16_rounds_once_for_every_value() {
    let mut rng = Rng(0x0285_0016);
    let factors = factors(&mut rng, 4);
    let mut tally = Tally::default();
    sweep(
        &Case {
            name: "F16",
            format: F16_FORMAT,
            values: all_halves(F16),
        },
        &factors,
        &mut tally,
    );
    tally.assert_clean("F16");
}

#[test]
fn bf16_rounds_once_for_every_value() {
    let mut rng = Rng(0x0285_0b16);
    let factors = factors(&mut rng, 4);
    let mut tally = Tally::default();
    sweep(
        &Case {
            name: "Bf16",
            format: BF16_FORMAT,
            values: all_halves(Bf16),
        },
        &factors,
        &mut tally,
    );
    tally.assert_clean("Bf16");
}

fn random_f32(rng: &mut Rng) -> f32 {
    loop {
        let value = f32::from_bits(u32::try_from(rng.next() >> 32).expect("invariant: in range"));
        if value.is_finite() {
            return value;
        }
    }
}

#[test]
fn binary32_rounds_once_on_random_operands() {
    let mut rng = Rng(0x0285_0032);
    let mut tally = Tally::default();
    for _ in 0..200_000 {
        let anywhere = random_f32(&mut rng);
        // A value in [1, 2), the issue's double-rounding sample.
        let unit = f32::from_bits(
            u32::try_from(rng.next() >> 41).expect("invariant: in range") | 0x3F80_0000,
        );
        for (value, factor) in [(anywhere, rng.wide_factor(120)), (unit, rng.near_one())] {
            let wide = f64::from(value);
            let expected = exact_product(wide, factor, F32_FORMAT);
            let product = value.scale_by_factor(factor);
            tally.record(same(f64::from(product), expected), || {
                format!("f32({wide:e}) * {factor:e} = {product:e}, want {expected:e}")
            });
            let wrapped = F32(value).scale_by_factor(factor).0;
            tally.record(same(f64::from(wrapped), expected), || {
                format!("F32({wide:e}) * {factor:e} = {wrapped:e}, want {expected:e}")
            });
            let expected = exact_quotient(wide, factor, F32_FORMAT);
            let quotient = value.divide_by_factor(factor);
            tally.record(same(f64::from(quotient), expected), || {
                format!("f32({wide:e}) / {factor:e} = {quotient:e}, want {expected:e}")
            });
            let wrapped = F32(value).divide_by_factor(factor).0;
            tally.record(same(f64::from(wrapped), expected), || {
                format!("F32({wide:e}) / {factor:e} = {wrapped:e}, want {expected:e}")
            });
        }
    }
    tally.assert_clean("f32/F32");
}

#[test]
fn binary32_si_prefixes_round_once() {
    let mut rng = Rng(0x0285_0033);
    let prefixes = si_prefixes();
    let mut tally = Tally::default();
    for _ in 0..20_000 {
        let value = random_f32(&mut rng);
        let wide = f64::from(value);
        for &factor in &prefixes {
            let expected = exact_product(wide, factor, F32_FORMAT);
            let product = value.scale_by_factor(factor);
            tally.record(same(f64::from(product), expected), || {
                format!("f32({wide:e}) * {factor:e} = {product:e}, want {expected:e}")
            });
            let expected = exact_quotient(wide, factor, F32_FORMAT);
            let quotient = value.divide_by_factor(factor);
            tally.record(same(f64::from(quotient), expected), || {
                format!("f32({wide:e}) / {factor:e} = {quotient:e}, want {expected:e}")
            });
        }
    }
    tally.assert_clean("f32 SI prefixes");
}

#[test]
fn complex32_components_round_once() {
    // The coefficient underflowed (1e-50) or overflowed (1e50) `f32`.
    let phasor = Complex32::new(1.0e30, -3.0e30);
    let scaled = phasor.scale_by_factor(1.0e-50);
    assert_eq!(
        f64::from(scaled.re),
        exact_product(f64::from(1.0e30_f32), 1.0e-50, F32_FORMAT)
    );
    assert_eq!(
        f64::from(scaled.im),
        exact_product(f64::from(-3.0e30_f32), 1.0e-50, F32_FORMAT)
    );
    assert!(scaled.re > 0.0 && scaled.im < 0.0);
    let divided = phasor.divide_by_factor(1.0e50);
    assert_eq!(
        f64::from(divided.re),
        exact_quotient(f64::from(1.0e30_f32), 1.0e50, F32_FORMAT)
    );
    assert_eq!(
        f64::from(divided.im),
        exact_quotient(f64::from(-3.0e30_f32), 1.0e50, F32_FORMAT)
    );

    let mut rng = Rng(0x0285_0c32);
    let mut tally = Tally::default();
    for _ in 0..100_000 {
        let re = random_f32(&mut rng);
        let im = random_f32(&mut rng);
        let factor = if rng.next() & 1 == 0 {
            rng.wide_factor(120)
        } else {
            rng.near_one()
        };
        let value = Complex32::new(re, im);
        let product = value.scale_by_factor(factor);
        let quotient = value.divide_by_factor(factor);
        for (component, result, expected) in [
            (
                "re *",
                product.re,
                exact_product(f64::from(re), factor, F32_FORMAT),
            ),
            (
                "im *",
                product.im,
                exact_product(f64::from(im), factor, F32_FORMAT),
            ),
            (
                "re /",
                quotient.re,
                exact_quotient(f64::from(re), factor, F32_FORMAT),
            ),
            (
                "im /",
                quotient.im,
                exact_quotient(f64::from(im), factor, F32_FORMAT),
            ),
        ] {
            tally.record(same(f64::from(result), expected), || {
                format!("Complex32({re:e}, {im:e}) {component} {factor:e} = {result:e}, want {expected:e}")
            });
        }
    }
    tally.assert_clean("Complex32");
}
