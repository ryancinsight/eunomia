//! Exact dot products and sums of any length, rounded once (#316).
//!
//! A long (Kulisch) accumulator holds the exact sum of every product of two
//! finite values of a binary format, so the result is rounded exactly once,
//! by the same [`round_pack_wide`] as every other kernel of this module.
//!
//! # Layout
//!
//! A finite value is `significand·2^q` with `q ≥ q_min = 1 - bias - M`, so a
//! product is an integer multiple of `2^(2·q_min)`. The accumulator is that
//! integer in radix `2^32`, one signed 64-bit limb per digit: limb `k` weighs
//! `2^(32·k)`. A term's significand product (at most `2M + 2` bits) is shifted
//! by its offset within a digit and split into a few 32-bit pieces, each
//! added to one limb of the bank of the term's sign (positive and negative
//! terms accumulate separately and are subtracted when the carries move). No
//! carry moves on the way: a limb starts in `[0, 2^32)` and gains less than
//! `2^32` per term, so it cannot overflow `i64` within `2^30` terms. The
//! carries are resolved after each block of `2^30` terms and once at the end
//! (Neal's "small superaccumulator" scheme, arXiv:1505.05571, applied to exact
//! products as in Kulisch's long accumulator). Only the touched limbs are
//! visited when the carries move, so a short input does not pay for the
//! whole width.
//!
//! The digit count covers the largest product, `2^(2·q_max)` times a
//! `(2M + 2)`-bit significand, the piece window of the top term, and 96 bits
//! of headroom: a sign and the carries of up to `2^64` such terms.
//!
//! # Rounding
//!
//! After the carries, the top limb carries the sign. A negative total is
//! negated, the six digits from the leading one down are packed into three
//! words, and any nonzero digit below them is folded into the lowest bit as a
//! sticky bit. That bit lies at least 128 bits below the leading bit, and the
//! rounding position at most `M + 2` bits below it (fewer in the subnormal
//! range), so the fold changes neither the guard bit nor whether a nonzero
//! remainder lies below it: the window rounds exactly as the whole integer.
//!
//! # Special values and zeros
//!
//! A NaN factor, `0·∞`, or infinite terms of both signs give NaN; otherwise an
//! infinite term gives its signed infinity, which a format without an
//! infinity saturates to its largest finite magnitude. An exact zero total is
//! `-0` only when there is at least one term and every term is a negative
//! zero (the IEEE 754 sum of signed zeros); every other exact cancellation is
//! `+0`. A nonzero total that rounds to zero keeps its sign.

use crate::convert::SpecialValues;

use super::format::{decode_wide, infinity_wide, nan_wide, round_pack_wide, Class, Significand};

/// Signed radix-`2^32` limbs for the exact dot product of format `E`, `M`.
///
/// For binary64 this is 135 limbs (1080 bytes), for binary32 21, and for
/// bfloat16 20.
pub(crate) const fn dot_digits(exponent_bits: u32, fraction_bits: u32) -> usize {
    // Largest product offset, in bits above `2^(2·q_min)`: twice the span of
    // finite quantum exponents.
    let offset = 2 * ((1_usize << exponent_bits) - 3);
    offset / 32 + dot_pieces(fraction_bits) + 3
}

/// 32-bit pieces of a `(2M + 2)`-bit product shifted by under 32 bits.
pub(crate) const fn dot_pieces(fraction_bits: u32) -> usize {
    (2 * fraction_bits as usize + 33).div_ceil(32)
}

/// 32-bit pieces of a lone `(M + 1)`-bit significand shifted by under 32 bits:
/// a sum adds fewer limbs per term than a dot product.
pub(crate) const fn sum_pieces(fraction_bits: u32) -> usize {
    (fraction_bits as usize + 32).div_ceil(32)
}

/// Terms per block between carry resolutions. Each term adds less than `2^32`
/// to one limb of its sign's bank, so a bank's limb stays below `2^62 + 2^32`
/// within a block, and their difference within `i64`.
const BLOCK: usize = 1 << 30;

const DIGIT_MASK: i64 = 0xFFFF_FFFF;

/// The long accumulator and the facts needed for its signed-zero and special
/// results.
///
/// Positive and negative terms add their pieces into separate banks, so no
/// piece is negated (a select on the sign compiled to a branch, mispredicted
/// on mixed signs); the banks are subtracted when the carries are resolved.
/// Only the limbs from `low` to `high` have been touched, so the carries, the
/// sign and the rounding window are found in that range, not across the whole
/// array.
struct Accumulator<const DIGITS: usize> {
    banks: [[i64; DIGITS]; 2],
    /// Least limb touched.
    low: usize,
    /// One past the greatest limb touched or holding a carry.
    high: usize,
    nan: bool,
    /// An infinite term of each sign, indexed by the sign.
    infinities: [bool; 2],
}

impl<const DIGITS: usize> Accumulator<DIGITS> {
    const fn new() -> Self {
        Self {
            banks: [[0; DIGITS]; 2],
            low: DIGITS,
            high: 0,
            nan: false,
            infinities: [false; 2],
        }
    }

    /// Add `magnitude·2^offset` (in units of the accumulator's lowest bit)
    /// to the bank of its sign as `PIECES` 32-bit pieces, without moving any
    /// carry, and widen the touched range `[low, high)`.
    ///
    /// The range is passed in by the caller, which keeps it in registers: as
    /// fields it would be a store and a reload per term, a dependency chain
    /// through memory.
    #[inline(always)]
    fn add<const PIECES: usize>(
        &mut self,
        range: &mut (usize, usize),
        negative: bool,
        magnitude: u128,
        offset: u64,
    ) {
        let digit = (offset / 32) as usize;
        let bit = (offset % 32) as u32;
        // `magnitude < 2^106` and `bit < 32`: the shifted value has at most
        // 138 bits, the low 128 in `low` and the rest in `high`. The double
        // shift is `magnitude >> (128 - bit)` without a shift by 128.
        let low = magnitude << bit;
        let high = ((((magnitude >> 64) as u64) >> 1) >> (63 - bit)) as i64;
        range.0 = range.0.min(digit);
        range.1 = range.1.max(digit + PIECES);
        let window = &mut self.banks[usize::from(negative)][digit..digit + PIECES];
        for (index, limb) in window.iter_mut().enumerate() {
            *limb += if index < 4 {
                ((low >> (32 * index)) as i64) & DIGIT_MASK
            } else {
                high
            };
        }
    }

    /// Subtract the negative bank from the positive and resolve every carry:
    /// afterwards the
    /// limbs below `high - 1` lie in `[0, 2^32)` and the top limb, which
    /// carries the sign, in `(-2^31, 2^31)`.
    fn normalize(&mut self) {
        if self.low >= self.high {
            return;
        }
        let [limbs, other] = &mut self.banks;
        let mut carry = 0_i64;
        for index in self.low..self.high - 1 {
            let value = limbs[index] - core::mem::take(&mut other[index]) + carry;
            carry = value >> 32;
            limbs[index] = value & DIGIT_MASK;
        }
        let top = self.high - 1;
        limbs[top] += carry - core::mem::take(&mut other[top]);
        // Move the top limb's high part up until it fits: the headroom limbs
        // above every product take the carries of up to 2^64 terms.
        while !(-(1 << 31)..1 << 31).contains(&limbs[self.high - 1]) {
            let top = self.high - 1;
            limbs[top + 1] = limbs[top] >> 32;
            limbs[top] &= DIGIT_MASK;
            self.high += 1;
        }
    }

    /// Record a term with a NaN or infinite factor.
    #[cold]
    #[inline(never)]
    fn special(&mut self, left: Class, right: Class, negative: bool) {
        match (left, right) {
            (Class::Nan, _)
            | (_, Class::Nan)
            | (Class::Zero, Class::Infinity)
            | (Class::Infinity, Class::Zero) => self.nan = true,
            (Class::Infinity, _) | (_, Class::Infinity) => {
                self.infinities[usize::from(negative)] = true;
            }
            (Class::Zero | Class::Finite, Class::Zero | Class::Finite) => {}
        }
    }

    /// The total rounded once to the format, as its bit pattern.
    /// `all_negative` says that there was a term and every term was negative,
    /// which decides the sign of a total of zeros.
    fn finish<P: SpecialValues, const E: u32, const M: u32>(&mut self, all_negative: bool) -> u64 {
        match self.infinities {
            _ if self.nan => return nan_wide::<P, E, M>(false),
            [true, true] => return nan_wide::<P, E, M>(false),
            [false, true] => return infinity_wide::<P, E, M>(true),
            [true, false] => return infinity_wide::<P, E, M>(false),
            [false, false] => {}
        }
        self.normalize();
        let (low, high) = (self.low, self.high);
        let negative = high > low && self.banks[0][high - 1] < 0;
        if negative {
            for limb in &mut self.banks[0][low..high] {
                *limb = -*limb;
            }
            self.normalize();
        }
        let limbs = &self.banks[0][..self.high];
        let Some(top) = limbs.iter().rposition(|limb| *limb != 0) else {
            // No term was nonzero: a product of nonzero finite factors is
            // never zero, and negative terms cannot cancel.
            return u64::from(all_negative) << (E + M);
        };
        let bottom = top.saturating_sub(5).max(low);
        let mut words = [0_u64; 3];
        for (index, limb) in limbs[bottom..=top].iter().enumerate() {
            words[index / 2] |= (*limb as u64) << (32 * (index % 2));
        }
        if limbs[low..bottom].iter().any(|limb| *limb != 0) {
            words[0] |= 1;
        }
        let exponent = 2 * minimum_quantum::<E, M>() + 32 * bottom as i32;
        round_pack_wide::<P, E, M, 3>(negative, Significand::from_words(words), exponent)
    }
}

/// `q_min = 1 - bias - M`, the exponent of the least subnormal.
const fn minimum_quantum<const E: u32, const M: u32>() -> i32 {
    2 - (1 << (E - 1)) - M as i32
}

/// Decoded integer fields of a finite or special encoding.
struct Fields {
    negative: bool,
    /// The biased exponent field; all ones marks infinity or NaN.
    exponent: u64,
    /// The integer significand, with the implicit bit of a normal value.
    significand: u64,
}

#[inline(always)]
fn fields<const E: u32, const M: u32>(bits: u64) -> Fields {
    let exponent = (bits >> M) & ((1 << E) - 1);
    let fraction = bits & ((1 << M) - 1);
    Fields {
        negative: (bits >> (E + M)) & 1 != 0,
        exponent,
        significand: fraction | (u64::from(exponent != 0) << M),
    }
}

/// The class of a NaN-or-infinity encoding, per the format's policy.
fn special_class<P: SpecialValues, const E: u32, const M: u32>(bits: u64) -> Class {
    decode_wide::<P, E, M>(bits).class
}

/// `Σ left[i]·right[i]`, exact, rounded once to the format `E`, `M` with
/// special-value policy `P`. The slices have equal lengths.
///
/// `DIGITS` is [`dot_digits`]`(E, M)` and `PIECES` the pieces of a product.
#[inline(never)]
pub(crate) fn exact_dot<
    P: SpecialValues,
    const E: u32,
    const M: u32,
    const DIGITS: usize,
    const PIECES: usize,
    T: Copy,
>(
    left: &[T],
    right: &[T],
    encode: impl Fn(T) -> u64,
) -> u64 {
    debug_assert_eq!(left.len(), right.len());
    debug_assert_eq!(DIGITS, dot_digits(E, M));
    debug_assert_eq!(PIECES, dot_pieces(M));
    let all_ones = (1_u64 << E) - 1;
    let mut accumulator = Accumulator::<DIGITS>::new();
    let mut all_negative = true;
    for (left, right) in left.chunks(BLOCK).zip(right.chunks(BLOCK)) {
        let mut range = (accumulator.low, accumulator.high);
        for (&a, &b) in left.iter().zip(right) {
            let (a, b) = (encode(a), encode(b));
            let (x, y) = (fields::<E, M>(a), fields::<E, M>(b));
            let negative = x.negative ^ y.negative;
            all_negative &= negative;
            if x.exponent == all_ones || y.exponent == all_ones {
                let (left, right) = (
                    special_or_finite::<P, E, M>(a, x.significand),
                    special_or_finite::<P, E, M>(b, y.significand),
                );
                accumulator.special(left, right, negative);
                continue;
            }
            // A subnormal's quantum exponent is the least normal one's.
            let offset = x.exponent.max(1) + y.exponent.max(1) - 2;
            let product = u128::from(x.significand) * u128::from(y.significand);
            accumulator.add::<PIECES>(&mut range, negative, product, offset);
        }
        (accumulator.low, accumulator.high) = range;
        accumulator.normalize();
    }
    accumulator.finish::<P, E, M>(all_negative && !left.is_empty())
}

/// `Σ values[i]`, exact, rounded once to the format `E`, `M` with policy `P`.
#[inline(never)]
pub(crate) fn exact_sum<
    P: SpecialValues,
    const E: u32,
    const M: u32,
    const DIGITS: usize,
    const PIECES: usize,
    T: Copy,
>(
    values: &[T],
    encode: impl Fn(T) -> u64,
) -> u64 {
    debug_assert_eq!(DIGITS, dot_digits(E, M));
    debug_assert_eq!(PIECES, sum_pieces(M));
    let all_ones = (1_u64 << E) - 1;
    // A value `s·2^q` sits `q - 2·q_min` bits above the accumulator's lowest
    // bit; `-q_min` of those are the fixed part of the offset.
    let base = u64::from(minimum_quantum::<E, M>().unsigned_abs());
    let mut accumulator = Accumulator::<DIGITS>::new();
    let mut all_negative = true;
    for block in values.chunks(BLOCK) {
        let mut range = (accumulator.low, accumulator.high);
        for &value in block {
            let bits = encode(value);
            let x = fields::<E, M>(bits);
            all_negative &= x.negative;
            if x.exponent == all_ones {
                let class = special_class::<P, E, M>(bits);
                accumulator.special(class, Class::Finite, x.negative);
                continue;
            }
            let offset = base + x.exponent.max(1) - 1;
            // A lone significand, shifted under 32 bits, fits `sum_pieces`.
            accumulator.add::<PIECES>(&mut range, x.negative, u128::from(x.significand), offset);
        }
        (accumulator.low, accumulator.high) = range;
        accumulator.normalize();
    }
    accumulator.finish::<P, E, M>(all_negative && !values.is_empty())
}

/// The class of a factor: special when its exponent field is all ones,
/// otherwise zero or finite.
#[inline]
fn special_or_finite<P: SpecialValues, const E: u32, const M: u32>(
    bits: u64,
    significand: u64,
) -> Class {
    if (bits >> M) & ((1 << E) - 1) == (1 << E) - 1 {
        special_class::<P, E, M>(bits)
    } else if significand == 0 {
        Class::Zero
    } else {
        Class::Finite
    }
}
