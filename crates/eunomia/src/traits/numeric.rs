//! The core [`NumericElement`] trait — the monomorphization extension point
//! for operations across all numeric precisions.

use super::{private, TryFromCount};

mod extrema;

/// Core numeric element trait. The main extension point for monomorphized operations across all precisions.
///
/// # Source constructors
///
/// A count enters any element through
/// [`try_from_count`](TryFromCount::try_from_count), which is exact for
/// integers and refuses a count outside their range; float code calls the
/// infallible [`FloatElement::from_count`](super::FloatElement::from_count).
/// [`from_f64`](super::FloatElement::from_f64) lives on `FloatElement`
/// (precision-correct for [`F16`](crate::F16) and [`Bf16`](crate::Bf16)).
pub trait NumericElement:
    private::Sealed
    + TryFromCount
    + Copy
    + Default
    + Send
    + Sync
    + 'static
    + PartialOrd
    + PartialEq
    + core::fmt::Debug
    + core::ops::Add<Output = Self>
    + core::ops::AddAssign
    + core::ops::Sub<Output = Self>
    + core::ops::SubAssign
    + core::ops::Mul<Output = Self>
    + core::ops::MulAssign
    + core::ops::Div<Output = Self>
{
    /// Additive identity.
    const ZERO: Self;
    /// Multiplicative identity.
    const ONE: Self;
    /// IEEE 754 not-a-number sentinel.
    const NAN: Self;
    /// IEEE 754 positive infinity.
    const INFINITY: Self;
    /// Number of bytes per element.
    const BYTE_WIDTH: usize;
    /// Bitwise representation with all bits set to 1.
    const ALL_ONES: Self;
    /// Sign-bit mask for each signed component in the element's representation.
    ///
    /// XOR flips each floating-point component's sign, including signed zero.
    /// For two's-complement integers it flips the sign bit without computing
    /// arithmetic negation.
    /// Used by the default `SimdKernel::neg` implementation (hermes-simd-core) to
    /// avoid subtraction, which is not universally available across SIMD backends.
    const SIGN_MASK: Self;

    /// Absolute value.
    ///
    /// For a signed integer, `abs(MIN)` saturates to `MAX`, because `|MIN|` is
    /// not representable; the result is never negative and never panics, in
    /// every build profile. For a signed integer complex value, the real
    /// component is the floor of its magnitude, saturated to the component
    /// range.
    fn abs(self) -> Self;
    /// Scalar fused multiply-add: `(self * b) + c`.
    ///
    /// Native-width real floats round once. Reduced-format real scalars
    /// evaluate the fused operation in `f32` and then narrow to their format.
    ///
    /// For [`Complex<T>`](crate::Complex), each floating-point component is
    /// evaluated as an exact sum of two products and one addend, then rounded
    /// once to the component format (nearest, ties to even):
    ///
    /// ```text
    /// re = round(a.re * b.re - a.im * b.im + c.re)
    /// im = round(a.re * b.im + a.im * b.re + c.im)
    /// ```
    ///
    /// A NaN operand, a zero times infinity, or opposing infinite terms
    /// produce NaN in the affected component. Other infinite terms produce
    /// signed infinity. Finite overflow follows the format's infinity or
    /// saturation policy. A nonzero result rounded to zero keeps its sign.
    /// An exact zero is negative only when all three terms are negative zeros.
    ///
    /// Complex integer components evaluate the same expressions with modular
    /// wrapping arithmetic.
    fn scalar_fmadd(self, b: Self, c: Self) -> Self;
    /// Square root. Floats follow IEEE 754 (`NaN` for negative inputs); integers
    /// return the exact floor integer square root (`isqrt`), with negative signed
    /// inputs defined to return 0 (integers have no `NaN` to signal the domain
    /// error). No `f64` round-trip, so the integer result is exact for all operands.
    /// For signed integer complex values, the principal square root is
    /// truncated toward zero in each component.
    fn sqrt(self) -> Self;
    /// Returns true if finite.
    fn is_finite(self) -> bool;
    /// Returns true if NaN.
    fn is_nan(self) -> bool;
    /// Cast to f64.
    fn to_f64(self) -> f64;
    /// Bitwise AND.
    fn bitand(self, rhs: Self) -> Self;
    /// Bitwise OR.
    fn bitor(self, rhs: Self) -> Self;
    /// Bitwise XOR.
    fn bitxor(self, rhs: Self) -> Self;
    /// Count set bits (population count).
    fn count_ones(self) -> u32;

    /// Elementwise minimum with the provider's real-scalar special-value contract.
    ///
    /// For real floating-point values, a single NaN is ignored and the
    /// non-NaN operand is returned; two NaNs produce a NaN. `min(-0, +0)` is
    /// `-0` in the wrapper default in either operand order.
    /// Native `f32` and `f64` may return either zero on this tie.
    /// The default uses `PartialOrd` for other values.
    /// Integer implementations take the ordinary comparison path because their
    /// `NAN` sentinel is not a NaN value.
    ///
    /// ```
    /// use eunomia::{F32, NumericElement};
    ///
    /// let zero = F32(0.0);
    /// let negative_zero = F32(-0.0);
    /// let expected = (-0.0_f32).to_bits();
    /// assert_eq!(zero.min_scalar(negative_zero).0.to_bits(), expected);
    /// assert_eq!(negative_zero.min_scalar(zero).0.to_bits(), expected);
    /// ```
    #[inline(always)]
    fn min_scalar(self, other: Self) -> Self
    where
        Self: PartialOrd,
    {
        extrema::select::<Self, false>(self, other)
    }

    /// Elementwise maximum with the provider's real-scalar special-value contract.
    ///
    /// For real floating-point values, a single NaN is ignored and the
    /// non-NaN operand is returned; two NaNs produce a NaN. `max(-0, +0)` is
    /// `+0` in the wrapper default in either operand order.
    /// Native `f32` and `f64` may return either zero on this tie.
    /// The default uses `PartialOrd` for other values.
    /// Integer implementations take the ordinary comparison path because their
    /// `NAN` sentinel is not a NaN value.
    ///
    /// ```
    /// use eunomia::{F32, NumericElement};
    ///
    /// let zero = F32(0.0);
    /// let negative_zero = F32(-0.0);
    /// let expected = 0.0_f32.to_bits();
    /// assert_eq!(zero.max_scalar(negative_zero).0.to_bits(), expected);
    /// assert_eq!(negative_zero.max_scalar(zero).0.to_bits(), expected);
    /// ```
    #[inline(always)]
    fn max_scalar(self, other: Self) -> Self
    where
        Self: PartialOrd,
    {
        extrema::select::<Self, true>(self, other)
    }

    /// For the ordered real element types (float formats and integers), the
    /// identity element of `Max` reductions: the least value of the type.
    ///
    /// For a float format this is the negation of [`INFINITY`](Self::INFINITY):
    /// negative infinity where the format encodes infinity (so an infinite
    /// operand still reduces to itself), and the saturated most negative
    /// finite value for `Bf4`, `F8` and `F4`, which have no infinity encoding.
    /// For integers it is `MIN`.
    ///
    /// Where the format encodes infinity this is not the most negative finite
    /// value; that is [`RealField::min_value`](crate::RealField::min_value).
    ///
    /// `Complex<T>` leaves distinct pairs unordered, so it
    /// has no least value under that order. Its `max_scalar` orders by the real
    /// part, then the imaginary part, so the constant is the componentwise pair
    /// `(T::MIN_VALUE, T::MIN_VALUE)`, the least pair of that lexicographic
    /// order: a `Max` fold seeded with it returns any element without a NaN
    /// component unchanged.
    const MIN_VALUE: Self;

    /// For the ordered real element types (float formats and integers), the
    /// identity element of `Min` reductions: the greatest value of the type.
    ///
    /// For a float format this is [`INFINITY`](Self::INFINITY): positive
    /// infinity where the format encodes infinity (so an infinite operand still
    /// reduces to itself), and the saturated largest finite value for `Bf4`,
    /// `F8` and `F4`, which have no infinity encoding. For integers it is
    /// `MAX`.
    ///
    /// Where the format encodes infinity this is not the largest finite value;
    /// that is [`RealField::max_value`](crate::RealField::max_value).
    ///
    /// `Complex<T>` leaves distinct pairs unordered, so it
    /// has no greatest value under that order. Its `min_scalar` orders by the
    /// real part, then the imaginary part, so the constant is the componentwise
    /// pair `(T::MAX_VALUE, T::MAX_VALUE)`, the greatest pair of that
    /// lexicographic order: a `Min` fold seeded with it returns any element
    /// without a NaN component unchanged.
    const MAX_VALUE: Self;

    /// Saturating addition.
    ///
    /// For floats this is identical to `+` (IEEE 754 already saturates at ±∞).
    /// Integer implementations **must** override this with the native
    /// `saturating_add`; the default `self + rhs` would silently wrap in
    /// release / panic in debug on integer overflow — which is the bug
    /// ATLAS-EUNOMIA-044 closed. Every primitive integer and integer-wrapper
    /// impl in this crate already overrides; treat that as a hard rule when
    /// adding a new `NumericElement` impl for an integer type.
    #[inline(always)]
    fn saturating_add(self, rhs: Self) -> Self {
        self + rhs
    }

    /// Saturating multiplication.
    ///
    /// For floats this is identical to `*` (IEEE 754 already saturates at ±∞).
    /// Integer implementations **must** override this with the native
    /// `saturating_mul`; see [`Self::saturating_add`] for the rationale and the
    /// ATLAS-EUNOMIA-044 history.
    #[inline(always)]
    fn saturating_mul(self, rhs: Self) -> Self {
        self * rhs
    }

    /// Checked addition: returns `Some(self + rhs)` or `None` on integer overflow.
    ///
    /// Float types always return `Some` since their arithmetic never overflows
    /// to undefined behaviour (they produce ±∞ or NaN instead).
    /// Integer implementations **must** override this with the native
    /// `checked_add`; the default `Some(self + rhs)` would silently wrap in
    /// release / panic in debug on integer overflow. Every primitive integer
    /// and integer-wrapper impl in this crate already overrides; treat that
    /// as a hard rule when adding a new `NumericElement` impl for an integer
    /// type.
    #[inline(always)]
    fn checked_add(self, rhs: Self) -> Option<Self> {
        Some(self + rhs)
    }

    /// Checked multiplication: returns the product or `None` on integer overflow.
    /// Integer complex products combine the widened partial products before
    /// checking whether each final component fits.
    ///
    /// Float types always return `Some` (see [`NumericElement::checked_add`]).
    /// Integer implementations **must** override with the native
    /// `checked_mul`; see [`NumericElement::checked_add`] for the rationale.
    #[inline(always)]
    fn checked_mul(self, rhs: Self) -> Option<Self> {
        Some(self * rhs)
    }

    /// Wrapping addition: `self + rhs`, wrapping around at the type's
    /// boundary on overflow instead of panicking or saturating.
    ///
    /// For floats this is identical to `+` (IEEE 754 has no wraparound —
    /// magnitudes that overflow the format saturate to infinity). Integer
    /// implementations **must** override this with the native
    /// `wrapping_add`; the default `self + rhs` would panic in debug / be
    /// undefined to reason about in release on integer overflow. Every
    /// primitive integer and integer-wrapper impl in this crate already
    /// overrides; treat that as a hard rule when adding a new
    /// `NumericElement` impl for an integer type.
    #[inline(always)]
    fn wrapping_add(self, rhs: Self) -> Self {
        self + rhs
    }

    /// Wrapping subtraction: `self - rhs`, wrapping around at the type's
    /// boundary on overflow instead of panicking or saturating.
    ///
    /// For floats this is identical to `-`. Integer implementations
    /// **must** override this with the native `wrapping_sub`; see
    /// [`Self::wrapping_add`] for the rationale.
    #[inline(always)]
    fn wrapping_sub(self, rhs: Self) -> Self {
        self - rhs
    }

    /// Wrapping multiplication: `self * rhs`, wrapping around at the type's
    /// boundary on overflow instead of panicking or saturating.
    ///
    /// For floats this is identical to `*`. Integer implementations
    /// **must** override this with the native `wrapping_mul`; see
    /// [`Self::wrapping_add`] for the rationale.
    #[inline(always)]
    fn wrapping_mul(self, rhs: Self) -> Self {
        self * rhs
    }

    /// Checked division: `Some(self / rhs)`, or `None` when the division is
    /// undefined for the type — a zero divisor, or (for signed integers)
    /// `Self::MIN_VALUE / -1`, whose mathematical result overflows the
    /// representable range. Integer complex quotients use widened intermediates
    /// and truncate each component toward zero before checking the range.
    ///
    /// Float types always return `Some(self / rhs)`: IEEE 754 division by
    /// zero produces `±∞` or `NaN`, never undefined behaviour. Integer
    /// implementations **must** override this with the native
    /// `checked_div`; the default `Some(self / rhs)` would panic on a zero
    /// divisor or on `MIN_VALUE / -1`. Every primitive integer and
    /// integer-wrapper impl in this crate already overrides; treat that as
    /// a hard rule when adding a new `NumericElement` impl for an integer
    /// type.
    #[inline(always)]
    fn checked_div(self, rhs: Self) -> Option<Self> {
        Some(self / rhs)
    }
}
