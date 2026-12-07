//! Arithmetic policies for complex elements with signed integer components.

use crate::{Complex, NumericElement};

#[inline]
fn widened<T: NumericElement>(a: Complex<T>, b: Complex<T>) -> Option<[i128; 4]> {
    Some([
        a.re.to_signed_integer()?,
        a.im.to_signed_integer()?,
        b.re.to_signed_integer()?,
        b.im.to_signed_integer()?,
    ])
}

#[inline]
fn narrowed<T: NumericElement>(re: i128, im: i128) -> Option<Complex<T>> {
    Some(Complex::new(
        T::from_signed_integer(re)?,
        T::from_signed_integer(im)?,
    ))
}

#[inline]
fn saturated<T: NumericElement>(value: i128) -> T {
    T::from_signed_integer(value).unwrap_or(if value.is_negative() {
        T::MIN_VALUE
    } else {
        T::MAX_VALUE
    })
}

#[inline]
pub(super) fn saturating_mul<T: NumericElement>(a: Complex<T>, b: Complex<T>) -> Complex<T> {
    if let Some([ar, ai, br, bi]) = widened(a, b) {
        // An i128 saturation can occur only far outside the destination range.
        Complex::new(
            saturated((ar * br).saturating_sub(ai * bi)),
            saturated((ar * bi).saturating_add(ai * br)),
        )
    } else {
        a * b
    }
}

#[inline]
pub(super) fn checked_mul<T: NumericElement>(a: Complex<T>, b: Complex<T>) -> Option<Complex<T>> {
    if let Some([ar, ai, br, bi]) = widened(a, b) {
        narrowed(
            (ar * br).checked_sub(ai * bi)?,
            (ar * bi).checked_add(ai * br)?,
        )
    } else {
        Some(a * b)
    }
}

/// Divide the signed sum of two products without losing the positive 2^127
/// numerator that can arise from two pairs of `i64::MIN` components.
#[inline]
fn divided_sum(first: i128, second: i128, denominator: u128) -> Option<i128> {
    let (magnitude, negative) = first
        .checked_add(second)
        .map_or((1_u128 << 127, false), |sum| {
            (sum.unsigned_abs(), sum.is_negative())
        });
    let quotient = i128::try_from(magnitude.checked_div(denominator)?).ok()?;
    Some(if negative { -quotient } else { quotient })
}

#[inline]
pub(super) fn checked_div<T: NumericElement>(a: Complex<T>, b: Complex<T>) -> Option<Complex<T>> {
    if let Some([ar, ai, br, bi]) = widened(a, b) {
        let denominator = (br * br).unsigned_abs() + (bi * bi).unsigned_abs();
        narrowed(
            divided_sum(ar * br, ai * bi, denominator)?,
            divided_sum(ai * br, -(ar * bi), denominator)?,
        )
    } else {
        Some(a / b)
    }
}

macro_rules! complex_integer_ops {
    () => {
        #[inline]
        fn saturating_add(self, rhs: Self) -> Self {
            Self::new(
                self.re.saturating_add(rhs.re),
                self.im.saturating_add(rhs.im),
            )
        }

        #[inline]
        fn saturating_mul(self, rhs: Self) -> Self {
            $crate::impls::complex_integer::saturating_mul(self, rhs)
        }

        #[inline]
        fn checked_add(self, rhs: Self) -> Option<Self> {
            Some(Self::new(
                self.re.checked_add(rhs.re)?,
                self.im.checked_add(rhs.im)?,
            ))
        }

        #[inline]
        fn checked_mul(self, rhs: Self) -> Option<Self> {
            $crate::impls::complex_integer::checked_mul(self, rhs)
        }

        #[inline]
        fn checked_div(self, rhs: Self) -> Option<Self> {
            $crate::impls::complex_integer::checked_div(self, rhs)
        }

        #[inline]
        fn wrapping_add(self, rhs: Self) -> Self {
            Self::new(self.re.wrapping_add(rhs.re), self.im.wrapping_add(rhs.im))
        }

        #[inline]
        fn wrapping_sub(self, rhs: Self) -> Self {
            Self::new(self.re.wrapping_sub(rhs.re), self.im.wrapping_sub(rhs.im))
        }

        #[inline]
        fn wrapping_mul(self, rhs: Self) -> Self {
            Self::new(
                self.re
                    .wrapping_mul(rhs.re)
                    .wrapping_sub(self.im.wrapping_mul(rhs.im)),
                self.re
                    .wrapping_mul(rhs.im)
                    .wrapping_add(self.im.wrapping_mul(rhs.re)),
            )
        }
    };
}

pub(super) use complex_integer_ops;
