//! Wide integer intermediates for products of primitive complex components.

/// A product needs up to 256 bits; a sum of two products can need 257.
/// Limbs are ordered from most to least significant for comparisons.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Wide {
    upper: u128,
    high: u128,
    low: u128,
}

impl Wide {
    pub(super) const ZERO: Self = Self {
        upper: 0,
        high: 0,
        low: 0,
    };

    #[inline]
    pub(super) fn product(a: u128, b: u128) -> Self {
        let mask = u128::from(u64::MAX);
        let (a_low, a_high) = (a & mask, a >> 64);
        let (b_low, b_high) = (b & mask, b >> 64);
        let low_product = a_low * b_low;
        let middle = a_high * b_low + (low_product >> 64);
        let other_middle = a_low * b_high + (middle & mask);
        Self {
            upper: 0,
            high: a_high * b_high + (middle >> 64) + (other_middle >> 64),
            low: (low_product & mask) | (other_middle << 64),
        }
    }

    #[inline]
    pub(super) fn signed_product(a: i128, b: i128) -> Self {
        let magnitude = Self::product(a.unsigned_abs(), b.unsigned_abs());
        if a.is_negative() == b.is_negative() {
            magnitude
        } else {
            Self::ZERO.sub(magnitude)
        }
    }

    #[inline]
    pub(super) fn into_signed(self) -> Option<i128> {
        let value = self.low.cast_signed();
        let sign_extension = (value >> 127).cast_unsigned();
        (self.upper == sign_extension && self.high == sign_extension).then_some(value)
    }

    #[inline]
    pub(super) fn into_unsigned(self) -> Option<u128> {
        (self.upper == 0 && self.high == 0).then_some(self.low)
    }

    #[inline]
    pub(super) fn signed_div(self, denominator: Self) -> Option<i128> {
        if self.upper.cast_signed().is_negative() {
            let magnitude = Self::ZERO.sub(self).div(denominator);
            (magnitude <= 1_u128 << 127).then_some(magnitude.wrapping_neg().cast_signed())
        } else {
            i128::try_from(self.div(denominator)).ok()
        }
    }

    #[inline]
    pub(super) fn add(self, other: Self) -> Self {
        let (low, carry) = self.low.overflowing_add(other.low);
        let (high, carry) = self.high.carrying_add(other.high, carry);
        Self {
            upper: self
                .upper
                .wrapping_add(other.upper)
                .wrapping_add(u128::from(carry)),
            high,
            low,
        }
    }

    #[inline]
    pub(super) fn sub(self, other: Self) -> Self {
        let (low, borrow) = self.low.overflowing_sub(other.low);
        let (high, borrow) = self.high.borrowing_sub(other.high, borrow);
        Self {
            upper: self
                .upper
                .wrapping_sub(other.upper)
                .wrapping_sub(u128::from(borrow)),
            high,
            low,
        }
    }

    fn bit_len(self) -> u32 {
        if self.upper != 0 {
            3 * u128::BITS - self.upper.leading_zeros()
        } else if self.high != 0 {
            2 * u128::BITS - self.high.leading_zeros()
        } else {
            u128::BITS - self.low.leading_zeros()
        }
    }

    fn half(self) -> Self {
        Self {
            upper: self.upper >> 1,
            high: (self.upper << 127) | (self.high >> 1),
            low: (self.high << 127) | (self.low >> 1),
        }
    }

    /// Divide a nonnegative complex numerator by a nonzero squared magnitude.
    /// The quotient fits in u128 for the supported complex inputs: the divisor
    /// is at least the sum of the absolute values of its integer components.
    #[inline]
    pub(super) fn div(self, denominator: Self) -> u128 {
        if self.upper == 0 && self.high == 0 && denominator.upper == 0 && denominator.high == 0 {
            return self.low / denominator.low;
        }
        if self < denominator {
            return 0;
        }
        let alignment = self.bit_len() - denominator.bit_len();
        let mut divisor = denominator;
        for _ in 0..alignment {
            divisor = divisor.add(divisor);
        }
        let mut remainder = self;
        let mut quotient = 0;
        for _ in 0..=alignment {
            quotient <<= 1;
            if remainder >= divisor {
                remainder = remainder.sub(divisor);
                quotient |= 1;
            }
            divisor = divisor.half();
        }
        quotient
    }
}
