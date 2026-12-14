//! Arithmetic policies for complex elements with integer components.

use crate::{Complex, NumericElement};

mod wide;
use wide::Wide;

#[inline]
fn widened<T: NumericElement>(a: Complex<T>, b: Complex<T>) -> Option<[i128; 4]> {
    let [ar, ai] = widened_parts(a)?;
    let [br, bi] = widened_parts(b)?;
    Some([ar, ai, br, bi])
}

#[inline]
fn widened_parts<T: NumericElement>(z: Complex<T>) -> Option<[i128; 2]> {
    Some([z.re.to_signed_integer()?, z.im.to_signed_integer()?])
}

#[inline]
fn squared_magnitude(re: i128, im: i128) -> u128 {
    // Both components originate in signed types of at most 64 bits.
    (re * re).unsigned_abs() + (im * im).unsigned_abs()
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
pub(crate) fn checked_mul<T: NumericElement>(a: Complex<T>, b: Complex<T>) -> Option<Complex<T>> {
    if let Some([ar, ai, br, bi]) = widened(a, b) {
        narrowed(
            (ar * br).checked_sub(ai * bi)?,
            (ar * bi).checked_add(ai * br)?,
        )
    } else {
        Some(a * b)
    }
}

#[inline]
pub(crate) fn checked_mul_i128(a: Complex<i128>, b: Complex<i128>) -> Option<Complex<i128>> {
    Some(Complex::new(
        Wide::signed_product(a.re, b.re)
            .sub(Wide::signed_product(a.im, b.im))
            .into_signed()?,
        Wide::signed_product(a.re, b.im)
            .add(Wide::signed_product(a.im, b.re))
            .into_signed()?,
    ))
}

#[inline]
pub(crate) fn checked_mul_unsigned<T: TryInto<u128> + TryFrom<u128>>(
    a: Complex<T>,
    b: Complex<T>,
) -> Option<Complex<T>> {
    let ar = a.re.try_into().ok()?;
    let ai = a.im.try_into().ok()?;
    let br = b.re.try_into().ok()?;
    let bi = b.im.try_into().ok()?;
    let real = Wide::product(ar, br).sub(Wide::product(ai, bi));
    let imaginary = Wide::product(ar, bi).add(Wide::product(ai, br));
    Some(Complex::new(
        T::try_from(real.into_unsigned()?).ok()?,
        T::try_from(imaginary.into_unsigned()?).ok()?,
    ))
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
fn quotient([ar, ai, br, bi]: [i128; 4]) -> Option<[i128; 2]> {
    let denominator = squared_magnitude(br, bi);
    Some([
        divided_sum(ar * br, ai * bi, denominator)?,
        divided_sum(ai * br, -(ar * bi), denominator)?,
    ])
}

#[inline]
pub(super) fn checked_div<T: NumericElement>(a: Complex<T>, b: Complex<T>) -> Option<Complex<T>> {
    if let Some(parts) = widened(a, b) {
        let [re, im] = quotient(parts)?;
        narrowed(re, im)
    } else {
        Some(a / b)
    }
}

#[inline]
pub(crate) fn signed_div<T: NumericElement>(a: Complex<T>, b: Complex<T>) -> Complex<T> {
    checked_div(a, b).expect("complex integer division by zero or quotient out of range")
}

#[inline]
pub(crate) fn signed_div_i128(a: Complex<i128>, b: Complex<i128>) -> Complex<i128> {
    let denominator = Wide::signed_product(b.re, b.re).add(Wide::signed_product(b.im, b.im));
    assert!(
        denominator != Wide::ZERO,
        "complex integer division by zero or quotient out of range"
    );
    let real = Wide::signed_product(a.re, b.re).add(Wide::signed_product(a.im, b.im));
    let imaginary = Wide::signed_product(a.im, b.re).sub(Wide::signed_product(a.re, b.im));
    let narrow = |value: Wide| {
        value
            .signed_div(denominator)
            .expect("complex integer division by zero or quotient out of range")
    };
    Complex::new(narrow(real), narrow(imaginary))
}

#[inline]
fn unsigned_quotient<T: Copy + TryInto<u128> + TryFrom<u128>>(
    a: Complex<T>,
    b: Complex<T>,
) -> Option<Complex<T>> {
    let [ar, ai, br, bi] = [
        a.re.try_into().ok()?,
        a.im.try_into().ok()?,
        b.re.try_into().ok()?,
        b.im.try_into().ok()?,
    ];
    let denominator = Wide::product(br, br).add(Wide::product(bi, bi));
    if denominator == Wide::ZERO {
        return None;
    }
    let real = Wide::product(ar, br)
        .add(Wide::product(ai, bi))
        .div(denominator);
    let first = Wide::product(ai, br);
    let second = Wide::product(ar, bi);
    let imaginary = if first >= second {
        first.sub(second).div(denominator)
    } else if second.sub(first) < denominator {
        0 // A negative fraction truncates toward zero.
    } else {
        return None;
    };
    Some(Complex::new(
        T::try_from(real).ok()?,
        T::try_from(imaginary).ok()?,
    ))
}

#[inline]
pub(crate) fn unsigned_div<T: Copy + TryInto<u128> + TryFrom<u128>>(
    a: Complex<T>,
    b: Complex<T>,
) -> Complex<T> {
    unsigned_quotient(a, b).expect("complex integer division by zero or quotient out of range")
}

#[inline]
pub(crate) fn wrapping_div<T: NumericElement>(
    a: Complex<T>,
    b: Complex<T>,
    wrap: impl Fn(i128) -> T,
) -> Complex<T> {
    // A zero divisor panics like the scalar wrapper `/` (#283): a fabricated
    // zero quotient would be indistinguishable from a real one. Every
    // wrapping component widens to `i128`, so `None` is a zero denominator.
    match widened(a, b).and_then(quotient) {
        Some([re, im]) => Complex::new(wrap(re), wrap(im)),
        None => panic!("complex integer division by zero or quotient out of range"),
    }
}

#[inline]
pub(super) fn abs<T: NumericElement>(z: Complex<T>) -> Option<Complex<T>> {
    let [re, im] = widened_parts(z)?;
    let magnitude = squared_magnitude(re, im).isqrt();
    Some(Complex::new(saturated(magnitude.cast_signed()), T::ZERO))
}

#[inline]
pub(super) fn sqrt<T: NumericElement>(z: Complex<T>) -> Option<Complex<T>> {
    let [re, im] = widened_parts(z)?;
    let magnitude = squared_magnitude(re, im).isqrt().cast_signed();
    // Flooring the magnitude first does not change either integer root.
    // For example, u² <= (|z| + re)/2 iff the integer 2u² - re <= floor(|z|).
    let real = i128::midpoint(magnitude, re)
        .cast_unsigned()
        .isqrt()
        .cast_signed();
    let imaginary = i128::midpoint(magnitude, -re)
        .cast_unsigned()
        .isqrt()
        .cast_signed();
    Some(Complex::new(
        saturated(real),
        saturated(if im.is_negative() {
            -imaginary
        } else {
            imaginary
        }),
    ))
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
