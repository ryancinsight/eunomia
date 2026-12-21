//! The [`RealElement`] marker — the element types that are not complex.

use super::{private, NumericElement};

/// A [`NumericElement`] whose values are real numbers, never pairs of them.
///
/// [`Complex<T>`](crate::Complex) is a `NumericElement` only when `T:
/// RealElement`. Its `min_scalar`, `max_scalar` and `sqrt` order and
/// sign-test the components. Distinct complex values are unordered, so a nested complex would
/// return the second argument from every fold and a wrong square root.
///
/// Every shipped element type except `Complex` carries the marker: the
/// primitive floats and integers, `F16`, `Bf16`, `F32`, `F64`, `Bf8`, `Bf4`,
/// `F8`, `F4`, `I8`, `I16` and `I32`. The unsigned primitives carry it
/// because they are real, although `Complex<u8>` and its siblings are still
/// excluded by the `Neg` bound of the `Complex` impl, so the marker does not
/// change which component types are admitted.
///
/// The trait is sealed through the `private::Sealed` supertrait of
/// [`NumericElement`]; downstream crates cannot implement it.
///
/// # Examples
///
/// ```
/// use eunomia::{Complex, NumericElement, RealElement};
///
/// fn real_part_identity<T: RealElement>() -> T {
///     T::MIN_VALUE
/// }
///
/// fn complex_identity<T: RealElement + core::ops::Neg<Output = T>>() -> Complex<T> {
///     <Complex<T> as NumericElement>::MIN_VALUE
/// }
///
/// assert_eq!(real_part_identity::<f32>(), f32::NEG_INFINITY);
/// assert_eq!(complex_identity::<i8>(), Complex::new(i8::MIN, i8::MIN));
/// ```
pub trait RealElement: NumericElement + private::ComplexComponent {
    /// `left[0]·right[0] + left[1]·right[1] + addend`, rounded once.
    ///
    /// The two products and the addend are summed as if exactly and the sum is
    /// rounded once to `Self`, so a cancellation between the products keeps its
    /// residual and its sign, and a product that would overflow or underflow on
    /// its own does not if the sum is representable. Floating formats return the
    /// correctly rounded result (round to nearest, ties to even), with the
    /// IEEE 754 signed-zero rule for an exact zero sum. Formats without an
    /// infinity (`F8`, `F4`, `Bf4`) saturate an overflowing sum to the largest
    /// finite magnitude, their nearest value. The native formats try a
    /// certified error-free path first and fall back to the exact accumulator
    /// only when the certificate cannot place the rounding; `F32` and `F64`
    /// share their native format's result bit for bit. Integer formats use their
    /// wrapping multiply-add.
    ///
    /// This is the kernel behind the correctly rounded complex product. It is
    /// the provider-owned route for two-term weighted sums such as a type-7
    /// quantile interpolation `l·c + u·r`, where rounding either product or
    /// their sum first can erase a result near zero.
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::RealElement;
    ///
    /// // (1 + 2⁻⁵²)(1 - 2⁻⁵²) - 1 = -2⁻¹⁰⁴ exactly; the rounded product loses it.
    /// let a = 1.0 + f64::EPSILON;
    /// let b = 1.0 - f64::EPSILON;
    /// assert_eq!(a * b - 1.0, 0.0);
    /// assert_eq!(f64::fused_product_sum([a, -1.0], [b, 1.0], 0.0), -(2.0_f64).powi(-104));
    /// ```
    #[inline]
    #[must_use]
    fn fused_product_sum(left: [Self; 2], right: [Self; 2], addend: Self) -> Self {
        Self::component_fmadd::<false>(left, right, addend)
    }

    /// `left[0]·right[0] - left[1]·right[1] + addend`, rounded once.
    ///
    /// The same contract as [`fused_product_sum`](Self::fused_product_sum)
    /// with the second product subtracted inside the single rounding; integer
    /// formats wrap.
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::RealElement;
    ///
    /// let a = 1.0 + f64::EPSILON;
    /// let b = 1.0 - f64::EPSILON;
    /// assert_eq!(f64::fused_product_difference([a, 1.0], [b, 1.0], 0.0), -(2.0_f64).powi(-104));
    /// ```
    #[inline]
    #[must_use]
    fn fused_product_difference(left: [Self; 2], right: [Self; 2], addend: Self) -> Self {
        Self::component_fmadd::<true>(left, right, addend)
    }
}
