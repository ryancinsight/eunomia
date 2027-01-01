//! Algebraic [`Field`]/[`OrderedField`] impls and scalar trait impls for
//! [`DoubleWord`].

use core::fmt;

use crate::ops::eft::DoubleWord;
use crate::relative_eq::RelativeEq;
use crate::traits::private::{ComplexComponent, Sealed};
use crate::traits::{Field, FloatElement, NumericElement, OrderedField, RealElement, RealField};
use crate::types::{Complex32, Complex64, F32, F64};

impl Field for f32 {
    #[inline]
    fn zero() -> Self {
        0.0
    }
    #[inline]
    fn one() -> Self {
        1.0
    }
    #[inline]
    fn is_zero(&self) -> bool {
        *self == 0.0
    }
    #[inline]
    fn recip(self) -> Self {
        1.0 / self
    }
    #[inline]
    fn from_i64(n: i64) -> Self {
        n as Self
    }
}

impl OrderedField for f32 {
    #[inline]
    fn abs(self) -> Self {
        f32::abs(self)
    }
}

impl Field for f64 {
    #[inline]
    fn zero() -> Self {
        0.0
    }
    #[inline]
    fn one() -> Self {
        1.0
    }
    #[inline]
    fn is_zero(&self) -> bool {
        *self == 0.0
    }
    #[inline]
    fn recip(self) -> Self {
        1.0 / self
    }
    #[inline]
    fn from_i64(n: i64) -> Self {
        n as Self
    }
}

impl OrderedField for f64 {
    #[inline]
    fn abs(self) -> Self {
        f64::abs(self)
    }
}

impl Field for F32 {
    #[inline]
    fn zero() -> Self {
        Self(0.0)
    }
    #[inline]
    fn one() -> Self {
        Self(1.0)
    }
    #[inline]
    fn is_zero(&self) -> bool {
        self.0 == 0.0
    }
    #[inline]
    fn recip(self) -> Self {
        Self(1.0 / self.0)
    }
    #[inline]
    fn from_i64(n: i64) -> Self {
        Self(n as f32)
    }
}

impl OrderedField for F32 {
    #[inline]
    fn abs(self) -> Self {
        Self(self.0.abs())
    }
}

impl Field for F64 {
    #[inline]
    fn zero() -> Self {
        Self(0.0)
    }
    #[inline]
    fn one() -> Self {
        Self(1.0)
    }
    #[inline]
    fn is_zero(&self) -> bool {
        self.0 == 0.0
    }
    #[inline]
    fn recip(self) -> Self {
        Self(1.0 / self.0)
    }
    #[inline]
    fn from_i64(n: i64) -> Self {
        Self(n as f64)
    }
}

impl OrderedField for F64 {
    #[inline]
    fn abs(self) -> Self {
        Self(self.0.abs())
    }
}

impl Field for Complex32 {
    #[inline]
    fn zero() -> Self {
        Self::new(0.0, 0.0)
    }
    #[inline]
    fn one() -> Self {
        Self::new(1.0, 0.0)
    }
    #[inline]
    fn from_i64(n: i64) -> Self {
        Self::new(n as f32, 0.0)
    }
}

impl Field for Complex64 {
    #[inline]
    fn zero() -> Self {
        Self::new(0.0, 0.0)
    }
    #[inline]
    fn one() -> Self {
        Self::new(1.0, 0.0)
    }
    #[inline]
    fn from_i64(n: i64) -> Self {
        Self::new(n as f64, 0.0)
    }
}

impl Field for DoubleWord {
    #[inline]
    fn zero() -> Self {
        Self::from_raw(0.0, 0.0)
    }
    #[inline]
    fn one() -> Self {
        Self::from_raw(1.0, 0.0)
    }
    #[inline]
    fn is_zero(&self) -> bool {
        self.hi == 0.0 && self.lo == 0.0
    }
    #[inline]
    fn recip(self) -> Self {
        DoubleWord::recip(self)
    }
    #[inline]
    fn from_i64(n: i64) -> Self {
        let hi = n as f64;
        // Exact error when `|n| > 2^53`: compute the low residual in `i128`.
        if hi.is_finite() && hi.abs() < 9_223_372_036_854_775_808.0 {
            let rem = i128::from(n) - (hi as i128);
            Self::from_sum(hi, rem as f64)
        } else {
            Self::from_f64(hi)
        }
    }
}

impl OrderedField for DoubleWord {
    #[inline]
    fn abs(self) -> Self {
        DoubleWord::abs(self)
    }
}

impl fmt::Display for DoubleWord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_f64())
    }
}

impl From<f64> for DoubleWord {
    #[inline]
    fn from(value: f64) -> Self {
        Self::from_f64(value)
    }
}

impl From<f32> for DoubleWord {
    #[inline]
    fn from(value: f32) -> Self {
        Self::from_f64(f64::from(value))
    }
}

impl RelativeEq for DoubleWord {
    type Epsilon = Self;

    #[inline]
    fn default_epsilon() -> Self::Epsilon {
        <Self as RealField>::EPSILON
    }

    #[inline]
    fn default_max_relative() -> Self::Epsilon {
        <Self as RealField>::EPSILON
    }

    #[inline]
    fn relative_eq(
        &self,
        other: &Self,
        epsilon: Self::Epsilon,
        max_relative: Self::Epsilon,
    ) -> bool {
        if self.is_nan() || other.is_nan() {
            return false;
        }
        if *self == *other {
            return true;
        }
        if !self.is_finite() || !other.is_finite() {
            return false;
        }
        let diff = (*self - *other).abs();
        if diff <= epsilon {
            return true;
        }
        let scale = DoubleWord::abs(*self).max_scalar(DoubleWord::abs(*other));
        diff <= max_relative * scale
    }
}

impl Sealed for DoubleWord {}

/// Certify an exactly representable two-word result for promoted inputs.
/// Nonzero factors in [2^-450, 2^450] have products on the 2^-1004
/// lattice and below 2^901. Even Dekker's split intermediates are safe.
/// Require each correction addition to be exact. Then the last `TwoSum`
/// rounds the exact total and supplies its exact residual. A zero head
/// delegates logical signed-zero handling to the accumulator.
#[inline]
fn exact_short(
    [a, c]: [DoubleWord; 2],
    [b, d]: [DoubleWord; 2],
    e: DoubleWord,
) -> Option<DoubleWord> {
    if ![a, b, c, d, e].iter().all(|x| x.lo == 0.0) {
        return None;
    }
    promoted(a.hi, b.hi, c.hi, d.hi, e.hi)
}

#[inline]
fn promoted(a: f64, b: f64, c: f64, d: f64, e: f64) -> Option<DoubleWord> {
    use crate::ops::eft::{two_prod, two_sum};
    const MIN: f64 = f64::from_bits((1023 - 450) << 52);
    const MAX: f64 = f64::from_bits((1023 + 450) << 52);
    if ![a, b, c, d, e]
        .iter()
        .all(|x| *x == 0.0 || (MIN..=MAX).contains(&x.abs()))
    {
        return None;
    }
    let (p, r) = two_prod(a, b);
    let (q, s) = two_prod(c, d);
    let (h, t) = two_sum(p, q);
    let (head, u) = two_sum(h, e);
    let (v, x) = two_sum(r, s);
    let (w, y) = two_sum(t, u);
    let (tail, z) = two_sum(v, w);
    if x != 0.0 || y != 0.0 || z != 0.0 {
        return None;
    }
    let (hi, lo) = two_sum(head, tail);
    (hi != 0.0).then(|| DoubleWord::from_raw(hi, if lo == 0.0 { 0.0 } else { lo }))
}

/// Exact reductions for opposite products and common-weight interpolation.
/// Sign-sensitive exact zeros and special operands go to the accumulator.
#[inline]
fn reduce_pair(
    [a, c]: [DoubleWord; 2],
    [b, d]: [DoubleWord; 2],
    e: DoubleWord,
) -> Option<DoubleWord> {
    if a.hi == -c.hi && b.hi == d.hi {
        // Opposite finite products cancel even outside binary64 range.
        if a.lo == -c.lo
            && b.lo == d.lo
            && a.is_finite()
            && b.is_finite()
            && e.is_finite()
            && e.hi != -e.lo
        {
            let pair = DoubleWord::from_sum(e.hi, e.lo);
            return Some(if !pair.hi.is_finite() || pair.lo == 0.0 {
                DoubleWord::from_f64(pair.hi)
            } else {
                pair
            });
        }
        // (h+x)(k+y) - (h-x)(k-y) = 2hy + 2xk.
        // Doubling finite tails is exact unless it overflows, which
        // the bounded product certificate rejects.
        if a.lo == c.lo && b.lo == -d.lo && e.lo == 0.0 {
            return promoted(a.hi, 2.0 * b.lo, 2.0 * a.lo, b.hi, e.hi);
        }
    }
    if b == d && b.lo == 0.0 && a.lo == 0.0 && c.lo == 0.0 && e.lo == 0.0 {
        return tiny_weighted(a.hi, c.hi, b.hi, e.hi);
    }
    None
}

/// For inputs up to the first normal binade, bits are integer ticks
/// of 2^-1074. A shared weight in [2^-16, 1) has at most 68 fractional
/// bits, so the exact numerator fits in 124 signed bits. Only return
/// a result when one binary64 word suffices, including the zero sign.
#[inline]
fn tiny_weighted(a: f64, c: f64, w: f64, e: f64) -> Option<DoubleWord> {
    const LIMIT: u64 = 1 << 53;
    if !(1.0 / 65536.0..1.0).contains(&w) || [a, c, e].iter().any(|x| x.abs().to_bits() >= LIMIT) {
        return None;
    }
    let ticks = |x: f64| {
        let n = i128::from(x.abs().to_bits());
        if x.is_sign_negative() {
            -n
        } else {
            n
        }
    };
    let bits = w.to_bits();
    let shift = 1075 - (bits >> 52);
    let sig = i128::from((bits & ((1 << 52) - 1)) | (1 << 52));
    let total = (ticks(a) + ticks(c)) * sig + (ticks(e) << shift);
    if total == 0 {
        return None;
    }
    let n = total.unsigned_abs();
    let q = n >> shift;
    let half = 1_u128 << (shift - 1);
    let rem = n & ((half << 1) - 1);
    let rounded = q + u128::from(rem > half || (rem == half && q & 1 != 0));
    if rounded >= u128::from(LIMIT) {
        return None;
    }
    let sign = u64::from(total < 0) << 63;
    Some(DoubleWord::from_f64(f64::from_bits(sign | rounded as u64)))
}

impl ComplexComponent for DoubleWord {
    #[inline]
    fn component_fmadd<const SUBTRACT: bool>(
        left: [Self; 2],
        right: [Self; 2],
        addend: Self,
    ) -> Self {
        let second = if SUBTRACT { -left[1] } else { left[1] };
        if let Some(pair) = exact_short([left[0], second], right, addend) {
            return pair;
        }
        if let Some(pair) = reduce_pair([left[0], second], right, addend) {
            return pair;
        }
        crate::ops::double_word_total(
            &[left[0], second, addend],
            Some(&[right[0], right[1], Self::ONE]),
        )
    }

    #[inline]
    fn component_dot(left: &[Self], right: &[Self]) -> Self {
        crate::ops::double_word_total(left, Some(right))
    }

    #[inline]
    fn component_sum(values: &[Self]) -> Self {
        crate::ops::double_word_total(values, None)
    }

    #[inline]
    fn component_narrow(value: f64) -> Self {
        Self::from_f64(value)
    }
}

impl NumericElement for DoubleWord {
    const ZERO: Self = Self::from_raw(0.0, 0.0);
    const ONE: Self = Self::from_raw(1.0, 0.0);
    const NAN: Self = Self::from_raw(f64::NAN, f64::NAN);
    const INFINITY: Self = Self::from_raw(f64::INFINITY, 0.0);
    const BYTE_WIDTH: usize = 16;
    const ALL_ONES: Self = Self::from_raw(f64::from_bits(u64::MAX), f64::from_bits(u64::MAX));
    const SIGN_MASK: Self = Self::from_raw(-0.0, -0.0);
    const MIN_VALUE: Self = Self::from_raw(f64::NEG_INFINITY, 0.0);
    const MAX_VALUE: Self = Self::from_raw(f64::INFINITY, 0.0);

    #[inline]
    fn abs(self) -> Self {
        DoubleWord::abs(self)
    }

    #[inline]
    fn scalar_fmadd(self, b: Self, c: Self) -> Self {
        // A negative zero padding term preserves an all-negative zero sum.
        Self::component_fmadd::<false>([self, Self::from_f64(-0.0)], [b, Self::ONE], c)
    }

    #[inline]
    fn sqrt(self) -> Self {
        DoubleWord::sqrt(self)
    }

    #[inline]
    fn is_finite(self) -> bool {
        self.hi.is_finite() && self.lo.is_finite()
    }

    #[inline]
    fn is_nan(self) -> bool {
        self.hi.is_nan() || self.lo.is_nan()
    }

    #[inline]
    fn to_f64(self) -> f64 {
        self.hi
    }

    #[inline]
    fn bitand(self, rhs: Self) -> Self {
        Self::from_raw(
            f64::from_bits(self.hi.to_bits() & rhs.hi.to_bits()),
            f64::from_bits(self.lo.to_bits() & rhs.lo.to_bits()),
        )
    }

    #[inline]
    fn bitor(self, rhs: Self) -> Self {
        Self::from_raw(
            f64::from_bits(self.hi.to_bits() | rhs.hi.to_bits()),
            f64::from_bits(self.lo.to_bits() | rhs.lo.to_bits()),
        )
    }

    #[inline]
    fn bitxor(self, rhs: Self) -> Self {
        Self::from_raw(
            f64::from_bits(self.hi.to_bits() ^ rhs.hi.to_bits()),
            f64::from_bits(self.lo.to_bits() ^ rhs.lo.to_bits()),
        )
    }

    #[inline]
    fn count_ones(self) -> u32 {
        self.hi.to_bits().count_ones() + self.lo.to_bits().count_ones()
    }
}

impl RealElement for DoubleWord {}

/// Smallest magnitude (`2^-968`) where a 106-bit [`DoubleWord`] retains full
/// normal precision without subnormal rounding in its low word or `two_prod`
/// residuals.
const DOUBLE_WORD_MIN_NORMAL: f64 = f64::from_bits((1023 - 968) << 52);

impl FloatElement for DoubleWord {
    type Accumulator = Self;

    #[inline]
    fn from_f32(val: f32) -> Self {
        Self::from_f64(f64::from(val))
    }

    #[inline]
    fn from_f64(val: f64) -> Self {
        Self::from_f64(val)
    }

    #[inline]
    fn to_f32(self) -> f32 {
        DoubleWord::to_f64(self) as f32
    }

    #[inline]
    fn is_normal(self) -> bool {
        self.is_finite()
            && self.hi.abs() >= DOUBLE_WORD_MIN_NORMAL
            && (self.hi + self.lo).abs() >= DOUBLE_WORD_MIN_NORMAL
    }

    #[inline]
    fn signum(self) -> Self {
        if self.is_nan() {
            Self::NAN
        } else {
            Self::from_f64(libm::copysign(1.0, self.hi))
        }
    }

    #[inline]
    fn binary_exponent(self) -> Option<i32> {
        if self.is_finite() && self.hi != 0.0 {
            Some(libm::ilogb(self.hi))
        } else {
            None
        }
    }

    #[inline]
    fn scale_binary(self, exponent: i32) -> Self {
        DoubleWord::scale_binary(self, exponent)
    }

    #[inline]
    fn powi(self, n: i32) -> Self {
        if n == 0 {
            return Self::ONE;
        }
        let negative = n < 0;
        let mut exp = n.unsigned_abs();
        let mut base = self;
        let mut acc = Self::ONE;
        while exp > 0 {
            if exp & 1 == 1 {
                acc *= base;
            }
            exp >>= 1;
            if exp > 0 {
                base *= base;
            }
        }
        if negative {
            acc.recip()
        } else {
            acc
        }
    }

    #[inline]
    fn recip(self) -> Self {
        DoubleWord::recip(self)
    }

    #[inline]
    fn floor(self) -> Self {
        let fhi = libm::floor(self.hi);
        if fhi == self.hi {
            let flo = libm::floor(self.lo);
            Self::from_sum(fhi, flo)
        } else {
            Self::from_f64(fhi)
        }
    }

    #[inline]
    fn ceil(self) -> Self {
        let chi = libm::ceil(self.hi);
        if chi == self.hi {
            let clo = libm::ceil(self.lo);
            Self::from_sum(chi, clo)
        } else {
            Self::from_f64(chi)
        }
    }

    #[inline]
    fn trunc(self) -> Self {
        if self.hi.is_sign_negative() {
            self.ceil()
        } else {
            self.floor()
        }
    }

    #[inline]
    fn round_ties_even(self) -> Self {
        let f = self.floor();
        let frac = self - f;
        let half = Self::from_raw(0.5, 0.0);
        if frac > half {
            f + Self::ONE
        } else if frac < half {
            f
        } else {
            let half_f = f.scale_binary(-1);
            if half_f.floor() == half_f {
                f
            } else {
                f + Self::ONE
            }
        }
    }
}

impl RealField for DoubleWord {
    const PI: Self = Self::from_raw(core::f64::consts::PI, 1.224_646_799_147_353_2e-16);
    const TAU: Self = Self::from_raw(core::f64::consts::TAU, 2.449_293_598_294_706_4e-16);
    const FRAC_PI_2: Self = Self::from_raw(core::f64::consts::FRAC_PI_2, 6.123_233_995_736_766e-17);
    const E: Self = Self::from_raw(core::f64::consts::E, 1.445_646_891_729_250_2e-16);
    const LN_2: Self = Self::from_raw(core::f64::consts::LN_2, 2.319_046_813_846_299_6e-17);
    const LN_10: Self = Self::from_raw(core::f64::consts::LN_10, -2.170_756_223_382_249_4e-16);
    const SQRT_2: Self = Self::from_raw(core::f64::consts::SQRT_2, -9.667_293_313_452_913e-17);
    const EPSILON: Self = Self::from_raw(f64::from_bits((1023 - 105) << 52), 0.0);
    const MIN_POSITIVE: Self = Self::from_raw(f64::MIN_POSITIVE, 0.0);

    #[inline]
    fn min_value() -> Self {
        Self::from_raw(f64::MIN, 0.0)
    }

    #[inline]
    fn max_value() -> Self {
        Self::from_raw(f64::MAX, 0.0)
    }

    #[inline]
    fn copysign(self, sign: Self) -> Self {
        if self.hi.is_sign_negative() == sign.hi.is_sign_negative() {
            self
        } else {
            -self
        }
    }

    #[inline]
    fn is_sign_positive(self) -> bool {
        self.hi.is_sign_positive()
    }

    #[inline]
    fn next_up(self) -> Self {
        if self.is_nan() || self.hi == f64::INFINITY {
            return self;
        }
        Self::from_sum(self.hi, self.lo.next_up())
    }

    #[inline]
    fn next_down(self) -> Self {
        if self.is_nan() || self.hi == f64::NEG_INFINITY {
            return self;
        }
        Self::from_sum(self.hi, self.lo.next_down())
    }
}
