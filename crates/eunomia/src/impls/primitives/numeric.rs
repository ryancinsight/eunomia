//! `NumericElement` impls for primitive floats and signed/unsigned integers.

use crate::traits::{private, NumericElement};
use crate::types::Complex;

/// Shared `NumericElement` body for the primitive float types. The two widths
/// differ only in their constants, the `no_std` `abs` bit mask, the `libm` fused
/// multiply-add / square-root entry points, and the `to_f64` widening (identity
/// for `f64`); the bitwise ops, `count_ones`, and the native `min`/`max`
/// overrides are width-independent.
macro_rules! impl_numeric_element_float {
    (
        $t:ty,
        $byte_width:expr,
        $all_ones:expr,
        $sign_mask:expr,
        $abs_mask:expr,
        $fma:path,
        $sqrt:path,
        $to_f64:expr
    ) => {
        impl NumericElement for $t {
            const ZERO: Self = 0.0;
            const ONE: Self = 1.0;
            const NAN: Self = <$t>::NAN;
            const INFINITY: Self = <$t>::INFINITY;
            const BYTE_WIDTH: usize = $byte_width;
            const ALL_ONES: Self = $all_ones;
            const SIGN_MASK: Self = $sign_mask;
            const MIN_VALUE: Self = <$t>::NEG_INFINITY;
            const MAX_VALUE: Self = <$t>::INFINITY;

            #[inline(always)]
            fn abs(self) -> Self {
                #[cfg(feature = "std")]
                {
                    self.abs()
                }
                #[cfg(not(feature = "std"))]
                {
                    <$t>::from_bits(self.to_bits() & $abs_mask)
                }
            }
            #[inline(always)]
            fn scalar_fmadd(self, b: Self, c: Self) -> Self {
                #[cfg(feature = "std")]
                {
                    self.mul_add(b, c)
                }
                #[cfg(not(feature = "std"))]
                {
                    $fma(self, b, c)
                }
            }
            #[inline(always)]
            fn sqrt(self) -> Self {
                #[cfg(feature = "std")]
                {
                    self.sqrt()
                }
                #[cfg(not(feature = "std"))]
                {
                    $sqrt(self)
                }
            }
            #[inline(always)]
            fn is_finite(self) -> bool {
                self.is_finite()
            }
            #[inline(always)]
            fn is_nan(self) -> bool {
                self.is_nan()
            }
            #[inline(always)]
            fn to_f64(self) -> f64 {
                $to_f64(self)
            }
            #[inline(always)]
            fn bitand(self, rhs: Self) -> Self {
                Self::from_bits(self.to_bits() & rhs.to_bits())
            }
            #[inline(always)]
            fn bitor(self, rhs: Self) -> Self {
                Self::from_bits(self.to_bits() | rhs.to_bits())
            }
            #[inline(always)]
            fn bitxor(self, rhs: Self) -> Self {
                Self::from_bits(self.to_bits() ^ rhs.to_bits())
            }
            #[inline(always)]
            fn count_ones(self) -> u32 {
                self.to_bits().count_ones()
            }
            /// Native float `min` ignores a single NaN and may return either signed zero on a tie.
            #[inline(always)]
            fn min_scalar(self, other: Self) -> Self {
                self.min(other)
            }
            /// Native float `max` ignores a single NaN and may return either signed zero on a tie.
            #[inline(always)]
            fn max_scalar(self, other: Self) -> Self {
                self.max(other)
            }
        }
    };
}

impl_numeric_element_float!(
    f32,
    4,
    f32::from_bits(0xFFFF_FFFF),
    f32::from_bits(0x8000_0000),
    0x7FFF_FFFF,
    libm::fmaf,
    libm::sqrtf,
    |x: f32| x as f64
);
impl_numeric_element_float!(
    f64,
    8,
    f64::from_bits(0xFFFF_FFFF_FFFF_FFFF),
    f64::from_bits(0x8000_0000_0000_0000),
    0x7FFF_FFFF_FFFF_FFFF,
    libm::fma,
    libm::sqrt,
    |x: f64| x
);

/// Shared `NumericElement` body for the built-in signed integer types. Differs
/// from [`impl_numeric_element_unsigned`] only in `ALL_ONES` (-1), `SIGN_MASK`
/// (`T::MIN`), and `abs`. `min_scalar`/`max_scalar` use the special-value-aware
/// trait defaults.
macro_rules! impl_numeric_element_signed {
    ($t:ty, $byte_width:expr) => {
        impl NumericElement for $t {
            const ZERO: Self = 0;
            const ONE: Self = 1;
            const NAN: Self = 0;
            const INFINITY: Self = 0;
            const BYTE_WIDTH: usize = $byte_width;
            const ALL_ONES: Self = -1;
            const SIGN_MASK: Self = <$t>::MIN;
            const MIN_VALUE: Self = <$t>::MIN;
            const MAX_VALUE: Self = <$t>::MAX;

            #[inline(always)]
            fn abs(self) -> Self {
                self.abs()
            }
            #[inline(always)]
            fn scalar_fmadd(self, b: Self, c: Self) -> Self {
                self.wrapping_mul(b).wrapping_add(c)
            }
            #[inline(always)]
            fn sqrt(self) -> Self {
                // Exact integer (floor) square root. The previous
                // `(self as f64).sqrt() as Self` rounded operands above 2^53 to f64
                // *before* taking the root, losing precision (e.g. `i64::MAX`).
                // `isqrt` is exact. Negative inputs have no real root and integers
                // have no NaN to signal it, so they return 0 (documented contract).
                if self < 0 {
                    0
                } else {
                    self.isqrt()
                }
            }
            #[inline(always)]
            fn is_finite(self) -> bool {
                true
            }
            #[inline(always)]
            fn is_nan(self) -> bool {
                false
            }
            #[inline(always)]
            fn to_f64(self) -> f64 {
                self as f64
            }
            #[inline(always)]
            fn bitand(self, rhs: Self) -> Self {
                self & rhs
            }
            #[inline(always)]
            fn bitor(self, rhs: Self) -> Self {
                self | rhs
            }
            #[inline(always)]
            fn bitxor(self, rhs: Self) -> Self {
                self ^ rhs
            }
            #[inline(always)]
            fn count_ones(self) -> u32 {
                self.count_ones()
            }
            #[inline(always)]
            fn saturating_add(self, rhs: Self) -> Self {
                self.saturating_add(rhs)
            }
            #[inline(always)]
            fn saturating_mul(self, rhs: Self) -> Self {
                self.saturating_mul(rhs)
            }
            #[inline(always)]
            fn checked_add(self, rhs: Self) -> Option<Self> {
                self.checked_add(rhs)
            }
            #[inline(always)]
            fn checked_mul(self, rhs: Self) -> Option<Self> {
                self.checked_mul(rhs)
            }
            /// Native `wrapping_add` replaces the trait's float default
            /// `self + rhs`, which has no wraparound semantics for integers.
            #[inline(always)]
            fn wrapping_add(self, rhs: Self) -> Self {
                self.wrapping_add(rhs)
            }
            /// Native `wrapping_sub`; see [`Self::wrapping_add`] for rationale.
            #[inline(always)]
            fn wrapping_sub(self, rhs: Self) -> Self {
                self.wrapping_sub(rhs)
            }
            /// Native `wrapping_mul`; see [`Self::wrapping_add`] for rationale.
            #[inline(always)]
            fn wrapping_mul(self, rhs: Self) -> Self {
                self.wrapping_mul(rhs)
            }
            /// Native `checked_div` returns `None` on a zero divisor or on
            /// `MIN / -1` (the one signed division whose mathematical result
            /// overflows the type), instead of the trait float default
            /// `Some(self / rhs)`, which would panic on either.
            #[inline(always)]
            fn checked_div(self, rhs: Self) -> Option<Self> {
                self.checked_div(rhs)
            }
        }
    };
}

impl_numeric_element_signed!(i8, 1);
impl_numeric_element_signed!(i16, 2);
impl_numeric_element_signed!(i32, 4);
impl_numeric_element_signed!(i64, 8);
impl_numeric_element_signed!(isize, core::mem::size_of::<isize>());

/// `Complex<T>` is a [`NumericElement`] for any component `T` that has a
/// negation, as in 0.12.1.
///
/// A [`RealElement`](crate::RealElement) component is the supported form. A
/// complex component (`Complex<Complex<T>>`) is still accepted so that 0.12.x
/// stays compatible, but it has no order: its `min_scalar` and `max_scalar`
/// return the second argument and its `sqrt` is not a principal root. Eunomia
/// 0.13.0 rejects it (ADR 0013).
///
/// # Examples
///
/// ```
/// use eunomia::{Complex, NumericElement};
///
/// fn element<T: NumericElement>() {}
///
/// element::<Complex<f64>>();
/// element::<Complex<f32>>();
/// ```
///
/// Generic code bounded the 0.12.1 way still compiles:
///
/// ```
/// use eunomia::{Complex, NumericElement};
///
/// fn element<T: NumericElement>() {}
///
/// fn generic<T: NumericElement + core::ops::Neg<Output = T>>() {
///     element::<Complex<T>>();
/// }
///
/// generic::<f64>();
/// ```
impl<T> NumericElement for Complex<T>
where
    T: NumericElement + core::ops::Neg<Output = T>,
{
    const ZERO: Self = Self::new(<T as NumericElement>::ZERO, <T as NumericElement>::ZERO);
    const ONE: Self = Self::new(<T as NumericElement>::ONE, <T as NumericElement>::ZERO);
    const NAN: Self = Self::new(<T as NumericElement>::NAN, <T as NumericElement>::ZERO);
    const INFINITY: Self = Self::new(<T as NumericElement>::INFINITY, <T as NumericElement>::ZERO);
    const BYTE_WIDTH: usize = 2 * <T as NumericElement>::BYTE_WIDTH;
    const ALL_ONES: Self = Self::new(
        <T as NumericElement>::ALL_ONES,
        <T as NumericElement>::ALL_ONES,
    );
    const SIGN_MASK: Self = Self::new(T::SIGN_MASK, T::SIGN_MASK);
    const MIN_VALUE: Self = Self::new(
        <T as NumericElement>::MIN_VALUE,
        <T as NumericElement>::MIN_VALUE,
    );
    const MAX_VALUE: Self = Self::new(
        <T as NumericElement>::MAX_VALUE,
        <T as NumericElement>::MAX_VALUE,
    );

    crate::impls::complex_integer::complex_integer_ops!();

    #[inline(always)]
    fn abs(self) -> Self {
        if let Some(result) = crate::impls::complex_integer::abs(self) {
            return result;
        }
        Self::new(
            (self.re * self.re + self.im * self.im).sqrt(),
            <T as NumericElement>::ZERO,
        )
    }

    #[inline(always)]
    fn scalar_fmadd(self, b: Self, c: Self) -> Self {
        let left = [self.re, self.im];
        Self::new(
            T::component_fmadd::<true>(left, [b.re, b.im], c.re),
            T::component_fmadd::<false>(left, [b.im, b.re], c.im),
        )
    }

    #[inline(always)]
    fn sqrt(self) -> Self {
        if let Some(result) = crate::impls::complex_integer::sqrt(self) {
            return result;
        }
        // One principal-root strategy across the inherent, `ComplexField`,
        // and trait routes: the scaled rectangular form with a sign-bit
        // branch (a `< 0` comparison cannot distinguish `-0` from `+0`).
        crate::types::principal_sqrt(self)
    }

    #[inline(always)]
    fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    #[inline(always)]
    fn is_nan(self) -> bool {
        self.re.is_nan() || self.im.is_nan()
    }

    #[inline(always)]
    fn to_f64(self) -> f64 {
        self.re.to_f64()
    }

    #[inline(always)]
    fn bitand(self, rhs: Self) -> Self {
        Self::new(self.re.bitand(rhs.re), self.im.bitand(rhs.im))
    }

    #[inline(always)]
    fn bitor(self, rhs: Self) -> Self {
        Self::new(self.re.bitor(rhs.re), self.im.bitor(rhs.im))
    }

    #[inline(always)]
    fn bitxor(self, rhs: Self) -> Self {
        Self::new(self.re.bitxor(rhs.re), self.im.bitxor(rhs.im))
    }

    #[inline(always)]
    fn count_ones(self) -> u32 {
        self.re.count_ones() + self.im.count_ones()
    }

    /// Selects by the real component, then by the imaginary component.
    /// Equal pairs retain the left operand's component encodings, including
    /// any differences in zero signs.
    /// Pairs with a NaN component are ignored unless both pairs contain NaNs,
    /// in which case the left operand is returned.
    ///
    /// ```
    /// use eunomia::{Complex64, NumericElement};
    ///
    /// let negative = Complex64::new(-0.0, 1.0);
    /// let positive = Complex64::new(0.0, 1.0);
    /// assert_eq!(negative.min_scalar(positive).re.to_bits(), (-0.0_f64).to_bits());
    /// ```
    #[inline(always)]
    fn min_scalar(self, other: Self) -> Self {
        if other.is_nan()
            || (!self.is_nan()
                && (self.re < other.re || (self.re == other.re && self.im <= other.im)))
        {
            self
        } else {
            other
        }
    }

    /// Selects by the real component, then by the imaginary component.
    /// Equal pairs retain the left operand's component encodings, including
    /// any differences in zero signs.
    /// Pairs with a NaN component are ignored unless both pairs contain NaNs,
    /// in which case the left operand is returned.
    #[inline(always)]
    fn max_scalar(self, other: Self) -> Self {
        if other.is_nan()
            || (!self.is_nan()
                && (self.re > other.re || (self.re == other.re && self.im >= other.im)))
        {
            self
        } else {
            other
        }
    }
}

impl<T> private::Sealed for Complex<T> where T: private::Sealed {}

/// A nested complex component composes the fused multiply-add from its own
/// `scalar_fmadd`, as 0.12.1 did; only real components take the single-rounding
/// fused kernel.
impl<T> private::ComplexComponent for Complex<T>
where
    T: NumericElement + core::ops::Neg<Output = T>,
{
    #[inline]
    fn component_fmadd<const SUBTRACT: bool>(
        [first, second]: [Self; 2],
        [first_factor, second_factor]: [Self; 2],
        addend: Self,
    ) -> Self {
        let second = if SUBTRACT { -second } else { second };
        second.scalar_fmadd(second_factor, first.scalar_fmadd(first_factor, addend))
    }
}
