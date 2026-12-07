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
