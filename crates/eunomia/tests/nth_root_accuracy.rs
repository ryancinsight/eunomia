//! Regression for #282: `FloatElement::nth_root` is faithfully rounded.
//!
//! The root was `pow(|x|, fl(1/n))`, whose relative error is about
//! `|ln root|·2^-p`: 118 ulp for `f64` `nth_root(2^1020, 3)` and 15 ulp on the
//! `f32` path, and perfect cubes such as `3^39` disagreed with `cbrt`.
//!
//! Three oracles, none of which uses the implementation under test:
//!
//! * exact powers `x = (m·2^k)^n` (or `x` the correctly rounded value of that
//!   power), whose root is the representable `m·2^k`;
//! * an exact big-integer comparison of `pred(y)^n`, `x` and `succ(y)^n`, which
//!   holds exactly when `y` is one of the two values bracketing the root;
//! * for degrees past `2^24`, the same bracket compared through logarithms,
//!   whose rounding error is far below the gap between the bracket's ends.

use core::cmp::Ordering;
use eunomia::{FloatElement, F32, F64};

/// The binary interchange formats under test, by their encoding.
trait Binary: Copy + PartialEq + core::fmt::Debug {
    /// Significand precision, the hidden bit included.
    const PRECISION: u32;
    /// Exponent field width.
    const EXPONENT_BITS: u32;
    fn bits(self) -> u64;
    fn from_bits(bits: u64) -> Self;
    /// Round an integer to nearest, ties to even.
    fn from_u128(value: u128) -> Self;
    fn ln(self) -> f64;
    fn cbrt(self) -> Self;
}

impl Binary for f64 {
    const PRECISION: u32 = 53;
    const EXPONENT_BITS: u32 = 11;
    fn bits(self) -> u64 {
        self.to_bits()
    }
    fn from_bits(bits: u64) -> Self {
        f64::from_bits(bits)
    }
    fn from_u128(value: u128) -> Self {
        value as f64
    }
    fn ln(self) -> f64 {
        f64::ln(self)
    }
    fn cbrt(self) -> Self {
        FloatElement::cbrt(self)
    }
}

impl Binary for f32 {
    const PRECISION: u32 = 24;
    const EXPONENT_BITS: u32 = 8;
    fn bits(self) -> u64 {
        u64::from(self.to_bits())
    }
    fn from_bits(bits: u64) -> Self {
        f32::from_bits(u32::try_from(bits).expect("binary32 encoding"))
    }
    fn from_u128(value: u128) -> Self {
        value as f32
    }
    fn ln(self) -> f64 {
        f64::from(self).ln()
    }
    fn cbrt(self) -> Self {
        FloatElement::cbrt(self)
    }
}

const fn fraction_bits<T: Binary>() -> u32 {
    T::PRECISION - 1
}

const fn bias<T: Binary>() -> i64 {
    (1 << (T::EXPONENT_BITS - 1)) - 1
}

const fn sign_bit<T: Binary>() -> u64 {
    1 << (T::PRECISION - 1 + T::EXPONENT_BITS)
}

/// `(significand, exponent)` with `x = significand·2^exponent` exactly, for a
/// positive finite nonzero `x`.
fn decompose<T: Binary>(x: T) -> (u64, i64) {
    let bits = x.bits();
    assert!(bits & sign_bit::<T>() == 0, "{x:?} is not positive");
    let fraction = bits & ((1 << fraction_bits::<T>()) - 1);
    let biased = (bits >> fraction_bits::<T>()) as i64;
    assert!(
        biased < (1 << T::EXPONENT_BITS) - 1 && bits != 0,
        "{x:?} is not finite and nonzero"
    );
    let least = 1 - bias::<T>() - i64::from(fraction_bits::<T>());
    if biased == 0 {
        (fraction, least)
    } else {
        (fraction | (1 << fraction_bits::<T>()), least + biased - 1)
    }
}

/// The positive value `significand·2^exponent`, when it is representable
/// exactly (normal or subnormal, finite).
fn compose<T: Binary>(mut significand: u64, mut exponent: i64) -> Option<T> {
    assert!(significand != 0);
    while significand >= 1 << T::PRECISION {
        if significand & 1 != 0 {
            return None;
        }
        significand >>= 1;
        exponent += 1;
    }
    while significand < 1 << fraction_bits::<T>() {
        significand <<= 1;
        exponent -= 1;
    }
    let biased = exponent + i64::from(fraction_bits::<T>()) + bias::<T>();
    if biased >= (1 << T::EXPONENT_BITS) - 1 {
        return None;
    }
    if biased >= 1 {
        let fraction = significand & ((1 << fraction_bits::<T>()) - 1);
        return Some(T::from_bits(
            ((biased as u64) << fraction_bits::<T>()) | fraction,
        ));
    }
    let shift = 1 - biased;
    if shift >= 64 || significand & ((1 << shift) - 1) != 0 {
        return None;
    }
    Some(T::from_bits(significand >> shift))
}

fn is_subnormal<T: Binary>(x: T) -> bool {
    (x.bits() & !sign_bit::<T>()) >> fraction_bits::<T>() == 0
}

fn negate<T: Binary>(x: T) -> T {
    T::from_bits(x.bits() ^ sign_bit::<T>())
}

/// Distance in units in the last place between two positive finite values.
fn ulps<T: Binary>(a: T, b: T) -> u64 {
    a.bits().abs_diff(b.bits())
}

// ── Exact big-integer comparison ──

/// Little-endian base-2^64 natural number.
#[derive(Clone)]
struct Natural(Vec<u64>);

impl Natural {
    fn from_u64(value: u64) -> Self {
        Self(vec![value])
    }

    fn multiply_small(&mut self, factor: u64) {
        let mut carry = 0_u128;
        for limb in &mut self.0 {
            let wide = u128::from(*limb) * u128::from(factor) + carry;
            *limb = wide as u64;
            carry = wide >> 64;
        }
        if carry != 0 {
            self.0.push(carry as u64);
        }
    }

    fn power(base: u64, exponent: u32) -> Self {
        let mut value = Self::from_u64(1);
        for _ in 0..exponent {
            value.multiply_small(base);
        }
        value
    }

    fn shifted_left(&self, bits: u64) -> Self {
        let limbs = usize::try_from(bits / 64).expect("shift fits usize");
        let rest = bits % 64;
        let mut out = vec![0_u64; limbs];
        let mut carry = 0_u64;
        for &limb in &self.0 {
            if rest == 0 {
                out.push(limb);
            } else {
                out.push((limb << rest) | carry);
                carry = limb >> (64 - rest);
            }
        }
        out.push(carry);
        Self(out)
    }

    fn compare(&self, other: &Self) -> Ordering {
        let significant = |v: &Self| v.0.iter().rposition(|&limb| limb != 0).map_or(0, |i| i + 1);
        let (a, b) = (significant(self), significant(other));
        a.cmp(&b).then_with(|| {
            for i in (0..a).rev() {
                match self.0[i].cmp(&other.0[i]) {
                    Ordering::Equal => {}
                    unequal => return unequal,
                }
            }
            Ordering::Equal
        })
    }
}

/// Compares `(y_significand·2^y_exponent)^n` with `x_significand·2^x_exponent`
/// exactly.
fn compare_power(y: (u64, i64), n: u32, x: (u64, i64)) -> Ordering {
    let power = Natural::power(y.0, n);
    let value = Natural::from_u64(x.0);
    let shift = y.1 * i64::from(n) - x.1;
    if shift >= 0 {
        power.shifted_left(shift.unsigned_abs()).compare(&value)
    } else {
        power.compare(&value.shifted_left(shift.unsigned_abs()))
    }
}

/// Asserts `pred(y)^n < x < succ(y)^n` for a positive finite `x`: `y` is one of
/// the two values bracketing the exact root, so within one ulp of it, and
/// equal to it when it is representable.
fn assert_faithful<T: Binary>(x: T, n: u32, y: T, label: &str) {
    let (_, _) = decompose(y);
    let below = T::from_bits(y.bits() - 1);
    let above = T::from_bits(y.bits() + 1);
    let target = decompose(x);
    assert_eq!(
        compare_power(decompose(below), n, target),
        Ordering::Less,
        "{label}: nth_root({x:?}, {n}) = {y:?} is more than one ulp high"
    );
    assert_eq!(
        compare_power(decompose(above), n, target),
        Ordering::Greater,
        "{label}: nth_root({x:?}, {n}) = {y:?} is more than one ulp low"
    );
}

// ── Exact powers ──

/// Odd bases `m` of the roots `m·2^k`: `1` gives the powers of two, the rest
/// give powers that need more significand bits than the format has, so `x` is
/// the correctly rounded power and the root is still `m·2^k` (the rounding
/// moves the root by at most `1/n` of its ulp).
const BASES: [u64; 22] = [
    1, 3, 5, 7, 9, 11, 13, 15, 17, 19, 23, 27, 31, 33, 99, 127, 255, 257, 1001, 4095, 65_535,
    1_594_323,
];

/// Sweeps `x = (m·2^k)^n` over every `k` that keeps `x` in range. Returns the
/// worst ulp error with its case, and the first case where the root of `-x`
/// (odd `n`) is not `-root(x)` or the root (`n = 3`) is not `cbrt(x)`.
fn sweep_exact_powers<T: Binary>(root: impl Fn(T, u32) -> T) -> ((u64, String), Option<String>) {
    let mut worst = (0, String::new());
    let mut mismatch = None;
    for n in 3..=40_u32 {
        for &m in &BASES {
            let Some(exact) = u128::from(m).checked_pow(n).filter(|&p| p < 1 << 127) else {
                continue;
            };
            let rounded = T::from_u128(exact);
            let (significand, exponent) = decompose(rounded);
            // `m` is odd, so its power is odd and exact only below `2^p`.
            let is_exact = exact < 1 << T::PRECISION;
            let span = 1200 / i64::from(n) + 1;
            for k in -span..=span {
                let Some(x) = compose::<T>(significand, exponent + k * i64::from(n)) else {
                    continue;
                };
                // A rounded power scaled into the subnormal range rounds twice.
                if !is_exact && is_subnormal(x) {
                    continue;
                }
                let Some(expected) = compose::<T>(m, k) else {
                    continue;
                };
                let got = root(x, n);
                let case = format!("nth_root({x:?}, {n}) = {got:?}, root {expected:?}");
                let error = if got.bits() & sign_bit::<T>() == 0 {
                    ulps(got, expected)
                } else {
                    u64::MAX
                };
                if error > worst.0 {
                    worst = (error, case.clone());
                }
                let negative = root(negate(x), n);
                if n % 2 == 1 && negative != negate(got) {
                    mismatch.get_or_insert(format!("{case}; root of -x is {negative:?}"));
                }
                if n == 3 && got != x.cbrt() {
                    mismatch.get_or_insert(format!("{case}; cbrt is {:?}", x.cbrt()));
                }
            }
        }
    }
    (worst, mismatch)
}

fn assert_exact_powers<T: Binary>(label: &str, root: impl Fn(T, u32) -> T) {
    let ((error, case), mismatch) = sweep_exact_powers(root);
    assert_eq!(error, 0, "{label}: worst error {error} ulp at {case}");
    assert_eq!(mismatch, None, "{label}");
}

#[test]
fn f64_exact_powers_are_exact() {
    assert_exact_powers::<f64>("f64", FloatElement::nth_root);
}

#[test]
fn f64_wrapper_exact_powers_are_exact() {
    assert_exact_powers::<f64>("F64", |x, n| F64(x).nth_root(n).0);
}

#[test]
fn f32_exact_powers_are_exact() {
    assert_exact_powers::<f32>("f32", FloatElement::nth_root);
}

#[test]
fn f32_wrapper_exact_powers_are_exact() {
    assert_exact_powers::<f32>("F32", |x, n| F32(x).nth_root(n).0);
}

/// The cases quoted in #282, against `cbrt` and the exact root.
#[test]
fn issue_282_cases() {
    let x = 2_f64.powi(1020);
    assert_eq!(FloatElement::nth_root(x, 3), 2_f64.powi(340));
    assert_eq!(F64(x).nth_root(3).0, 2_f64.powi(340));
    assert_eq!(FloatElement::nth_root(2_f32.powi(126), 3), 2_f32.powi(42));
    assert_eq!(F32(2_f32.powi(126)).nth_root(3).0, 2_f32.powi(42));
    for c in [1_594_323_f64, 1_628_413_597_910_449_f64] {
        let cube = c * c * c;
        assert_eq!(FloatElement::nth_root(cube, 3), c, "nth_root({cube:e}, 3)");
        assert_eq!(FloatElement::nth_root(cube, 3), FloatElement::cbrt(cube));
        assert_eq!(FloatElement::nth_root(-cube, 3), -c);
    }
}

// ── Arbitrary inputs ──

/// `xorshift64*`: a fixed, dependency-free stream of test inputs.
struct Stream(u64);

impl Stream {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A positive finite nonzero value, uniform over encodings, with one draw
    /// in eight forced subnormal.
    fn positive<T: Binary>(&mut self) -> T {
        loop {
            let raw = self.next();
            let mut bits = raw & (sign_bit::<T>() - 1);
            if raw >> 61 == 0 {
                bits &= (1 << fraction_bits::<T>()) - 1;
            }
            let x = T::from_bits(bits);
            if bits != 0 && bits >> fraction_bits::<T>() != (1 << T::EXPONENT_BITS) - 1 {
                return x;
            }
        }
    }
}

fn degrees() -> impl Iterator<Item = (u32, usize)> {
    (2..=48)
        .map(|n| (n, 160))
        .chain([64, 97, 128, 255].map(|n| (n, 40)))
        .chain([1000, 1001].map(|n| (n, 6)))
}

fn assert_faithful_on_arbitrary_inputs<T: Binary>(label: &str, root: impl Fn(T, u32) -> T) {
    let mut stream = Stream(0x9E37_79B9_7F4A_7C15);
    for (n, samples) in degrees() {
        for _ in 0..samples {
            let x = stream.positive::<T>();
            let y = root(x, n);
            assert_faithful(x, n, y, label);
            if n % 2 == 1 {
                assert_eq!(root(negate(x), n), negate(y), "{label}: odd root of -{x:?}");
            }
        }
    }
}

#[test]
fn f64_is_faithful_on_arbitrary_inputs() {
    assert_faithful_on_arbitrary_inputs::<f64>("f64", FloatElement::nth_root);
    assert_faithful_on_arbitrary_inputs::<f64>("F64", |x, n| F64(x).nth_root(n).0);
}

#[test]
fn f32_is_faithful_on_arbitrary_inputs() {
    assert_faithful_on_arbitrary_inputs::<f32>("f32", FloatElement::nth_root);
    assert_faithful_on_arbitrary_inputs::<f32>("F32", |x, n| F32(x).nth_root(n).0);
}

/// Degrees too large for the big-integer bracket. Taking logarithms,
/// `n·ln pred(y) < ln x < n·ln succ(y)`; the two ends are at least
/// `n·2^-53 ≥ 2^-29` apart, while each side is computed to within `2^-41`
/// (`|ln x| ≤ 745`, `ln` within an ulp). The tolerance `2^-40` therefore
/// admits a result at most a small fraction of an ulp beyond faithful.
fn assert_bracketed_for_large_degrees<T: Binary>(label: &str, root: impl Fn(T, u32) -> T) {
    let tolerance = 2_f64.powi(-40);
    let mut stream = Stream(0xD1B5_4A32_D192_ED03);
    for n in [
        (1 << 24) + 1,
        1 << 31,
        (1 << 31) + 1,
        u32::MAX - 1,
        u32::MAX,
    ] {
        for _ in 0..400 {
            let x = stream.positive::<T>();
            let y = root(x, n);
            let (_, _) = decompose(y);
            let below = f64::from(n) * T::from_bits(y.bits() - 1).ln();
            let above = f64::from(n) * T::from_bits(y.bits() + 1).ln();
            let target = x.ln();
            assert!(
                below < target + tolerance && target - tolerance < above,
                "{label}: nth_root({x:?}, {n}) = {y:?} is not bracketed"
            );
        }
    }
}

#[test]
fn large_degrees_are_faithful() {
    assert_bracketed_for_large_degrees::<f64>("f64", FloatElement::nth_root);
    assert_bracketed_for_large_degrees::<f64>("F64", |x, n| F64(x).nth_root(n).0);
    assert_bracketed_for_large_degrees::<f32>("f32", FloatElement::nth_root);
    assert_bracketed_for_large_degrees::<f32>("F32", |x, n| F32(x).nth_root(n).0);
}
