//! Exact bit decoding and one-rounding encoding for binary formats.
//!
//! A finite value is `(-1)^sign * significand * 2^exponent`. Addition aligns
//! those integer significands exactly; multiplication uses their exact
//! product; division rounds an integer quotient. `round_pack` performs the
//! sole destination rounding using nearest, ties-to-even, the mode specified
//! by Berkeley `SoftFloat` §6.1:
//! <https://www.jhauser.us/arithmetic/SoftFloat-3/doc/SoftFloat.html>.
//!
//! Bfloat16 spans base exponents -133 through 120, a gap of 253 bits, and has
//! at most 8 significand bits. An exact aligned sum therefore needs at most
//! 261 bits. Five u64 limbs provide 320 stack bits; the other shipped formats
//! have smaller exponent gaps. Products have at most 22 significant bits.

use crate::convert::SpecialValues;

pub(super) type ExactSignificand = Significand<5>;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Zero,
    Finite,
    Infinity,
    Nan,
}

#[derive(Clone, Copy)]
pub(super) struct Decoded<Bits = u32> {
    pub(super) sign: bool,
    pub(super) class: Class,
    pub(super) significand: Bits,
    pub(super) exponent: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Significand<const LIMBS: usize>([u64; LIMBS]);

impl<const LIMBS: usize> Significand<LIMBS> {
    pub(super) const ZERO: Self = Self([0; LIMBS]);

    pub(super) fn from_shifted(value: u32, shift: u32) -> Self {
        Self::shifted(u128::from(value), shift)
    }

    /// The magnitude whose little-endian 64-bit words are `words`.
    pub(super) const fn from_words(words: [u64; LIMBS]) -> Self {
        Self(words)
    }

    pub(super) fn from_u128(value: u128) -> Self {
        Self::shifted(value, 0)
    }

    pub(super) fn shifted(value: u128, shift: u32) -> Self {
        if value == 0 {
            return Self::ZERO;
        }
        let word = usize::try_from(shift / u64::BITS).expect("invariant: limb index fits usize");
        let bit = shift % u64::BITS;
        let low = u64::try_from(value & u128::from(u64::MAX))
            .expect("invariant: masked low limb fits u64");
        let high = u64::try_from(value >> u64::BITS).expect("invariant: high limb fits u64");
        let mut words = [0; LIMBS];
        words[word] = low << bit;
        if let Some(next) = words.get_mut(word + 1) {
            *next = (high << bit) | low.checked_shr(u64::BITS - bit).unwrap_or(0);
        }
        if let Some(next) = words.get_mut(word + 2) {
            *next = high.checked_shr(u64::BITS - bit).unwrap_or(0);
        }
        Self(words)
    }

    /// Multiply an exact significand by one word. Callers bound the capacity
    /// so the product fits in the existing limbs.
    pub(super) fn multiply_word(&mut self, factor: u64) {
        let mut carry = 0_u128;
        for word in &mut self.0 {
            let product = u128::from(*word) * u128::from(factor) + carry;
            *word = u64::try_from(product & u128::from(u64::MAX))
                .expect("invariant: masked limb fits u64");
            carry = product >> u64::BITS;
        }
        debug_assert!(
            carry == 0,
            "significand multiplication exceeded its limb capacity"
        );
    }

    /// Shift an exact magnitude left. Callers reserve sufficient headroom.
    pub(super) fn shift_left(self, shift: u32) -> Self {
        let words = usize::try_from(shift / u64::BITS).expect("invariant: limb index fits usize");
        let bits = shift % u64::BITS;
        let mut result = [0; LIMBS];
        for (index, word) in self.0.iter().copied().enumerate() {
            if let Some(target) = result.get_mut(index + words) {
                *target |= word << bits;
            }
            if bits != 0 {
                if let Some(target) = result.get_mut(index + words + 1) {
                    *target |= word >> (u64::BITS - bits);
                }
            }
        }
        Self(result)
    }

    /// Return the exact compact magnitude if it fits in two limbs.
    pub(super) fn compact(self) -> Option<u128> {
        if self.0.iter().skip(2).any(|word| *word != 0) {
            return None;
        }
        let low = self.0.first().copied().unwrap_or(0);
        let high = self.0.get(1).copied().unwrap_or(0);
        Some(u128::from(low) | (u128::from(high) << 64))
    }

    pub(super) fn bit_len(self) -> u32 {
        self.0
            .iter()
            .rposition(|word| *word != 0)
            .map_or(0, |index| {
                u32::try_from(index).expect("invariant: limb index fits u32") * u64::BITS
                    + (u64::BITS - self.0[index].leading_zeros())
            })
    }

    fn bit(self, index: u32) -> bool {
        let word = usize::try_from(index / u64::BITS).expect("invariant: bit index fits usize");
        self.0
            .get(word)
            .is_some_and(|value| *value & (1 << (index % u64::BITS)) != 0)
    }

    fn any_below(self, exclusive: u32) -> bool {
        let whole = usize::try_from(exclusive / u64::BITS)
            .expect("invariant: rounded shift fits usize")
            .min(LIMBS);
        if self.0.iter().take(whole).any(|word| *word != 0) {
            return true;
        }
        let partial = exclusive % u64::BITS;
        whole < LIMBS && partial != 0 && self.0[whole] & ((1 << partial) - 1) != 0
    }

    fn shifted_low(self, shift: u32) -> u64 {
        let word = usize::try_from(shift / u64::BITS).expect("invariant: rounded shift fits usize");
        if word >= LIMBS {
            return 0;
        }
        let bit = shift % u64::BITS;
        if bit == 0 {
            self.0[word]
        } else {
            let upper = if word + 1 < LIMBS {
                self.0[word + 1] << (u64::BITS - bit)
            } else {
                0
            };
            (self.0[word] >> bit) | upper
        }
    }

    pub(super) fn rounded_shift_right(self, shift: u32) -> u64 {
        let kept = self.shifted_low(shift);
        if shift == 0 {
            return kept;
        }
        let guard = self.bit(shift - 1);
        let sticky = self.any_below(shift - 1);
        if guard && (sticky || kept & 1 != 0) {
            kept + 1
        } else {
            kept
        }
    }

    pub(super) fn add(self, rhs: Self) -> Self {
        let mut result = [0; LIMBS];
        let mut carry = false;
        for (index, output) in result.iter_mut().enumerate() {
            let (sum, first_carry) = self.0[index].overflowing_add(rhs.0[index]);
            let (sum, second_carry) = sum.overflowing_add(u64::from(carry));
            *output = sum;
            carry = first_carry || second_carry;
        }
        Self(result)
    }

    pub(super) fn subtract(self, rhs: Self) -> Self {
        let mut result = [0; LIMBS];
        let mut borrow = false;
        for (index, output) in result.iter_mut().enumerate() {
            let (difference, first_borrow) = self.0[index].overflowing_sub(rhs.0[index]);
            let (difference, second_borrow) = difference.overflowing_sub(u64::from(borrow));
            *output = difference;
            borrow = first_borrow || second_borrow;
        }
        Self(result)
    }
}

impl<const LIMBS: usize> Ord for Significand<LIMBS> {
    fn cmp(&self, rhs: &Self) -> core::cmp::Ordering {
        self.0.iter().rev().cmp(rhs.0.iter().rev())
    }
}

impl<const LIMBS: usize> PartialOrd for Significand<LIMBS> {
    fn partial_cmp(&self, rhs: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(rhs))
    }
}

/// Decode a bit pattern into its exact sign, class, significand, and exponent.
pub(super) fn decode<P: SpecialValues, const E: u32, const M: u32>(bits: u32) -> Decoded {
    let decoded = decode_wide::<P, E, M>(u64::from(bits));
    Decoded {
        sign: decoded.sign,
        class: decoded.class,
        significand: u32::try_from(decoded.significand)
            .expect("invariant: reduced significand fits u32"),
        exponent: decoded.exponent,
    }
}

pub(super) fn decode_wide<P: SpecialValues, const E: u32, const M: u32>(bits: u64) -> Decoded<u64> {
    let sign = bits & sign_bits::<E, M>(true) != 0;
    let exponent = (bits >> M) & u64::from(all_exponents::<E>());
    let mantissa = bits & mantissa_mask::<M>();
    let all_exponents = u64::from(all_exponents::<E>());
    let bias = i32::try_from(1_u32 << (E - 1)).expect("invariant: exponent bias fits i32") - 1;

    if exponent == all_exponents {
        let class = if P::HAS_INFINITY && mantissa == 0 {
            Class::Infinity
        } else {
            Class::Nan
        };
        return Decoded {
            sign,
            class,
            significand: 0,
            exponent: 0,
        };
    }
    if exponent == 0 {
        if mantissa == 0 {
            return Decoded {
                sign,
                class: Class::Zero,
                significand: 0,
                exponent: 0,
            };
        }
        return Decoded {
            sign,
            class: Class::Finite,
            significand: mantissa,
            exponent: 1 - bias - i32::try_from(M).expect("invariant: mantissa width fits i32"),
        };
    }
    Decoded {
        sign,
        class: Class::Finite,
        significand: (1 << M) | mantissa,
        exponent: i32::try_from(exponent).expect("invariant: encoded exponent fits i32")
            - bias
            - i32::try_from(M).expect("invariant: mantissa width fits i32"),
    }
}

fn sign_bits<const E: u32, const M: u32>(sign: bool) -> u64 {
    u64::from(sign) << (E + M)
}

fn all_exponents<const E: u32>() -> u32 {
    (1 << E) - 1
}

fn mantissa_mask<const M: u32>() -> u64 {
    (1_u64 << M) - 1
}

pub(super) fn zero<const E: u32, const M: u32>(sign: bool) -> u32 {
    reduced_bits(sign_bits::<E, M>(sign))
}

pub(super) fn nan<P: SpecialValues, const E: u32, const M: u32>(sign: bool) -> u32 {
    reduced_bits(nan_wide::<P, E, M>(sign))
}

pub(super) fn nan_wide<P: SpecialValues, const E: u32, const M: u32>(sign: bool) -> u64 {
    let payload = if P::HAS_INFINITY {
        1 << M.saturating_sub(1)
    } else {
        mantissa_mask::<M>()
    };
    sign_bits::<E, M>(sign) | (u64::from(all_exponents::<E>()) << M) | payload
}

fn max_finite<const E: u32, const M: u32>(sign: bool) -> u64 {
    sign_bits::<E, M>(sign) | (u64::from(all_exponents::<E>() - 1) << M) | mantissa_mask::<M>()
}

pub(super) fn encode_infinity_result<P: SpecialValues, const E: u32, const M: u32>(
    sign: bool,
) -> u32 {
    reduced_bits(infinity_wide::<P, E, M>(sign))
}

pub(super) fn infinity_wide<P: SpecialValues, const E: u32, const M: u32>(sign: bool) -> u64 {
    if P::HAS_INFINITY {
        sign_bits::<E, M>(sign) | (u64::from(all_exponents::<E>()) << M)
    } else {
        max_finite::<E, M>(sign)
    }
}

fn reduced_bits(bits: u64) -> u32 {
    u32::try_from(bits).expect("invariant: encoded reduced format fits u32")
}

/// Encode an exact magnitude, applying one nearest-ties-to-even rounding step.
///
/// Underflow returns signed zero or the smallest normal/subnormal encoding;
/// overflow uses the result prescribed by the special-value representation.
pub(super) fn round_pack<P: SpecialValues, const E: u32, const M: u32>(
    sign: bool,
    magnitude: ExactSignificand,
    exponent: i32,
) -> u32 {
    reduced_bits(round_pack_wide::<P, E, M, 5>(sign, magnitude, exponent))
}

/// Round an exact magnitude to nearest, ties to even. Keep the sign on
/// underflow and apply the format's special-value policy on overflow.
pub(super) fn round_pack_wide<P: SpecialValues, const E: u32, const M: u32, const LIMBS: usize>(
    sign: bool,
    magnitude: Significand<LIMBS>,
    exponent: i32,
) -> u64 {
    let sign_bits = sign_bits::<E, M>(sign);
    let bit_len = magnitude.bit_len();
    if bit_len == 0 {
        return sign_bits;
    }

    let bias = i32::try_from(1_u32 << (E - 1)).expect("invariant: exponent bias fits i32") - 1;
    let all_exponents = all_exponents::<E>();
    let minimum_normal = 1 - bias;
    let maximum_normal =
        i32::try_from(all_exponents).expect("invariant: exponent field fits i32") - 1 - bias;
    let precision = M + 1;
    let top_exponent =
        exponent + i32::try_from(bit_len).expect("invariant: exact significand fits i32") - 1;

    if top_exponent >= minimum_normal {
        let drop = bit_len.saturating_sub(precision);
        let mut significand = if bit_len > precision {
            magnitude.rounded_shift_right(drop)
        } else {
            magnitude.shifted_low(0) << (precision - bit_len)
        };
        let mut result_exponent = top_exponent;
        if significand == 1 << precision {
            significand >>= 1;
            result_exponent += 1;
        }
        if result_exponent > maximum_normal {
            return infinity_wide::<P, E, M>(sign);
        }
        let encoded_exponent = u32::try_from(result_exponent + bias)
            .expect("invariant: rounded exponent is in the normal range");
        let encoded_mantissa = significand & mantissa_mask::<M>();
        return sign_bits | (u64::from(encoded_exponent) << M) | encoded_mantissa;
    }

    let minimum_subnormal_exponent =
        minimum_normal - i32::try_from(M).expect("invariant: mantissa width fits i32");
    let shift = minimum_subnormal_exponent - exponent;
    let rounded = if shift > 0 {
        magnitude.rounded_shift_right(
            u32::try_from(shift).expect("invariant: positive rounded shift fits u32"),
        )
    } else {
        magnitude.shifted_low(0) << shift.unsigned_abs()
    };
    // A carry into bit M encodes the minimum normal value.
    sign_bits | rounded
}

/// Compare two positive finite values without rounding either operand.
pub(super) fn compare_magnitudes(
    left_significand: u32,
    left_exponent: i32,
    right_significand: u32,
    right_exponent: i32,
) -> core::cmp::Ordering {
    let left_top = left_exponent
        + i32::try_from(left_significand.ilog2()).expect("invariant: significand width fits i32");
    let right_top = right_exponent
        + i32::try_from(right_significand.ilog2()).expect("invariant: significand width fits i32");
    match left_top.cmp(&right_top) {
        core::cmp::Ordering::Equal => {
            let common_exponent = left_exponent.min(right_exponent);
            let left = ExactSignificand::from_shifted(
                left_significand,
                u32::try_from(left_exponent - common_exponent)
                    .expect("invariant: common exponent does not exceed left exponent"),
            );
            let right = ExactSignificand::from_shifted(
                right_significand,
                u32::try_from(right_exponent - common_exponent)
                    .expect("invariant: common exponent does not exceed right exponent"),
            );
            left.cmp(&right)
        }
        order => order,
    }
}

#[cfg(test)]
mod tests {
    use super::ExactSignificand;

    #[test]
    fn exact_sum_keeps_guard_and_sticky_limbs() {
        let high = ExactSignificand::from_shifted(0xA5, 253);
        let low = ExactSignificand::from_shifted(3, 0);
        let exact = high.add(low);
        assert_eq!(exact.bit_len(), 261);
        assert_eq!(exact.rounded_shift_right(253), 0xA5);
        assert!(exact.any_below(253));
        assert_eq!(exact.subtract(low), high);
    }
}
