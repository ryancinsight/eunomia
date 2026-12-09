//! Exact evaluation of two products and one addend, with one final rounding.

use core::cmp::Ordering;

use crate::convert::SpecialValues;

use super::format::{
    decode_wide, infinity_wide, nan_wide, round_pack_wide, Class, Decoded, Significand,
};

/// Bit capacity of the largest product aligned with the smallest product,
/// plus two carry bits for the sum of three terms. This gives 66 limbs for
/// binary64 and 9 for binary32 and bfloat16.
pub(crate) const fn fused_limbs(exponent_bits: u32, fraction_bits: usize) -> usize {
    let exponent_fields = (1 << exponent_bits) - 1;
    (2 * (exponent_fields + fraction_bits)).div_ceil(64)
}

#[derive(Clone, Copy)]
struct Term {
    sign: bool,
    class: Class,
    significand: u128,
    exponent: i32,
}

impl Term {
    fn product(left: Decoded<u64>, right: Decoded<u64>, subtract: bool) -> Self {
        let class = match (left.class, right.class) {
            (Class::Nan, _)
            | (_, Class::Nan)
            | (Class::Zero, Class::Infinity)
            | (Class::Infinity, Class::Zero) => Class::Nan,
            (Class::Infinity, _) | (_, Class::Infinity) => Class::Infinity,
            (Class::Zero, _) | (_, Class::Zero) => Class::Zero,
            (Class::Finite, Class::Finite) => Class::Finite,
        };
        Self {
            sign: left.sign ^ right.sign ^ subtract,
            class,
            significand: u128::from(left.significand) * u128::from(right.significand),
            exponent: left.exponent + right.exponent,
        }
    }
}

#[inline]
pub(crate) fn fused_sum<
    P: SpecialValues,
    const E: u32,
    const M: u32,
    const LIMBS: usize,
    const SUBTRACT: bool,
    Bits: Copy + Into<u64> + TryFrom<u64>,
>(
    left: [Bits; 2],
    right: [Bits; 2],
    addend: Bits,
) -> Bits
where
    Bits::Error: core::fmt::Debug,
{
    let [left_first, left_second] = left.map(|bits| decode_wide::<P, E, M>(bits.into()));
    let [right_first, right_second] = right.map(|bits| decode_wide::<P, E, M>(bits.into()));
    let addend = decode_wide::<P, E, M>(addend.into());
    let terms = [
        Term::product(left_first, right_first, false),
        Term::product(left_second, right_second, SUBTRACT),
        Term {
            sign: addend.sign,
            class: addend.class,
            significand: u128::from(addend.significand),
            exponent: addend.exponent,
        },
    ];
    Bits::try_from(sum_terms::<P, E, M, LIMBS>(terms)).expect("invariant: encoding fits storage")
}

fn sum_terms<P: SpecialValues, const E: u32, const M: u32, const LIMBS: usize>(
    terms: [Term; 3],
) -> u64 {
    let mut infinity_sign = None;
    let mut low_exponent = i32::MAX;
    let mut high_exponent = i32::MIN;
    for term in &terms {
        match term.class {
            Class::Nan => return nan_wide::<P, E, M>(false),
            Class::Infinity => {
                if infinity_sign.is_some_and(|sign| sign != term.sign) {
                    return nan_wide::<P, E, M>(false);
                }
                infinity_sign = Some(term.sign);
            }
            Class::Finite => {
                let width = i32::try_from(u128::BITS - term.significand.leading_zeros())
                    .expect("invariant: significand width fits i32");
                low_exponent = low_exponent.min(term.exponent);
                high_exponent = high_exponent.max(term.exponent + width);
            }
            Class::Zero => {}
        }
    }
    if let Some(sign) = infinity_sign {
        return infinity_wide::<P, E, M>(sign);
    }
    if low_exponent == i32::MAX {
        let sign = terms.iter().all(|term| term.sign);
        return u64::from(sign) << (E + M);
    }

    // Two limbs cover nearby exponents in every format. Use the full
    // format-bounded accumulator only when the terms span a wider range.
    if LIMBS <= 2 || high_exponent - low_exponent <= 126 {
        let (negative, magnitude) = exact_sum::<2>(terms, low_exponent);
        round_pack_wide::<P, E, M, 2>(negative, magnitude, low_exponent)
    } else {
        wide_sum::<P, E, M, LIMBS>(terms, low_exponent)
    }
}

#[inline(never)]
fn wide_sum<P: SpecialValues, const E: u32, const M: u32, const LIMBS: usize>(
    terms: [Term; 3],
    exponent: i32,
) -> u64 {
    let (negative, magnitude) = exact_sum::<LIMBS>(terms, exponent);
    round_pack_wide::<P, E, M, LIMBS>(negative, magnitude, exponent)
}

fn exact_sum<const LIMBS: usize>(
    terms: [Term; 3],
    common_exponent: i32,
) -> (bool, Significand<LIMBS>) {
    let mut positive = Significand::ZERO;
    let mut negative = Significand::ZERO;
    for term in terms.iter().filter(|term| term.class == Class::Finite) {
        let shift = u32::try_from(term.exponent - common_exponent)
            .expect("invariant: common exponent is the smallest exponent");
        let magnitude = Significand::shifted(term.significand, shift);
        let sum = if term.sign {
            &mut negative
        } else {
            &mut positive
        };
        *sum = sum.add(magnitude);
    }
    match positive.cmp(&negative) {
        Ordering::Less => (true, negative.subtract(positive)),
        Ordering::Equal => (false, Significand::ZERO),
        Ordering::Greater => (false, positive.subtract(negative)),
    }
}

/// Finite complex quotient, with one destination rounding per component.
/// The existing fused-product accumulator supplies the exact cross products;
/// the quotient retains the integer remainder until the rounding decision.
/// Nonfinite inputs and zero divisors are left to the historical caller.
pub(crate) fn finite_complex_quotient<
    P: SpecialValues,
    const E: u32,
    const M: u32,
    const LIMBS: usize,
    Bits: Copy + Into<u64> + TryFrom<u64>,
>(
    operands: [Bits; 4],
) -> Option<[Bits; 2]>
where
    Bits::Error: core::fmt::Debug,
{
    let [a, b, c, d] = operands.map(|bits| decode_wide::<P, E, M>(bits.into()));
    if [a, b, c, d]
        .iter()
        .any(|term| !matches!(term.class, Class::Finite | Class::Zero))
        || (c.class == Class::Zero && d.class == Class::Zero)
    {
        return None;
    }
    let pairs = [
        [Term::product(a, c, false), Term::product(b, d, false)],
        [Term::product(b, c, false), Term::product(a, d, true)],
        [Term::product(c, c, false), Term::product(d, d, false)],
    ];
    // A three-limb accumulator handles nearby product exponents plus the
    // largest destination precision (53 bits) and remainder headroom.
    let result = compact_pairs::<P, E, M>(pairs).unwrap_or_else(|| {
        if pairs.iter().all(|pair| pair_span(*pair) <= 126) {
            quotient_pairs::<P, E, M, 3>(pairs)
        } else {
            quotient_pairs::<P, E, M, LIMBS>(pairs)
        }
    });
    Some(result.map(|bits| Bits::try_from(bits).expect("invariant: encoding fits storage")))
}

fn pair_span(pair: [Term; 2]) -> i32 {
    let mut low = i32::MAX;
    let mut high = i32::MIN;
    for term in pair.iter().filter(|term| term.class == Class::Finite) {
        low = low.min(term.exponent);
        let width = i32::try_from(u128::BITS - term.significand.leading_zeros())
            .expect("invariant: product width fits i32");
        high = high.max(term.exponent + width);
    }
    if low == i32::MAX {
        0
    } else {
        high - low
    }
}

fn exact_pair<const LIMBS: usize>(pair: [Term; 2]) -> (bool, Significand<LIMBS>, i32) {
    let exponent = pair
        .iter()
        .filter(|term| term.class == Class::Finite)
        .map(|term| term.exponent)
        .min();
    let Some(exponent) = exponent else {
        return (pair[0].sign && pair[1].sign, Significand::ZERO, 0);
    };
    let zero = Term {
        sign: true,
        class: Class::Zero,
        significand: 0,
        exponent: 0,
    };
    let (sign, magnitude) = exact_sum([pair[0], pair[1], zero], exponent);
    (sign, magnitude, exponent)
}

fn quotient_pairs<P: SpecialValues, const E: u32, const M: u32, const LIMBS: usize>(
    [real, imaginary, denominator]: [[Term; 2]; 3],
) -> [u64; 2] {
    let (_, denominator, den_exponent) = exact_pair::<LIMBS>(denominator);
    [real, imaginary].map(|pair| {
        let (sign, numerator, exponent) = exact_pair::<LIMBS>(pair);
        rounded_ratio::<P, E, M, LIMBS>(sign, numerator, denominator, exponent - den_exponent)
    })
}

/// Round the exact ratio to an integer multiple of the destination quantum.
/// The additional limb in the wide instantiation covers the normalization
/// shift (at most the destination precision plus two remainder bits).
fn rounded_ratio<P: SpecialValues, const E: u32, const M: u32, const LIMBS: usize>(
    sign: bool,
    numerator: Significand<LIMBS>,
    denominator: Significand<LIMBS>,
    scale: i32,
) -> u64 {
    let sign_bits = u64::from(sign) << (E + M);
    if numerator == Significand::ZERO {
        return sign_bits;
    }
    let bias = i32::try_from(1_u32 << (E - 1)).expect("invariant: bias fits i32") - 1;
    let minimum = 1 - bias;
    let fraction = i32::try_from(M).expect("invariant: mantissa width fits i32");
    let minimum_quantum = minimum - fraction;
    let shift = i32::try_from(numerator.bit_len()).expect("invariant: width fits i32")
        - i32::try_from(denominator.bit_len()).expect("invariant: width fits i32");
    let below = if shift >= 0 {
        numerator < denominator.shift_left(shift.unsigned_abs())
    } else {
        numerator.shift_left(shift.unsigned_abs()) < denominator
    };
    let exponent = shift + scale - i32::from(below);
    if exponent < minimum_quantum - 1 {
        return sign_bits;
    }
    if exponent > bias {
        return infinity_wide::<P, E, M>(sign);
    }
    let quantum = exponent.max(minimum) - fraction;
    let shift = scale - quantum;
    if let (Some(num), Some(den)) = (numerator.compact(), denominator.compact()) {
        if let Some(significand) = compact_quotient(num, den, shift) {
            return round_pack_wide::<P, E, M, 2>(
                sign,
                Significand::from_u128(u128::from(significand)),
                quantum,
            );
        }
    }
    let (mut remainder, divisor) = if shift >= 0 {
        (numerator.shift_left(shift.unsigned_abs()), denominator)
    } else {
        (numerator, denominator.shift_left(shift.unsigned_abs()))
    };
    let mut significand = 0_u64;
    for bit in (0..=M).rev() {
        let candidate = divisor.shift_left(bit);
        if remainder >= candidate {
            remainder = remainder.subtract(candidate);
            significand |= 1_u64 << bit;
        }
    }
    match remainder.add(remainder).cmp(&divisor) {
        Ordering::Greater => significand += 1,
        Ordering::Equal if significand & 1 != 0 => significand += 1,
        _ => {}
    }
    // The integer is already rounded to the destination grid; the existing
    // packer handles carry into the next exponent, signed zero and overflow.
    round_pack_wide::<P, E, M, 2>(
        sign,
        Significand::from_u128(u128::from(significand)),
        quantum,
    )
}

/// Round a compact exact ratio in hardware-sized quotient chunks. Each chunk
/// shifts a remainder smaller than the divisor, preserving every discarded
/// bit without a full-width per-bit long division. Wider ratios retain the
/// existing limb path.
#[inline]
fn compact_quotient(num: u128, den: u128, shift: i32) -> Option<u64> {
    let (mut numerator, mut divisor) = (num, den);
    let mut remaining = shift.unsigned_abs();
    if shift < 0 {
        if remaining > divisor.leading_zeros() {
            return None;
        }
        divisor <<= remaining;
        remaining = 0;
    } else if remaining <= numerator.leading_zeros() {
        numerator <<= remaining;
        remaining = 0;
    }
    // A narrow quotient uses one native integer division instead of the
    // software u128 division or the limb-by-limb quotient loop.
    if remaining == 0 {
        if let (Ok(n), Ok(d)) = (u64::try_from(numerator), u64::try_from(divisor)) {
            let quotient = n / d;
            let remainder = n % d;
            return Some(
                quotient
                    + u64::from(
                        remainder > d - remainder
                            || (remainder == d - remainder && quotient & 1 != 0),
                    ),
            );
        }
    }
    let capacity = divisor.leading_zeros();
    if remaining != 0 && capacity == 0 {
        return None;
    }
    let mut quotient = numerator / divisor;
    let mut remainder = numerator % divisor;
    while remaining != 0 {
        let chunk = remaining.min(capacity);
        remainder <<= chunk;
        quotient = (quotient << chunk) | (remainder / divisor);
        remainder %= divisor;
        remaining -= chunk;
    }
    // Compare against d-r rather than doubling r (which may overflow).
    let other = divisor - remainder;
    if remainder > other || (remainder == other && quotient & 1 != 0) {
        quotient += 1;
    }
    u64::try_from(quotient).ok()
}

/// Align two products directly in a register-sized accumulator. Only use this
/// route when both products and their possible carry fit; no low bits are lost.
#[inline]
fn compact_pair([left, right]: [Term; 2]) -> Option<(bool, u128, i32)> {
    if left.class == Class::Zero {
        if right.class == Class::Zero {
            return Some((left.sign && right.sign, 0, 0));
        }
        return Some((right.sign, right.significand, right.exponent));
    }
    if right.class == Class::Zero {
        return Some((left.sign, left.significand, left.exponent));
    }
    let exponent = left.exponent.min(right.exponent);
    let ls = (left.exponent - exponent).unsigned_abs();
    let rs = (right.exponent - exponent).unsigned_abs();
    if ls >= left.significand.leading_zeros() || rs >= right.significand.leading_zeros() {
        return None;
    }
    let l = left.significand << ls;
    let r = right.significand << rs;
    if left.sign == right.sign {
        Some((left.sign, l + r, exponent))
    } else {
        match l.cmp(&r) {
            Ordering::Less => Some((right.sign, r - l, exponent)),
            Ordering::Equal => Some((false, 0, exponent)),
            Ordering::Greater => Some((left.sign, l - r, exponent)),
        }
    }
}

#[inline]
fn compact_pairs<P: SpecialValues, const E: u32, const M: u32>(
    [real, imaginary, denominator]: [[Term; 2]; 3],
) -> Option<[u64; 2]> {
    let (_, den, de) = compact_pair(denominator)?;
    let component = |pair| {
        let (sign, num, ne) = compact_pair(pair)?;
        compact_ratio::<P, E, M>(sign, num, den, ne - de)
    };
    Some([component(real)?, component(imaginary)?])
}

#[inline]
fn compact_ratio<P: SpecialValues, const E: u32, const M: u32>(
    sign: bool,
    num: u128,
    den: u128,
    scale: i32,
) -> Option<u64> {
    let sign_bits = u64::from(sign) << (E + M);
    if num == 0 {
        return Some(sign_bits);
    }
    let bias = i32::try_from(1_u32 << (E - 1)).expect("invariant: bias fits i32") - 1;
    let minimum = 1 - bias;
    let fraction = i32::try_from(M).expect("invariant: fraction fits i32");
    let shift = i32::try_from(num.ilog2()).expect("invariant: width fits i32")
        - i32::try_from(den.ilog2()).expect("invariant: width fits i32");
    let below = if shift >= 0 {
        num < (den << shift.unsigned_abs())
    } else {
        (num << shift.unsigned_abs()) < den
    };
    let exponent = shift + scale - i32::from(below);
    if exponent < minimum - fraction - 1 {
        return Some(sign_bits);
    }
    if exponent > bias {
        return Some(infinity_wide::<P, E, M>(sign));
    }
    let quantum = exponent.max(minimum) - fraction;
    let significand = compact_quotient(num, den, scale - quantum)?;
    Some(round_pack_wide::<P, E, M, 2>(
        sign,
        Significand::from_u128(u128::from(significand)),
        quantum,
    ))
}
