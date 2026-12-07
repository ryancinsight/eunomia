//! `NumericElement` impls for primitive floats and signed/unsigned integers.

use crate::traits::{private, NumericElement, RealElement};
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

#[inline(always)]
fn nested_component_fmadd<T: RealElement>(
    first: T,
    first_factor: T,
    second: T,
    second_factor: T,
    addend: T,
) -> T {
    second.scalar_fmadd(second_factor, first.scalar_fmadd(first_factor, addend))
}

#[inline(always)]
fn two_sum<T: RealElement>(left: T, right: T) -> (T, T) {
    let sum = left + right;
    let right_virtual = sum - left;
    let error = (left - (sum - right_virtual)) + (right - right_virtual);
    (sum, error)
}

#[inline(always)]
fn compensated_finite_component_fmadd<T: RealElement>(
    first: T,
    first_factor: T,
    second: T,
    second_factor: T,
    addend: T,
) -> Option<T> {
    let first_product = first * first_factor;
    let second_product = second * second_factor;
    if !first_product.is_finite() || !second_product.is_finite() {
        return None;
    }

    let first_error = first.scalar_fmadd(
        first_factor,
        <T as NumericElement>::ZERO.wrapping_sub(first_product),
    );
    let second_error = second.scalar_fmadd(
        second_factor,
        <T as NumericElement>::ZERO.wrapping_sub(second_product),
    );
    let (product_sum, product_sum_error) = two_sum(first_product, second_product);
    if !product_sum.is_finite() {
        return None;
    }
    let (sum, addend_error) = two_sum(product_sum, addend);
    if !sum.is_finite() {
        return None;
    }

    let correction = product_sum_error + addend_error + first_error + second_error;
    if correction.is_finite() {
        Some(sum.scalar_fmadd(<T as NumericElement>::ONE, correction))
    } else {
        None
    }
}

#[inline(always)]
fn scaled_finite_component_fmadd<T: RealElement>(
    first: T,
    first_factor: T,
    second: T,
    second_factor: T,
    addend: T,
) -> T {
    let first_scale = first.abs().max_scalar(second.abs());
    let second_scale = first_factor.abs().max_scalar(second_factor.abs());
    if first_scale == <T as NumericElement>::ZERO || second_scale == <T as NumericElement>::ZERO {
        return addend;
    }

    let normalized = compensated_finite_component_fmadd(
        first / first_scale,
        first_factor / second_scale,
        second / first_scale,
        second_factor / second_scale,
        <T as NumericElement>::ZERO,
    );
    let Some(normalized) = normalized else {
        return nested_component_fmadd(first, first_factor, second, second_factor, addend);
    };
    let (small_scale, large_scale) = if first_scale < second_scale {
        (first_scale, second_scale)
    } else {
        (second_scale, first_scale)
    };
    normalized
        .scalar_fmadd(small_scale, <T as NumericElement>::ZERO)
        .scalar_fmadd(large_scale, addend)
}

#[inline(always)]
fn float_component_fmadd<T: RealElement>(
    first: T,
    first_factor: T,
    second: T,
    second_factor: T,
    addend: T,
) -> T {
    let nested = nested_component_fmadd(first, first_factor, second, second_factor, addend);
    if !first.is_finite()
        || !first_factor.is_finite()
        || !second.is_finite()
        || !second_factor.is_finite()
        || !addend.is_finite()
    {
        return nested;
    }

    let exact_zero_products = (first == <T as NumericElement>::ZERO
        || first_factor == <T as NumericElement>::ZERO)
        && (second == <T as NumericElement>::ZERO || second_factor == <T as NumericElement>::ZERO)
        && addend == <T as NumericElement>::ZERO;
    if exact_zero_products {
        return nested;
    }

    if let Some(compensated) =
        compensated_finite_component_fmadd(first, first_factor, second, second_factor, addend)
    {
        if compensated.is_finite() {
            return compensated;
        }
    }
    scaled_finite_component_fmadd(first, first_factor, second, second_factor, addend)
}

/// `Complex<T>` is a [`NumericElement`] for a real component `T` that has a
/// negation; a complex component is rejected because it has no order for
/// `min_scalar`, `max_scalar` and `sqrt` to use.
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
/// A complex component does not satisfy the bound:
///
/// ```compile_fail,E0277
/// use eunomia::{Complex, NumericElement};
///
/// fn element<T: NumericElement>() {}
///
/// element::<Complex<Complex<f64>>>();
/// ```
impl<T> NumericElement for Complex<T>
where
    T: RealElement + core::ops::Neg<Output = T>,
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
    const SIGN_MASK: Self = Self::new(
        <T as NumericElement>::SIGN_MASK,
        <T as NumericElement>::ZERO,
    );
    const MIN_VALUE: Self = Self::new(
        <T as NumericElement>::MIN_VALUE,
        <T as NumericElement>::MIN_VALUE,
    );
    const MAX_VALUE: Self = Self::new(
        <T as NumericElement>::MAX_VALUE,
        <T as NumericElement>::MAX_VALUE,
    );

    #[inline(always)]
    fn abs(self) -> Self {
        Self::new(
            (self.re * self.re + self.im * self.im).sqrt(),
            <T as NumericElement>::ZERO,
        )
    }

    #[inline(always)]
    fn scalar_fmadd(self, b: Self, c: Self) -> Self {
        let negative_imaginary = <T as NumericElement>::ZERO.wrapping_sub(self.im);
        if <T as NumericElement>::NAN.is_nan() {
            Self::new(
                float_component_fmadd(self.re, b.re, negative_imaginary, b.im, c.re),
                float_component_fmadd(self.re, b.im, self.im, b.re, c.im),
            )
        } else {
            Self::new(
                nested_component_fmadd(self.re, b.re, negative_imaginary, b.im, c.re),
                nested_component_fmadd(self.re, b.im, self.im, b.re, c.im),
            )
        }
    }

    #[inline(always)]
    fn sqrt(self) -> Self {
        let mag = (self.re * self.re + self.im * self.im).sqrt();
        let half =
            <T as NumericElement>::ONE / (<T as NumericElement>::ONE + <T as NumericElement>::ONE);
        let u = ((mag + self.re) * half).sqrt();
        let mut v = ((mag - self.re) * half).sqrt();
        if self.im < <T as NumericElement>::ZERO {
            v = -v;
        }
        Self::new(u, v)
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
        if self.re < other.re || (self.re == other.re && self.im <= other.im) {
            self
        } else {
            other
        }
    }

    /// Selects by the real component, then by the imaginary component.
    /// Equal pairs retain the left operand's component encodings, including
    /// any differences in zero signs.
    #[inline(always)]
    fn max_scalar(self, other: Self) -> Self {
        if self.re > other.re || (self.re == other.re && self.im >= other.im) {
            self
        } else {
            other
        }
    }
}

impl<T> private::Sealed for Complex<T> where T: private::Sealed {}
