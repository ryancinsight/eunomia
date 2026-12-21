//! Independent exact oracle for `fused_dot` and `fused_sum`.
//!
//! Shares no code with the crate: operands are decoded from the format
//! definition, the exact sum is a sign-magnitude big integer (base `2^32`,
//! schoolbook addition and subtraction with magnitude comparison) scaled by
//! `2^(2·q_min)`, and the rounding inspects the guard bit and the bits below
//! it directly. The fixtures, derived from `fractions.Fraction`, check this
//! oracle as well as the crate.

use core::cmp::Ordering;

/// A binary interchange-style format: `E` exponent bits, `M` fraction bits,
/// with IEEE infinities or (when `infinity` is false) a top exponent that is
/// all NaN and saturation on overflow.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Format {
    pub(crate) exponent: u32,
    pub(crate) fraction: u32,
    pub(crate) infinity: bool,
}

pub(crate) const BINARY64: Format = Format {
    exponent: 11,
    fraction: 52,
    infinity: true,
};
pub(crate) const BINARY32: Format = Format {
    exponent: 8,
    fraction: 23,
    infinity: true,
};
pub(crate) const BFLOAT16: Format = Format {
    exponent: 8,
    fraction: 7,
    infinity: true,
};
pub(crate) const HALF: Format = Format {
    exponent: 5,
    fraction: 10,
    infinity: true,
};
pub(crate) const FLOAT8: Format = Format {
    exponent: 4,
    fraction: 3,
    infinity: false,
};

enum Decoded {
    Nan,
    Infinity,
    /// `significand · 2^exponent` (the sign is read from the encoding); zero
    /// has significand 0.
    Finite(u64, i32),
}

impl Format {
    fn bias(self) -> i32 {
        (1 << (self.exponent - 1)) - 1
    }

    /// The exponent of the least subnormal.
    pub(crate) fn quantum_min(self) -> i32 {
        1 - self.bias() - self.fraction as i32
    }

    fn all_ones(self) -> u64 {
        (1 << self.exponent) - 1
    }

    pub(crate) fn sign_bit(self) -> u64 {
        1 << (self.exponent + self.fraction)
    }

    fn decode(self, bits: u64) -> Decoded {
        let field = (bits >> self.fraction) & self.all_ones();
        let fraction = bits & ((1 << self.fraction) - 1);
        if field == self.all_ones() {
            return if self.infinity && fraction == 0 {
                Decoded::Infinity
            } else {
                Decoded::Nan
            };
        }
        if field == 0 {
            return Decoded::Finite(fraction, self.quantum_min());
        }
        Decoded::Finite(
            fraction | (1 << self.fraction),
            field as i32 - 1 + self.quantum_min(),
        )
    }

    pub(crate) fn is_nan(self, bits: u64) -> bool {
        matches!(self.decode(bits), Decoded::Nan)
    }

    pub(crate) fn max_finite(self, negative: bool) -> u64 {
        (u64::from(negative) * self.sign_bit())
            | ((self.all_ones() - 1) << self.fraction)
            | ((1 << self.fraction) - 1)
    }

    fn overflow(self, negative: bool) -> u64 {
        if self.infinity {
            (u64::from(negative) * self.sign_bit()) | (self.all_ones() << self.fraction)
        } else {
            self.max_finite(negative)
        }
    }

    fn nan(self) -> u64 {
        (self.all_ones() << self.fraction) | 1 << (self.fraction.max(1) - 1)
    }

    /// Round `(-1)^negative · magnitude · 2^scale` once to nearest, ties to
    /// even. A zero magnitude is `-0` when `negative`.
    fn round(self, negative: bool, magnitude: &Big, scale: i32) -> u64 {
        let sign = u64::from(negative) * self.sign_bit();
        let length = magnitude.bit_length();
        if length == 0 {
            return sign;
        }
        let top = scale + length as i32 - 1;
        let quantum = (top - self.fraction as i32).max(self.quantum_min());
        let shift = (quantum - scale) as u32;
        let mut integer = magnitude.bits_from(shift);
        let guard = shift > 0 && magnitude.bit(shift - 1);
        let sticky = shift > 1 && magnitude.any_below(shift - 1);
        if guard && (sticky || integer & 1 == 1) {
            integer += 1;
        }
        let mut quantum = quantum;
        if integer == 1 << (self.fraction + 1) {
            integer >>= 1;
            quantum += 1;
        }
        if integer == 0 {
            return sign;
        }
        if integer >= 1 << self.fraction {
            let field = (quantum - self.quantum_min() + 1) as u64;
            if field > self.all_ones() - 1 {
                return self.overflow(negative);
            }
            sign | (field << self.fraction) | (integer - (1 << self.fraction))
        } else {
            assert_eq!(quantum, self.quantum_min());
            sign | integer
        }
    }

    /// The correctly rounded `Σ left[i]·right[i]` with IEEE special values.
    pub(crate) fn dot(self, left: &[u64], right: &[u64]) -> u64 {
        assert_eq!(left.len(), right.len());
        let scale = 2 * self.quantum_min();
        let mut total = Big::zero();
        let mut nan = false;
        let (mut positive_infinity, mut negative_infinity) = (false, false);
        let mut all_negative = !left.is_empty();
        for (&a, &b) in left.iter().zip(right) {
            let (x, y) = (self.decode(a), self.decode(b));
            let negative = (a ^ b) & self.sign_bit() != 0;
            all_negative &= negative;
            match (x, y) {
                (Decoded::Nan, _)
                | (_, Decoded::Nan)
                | (Decoded::Infinity, Decoded::Finite(0, _))
                | (Decoded::Finite(0, _), Decoded::Infinity) => nan = true,
                (Decoded::Infinity, _) | (_, Decoded::Infinity) => {
                    if negative {
                        negative_infinity = true;
                    } else {
                        positive_infinity = true;
                    }
                }
                (Decoded::Finite(p, e), Decoded::Finite(q, f)) => {
                    let product = u128::from(p) * u128::from(q);
                    let shifted = Big::shifted(product, (e + f - scale) as u32);
                    total.add_signed(negative, &shifted);
                }
            }
        }
        if nan || (positive_infinity && negative_infinity) {
            return self.nan();
        }
        if positive_infinity || negative_infinity {
            return self.overflow(negative_infinity);
        }
        if total.is_zero() {
            return u64::from(all_negative) * self.sign_bit();
        }
        self.round(total.negative, &total, scale)
    }

    /// The correctly rounded `Σ values[i]`: the dot product with ones.
    pub(crate) fn sum(self, values: &[u64]) -> u64 {
        let one = (self.bias() as u64) << self.fraction;
        self.dot(values, &vec![one; values.len()])
    }
}

/// A sign-magnitude integer, little-endian base `2^32` digits.
#[derive(Clone, Debug)]
struct Big {
    negative: bool,
    digits: Vec<u32>,
}

impl Big {
    fn zero() -> Self {
        Self {
            negative: false,
            digits: Vec::new(),
        }
    }

    fn is_zero(&self) -> bool {
        self.digits.iter().all(|digit| *digit == 0)
    }

    /// `value · 2^shift`.
    fn shifted(value: u128, shift: u32) -> Self {
        let mut digits = vec![0_u32; (shift / 32) as usize];
        let mut remaining = value;
        let mut carry_in = 0_u64;
        let bit = shift % 32;
        // Emit the shifted value one 32-bit digit at a time.
        let mut pending = Vec::new();
        while remaining != 0 {
            pending.push((remaining & 0xFFFF_FFFF) as u64);
            remaining >>= 32;
        }
        for word in pending {
            let combined = (word << bit) | carry_in;
            digits.push((combined & 0xFFFF_FFFF) as u32);
            carry_in = combined >> 32;
        }
        if carry_in != 0 {
            digits.push(carry_in as u32);
        }
        Self {
            negative: false,
            digits,
        }
    }

    fn compare_magnitude(left: &[u32], right: &[u32]) -> Ordering {
        let length = left.len().max(right.len());
        for index in (0..length).rev() {
            let a = left.get(index).copied().unwrap_or(0);
            let b = right.get(index).copied().unwrap_or(0);
            match a.cmp(&b) {
                Ordering::Equal => {}
                order => return order,
            }
        }
        Ordering::Equal
    }

    fn add_magnitude(left: &[u32], right: &[u32]) -> Vec<u32> {
        let length = left.len().max(right.len());
        let mut result = Vec::with_capacity(length + 1);
        let mut carry = 0_u64;
        for index in 0..length {
            let sum = u64::from(left.get(index).copied().unwrap_or(0))
                + u64::from(right.get(index).copied().unwrap_or(0))
                + carry;
            result.push(sum as u32);
            carry = sum >> 32;
        }
        result.push(carry as u32);
        result
    }

    /// `left - right` for `left ≥ right`.
    fn subtract_magnitude(left: &[u32], right: &[u32]) -> Vec<u32> {
        let mut result = Vec::with_capacity(left.len());
        let mut borrow = 0_i64;
        for (index, &digit) in left.iter().enumerate() {
            let mut difference =
                i64::from(digit) - i64::from(right.get(index).copied().unwrap_or(0)) - borrow;
            borrow = 0;
            if difference < 0 {
                difference += 1 << 32;
                borrow = 1;
            }
            result.push(difference as u32);
        }
        assert_eq!(borrow, 0);
        result
    }

    fn add_signed(&mut self, negative: bool, other: &Self) {
        if self.negative == negative || self.is_zero() {
            if self.is_zero() {
                self.negative = negative;
            }
            self.digits = Self::add_magnitude(&self.digits, &other.digits);
            return;
        }
        match Self::compare_magnitude(&self.digits, &other.digits) {
            Ordering::Less => {
                self.digits = Self::subtract_magnitude(&other.digits, &self.digits);
                self.negative = negative;
            }
            Ordering::Equal => *self = Self::zero(),
            Ordering::Greater => {
                self.digits = Self::subtract_magnitude(&self.digits, &other.digits);
            }
        }
    }

    fn bit_length(&self) -> u32 {
        for (index, &digit) in self.digits.iter().enumerate().rev() {
            if digit != 0 {
                return index as u32 * 32 + (32 - digit.leading_zeros());
            }
        }
        0
    }

    fn bit(&self, index: u32) -> bool {
        self.digits
            .get((index / 32) as usize)
            .is_some_and(|digit| (digit >> (index % 32)) & 1 == 1)
    }

    fn any_below(&self, end: u32) -> bool {
        (0..end).any(|index| self.bit(index))
    }

    /// The bits from `start` up, as an integer of at most 64 bits.
    fn bits_from(&self, start: u32) -> u64 {
        let mut value = 0_u64;
        for offset in 0..64 {
            if self.bit(start + offset) {
                value |= 1 << offset;
            }
        }
        value
    }
}
