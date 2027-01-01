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
    /// For [`DoubleWord`](crate::DoubleWord) the target is a pair, not a
    /// fixed-width significand. For exact total `s`, the leading word is
    /// `RN64(s)` and the correction is `RN64(s − hi)`, both nearest-even.
    /// A zero correction is +0. A zero or nonfinite head has no correction.
    /// This convention also applies to fused sums, dots and scalar FMAs.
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

    /// `Σ left[i]·right[i]` over any number of terms, rounded once.
    ///
    /// Every product and their sum are evaluated as if exactly and the total
    /// is rounded once to `Self`, to nearest with ties to even. The result is
    /// therefore independent of the order of the terms, cancellation keeps its
    /// residual (`[2⁵³, 1, -2⁵³]·[1, 1, 1]` is `1`, where sequential `f64`
    /// accumulation gives `0`), and a product or partial sum that would
    /// overflow or underflow on its own does not affect a representable
    /// total. This is the arbitrary-length form of
    /// [`fused_product_sum`](Self::fused_product_sum): `fused_dot(&[a, c, e],
    /// &[b, d, 1])` is `fused_product_sum([a, c], [b, d], e)` bit for bit.
    ///
    /// Floating formats follow IEEE 754 for the special cases:
    ///
    /// - a NaN term, a product `0·∞`, or infinite terms of both signs give
    ///   NaN; otherwise an infinite term gives the infinity of its sign;
    /// - a finite total that rounds beyond the largest finite value is the
    ///   infinity of its sign; formats without an infinity (`F8`, `F4`,
    ///   `Bf4`) saturate to the largest finite magnitude, their nearest value;
    /// - a total that is exactly zero is `-0` only when every product is a
    ///   negative zero (as the IEEE sum of signed zeros), and `+0` for every
    ///   other cancellation and for empty slices; a nonzero total that rounds
    ///   to zero keeps its sign; subnormal totals are rounded correctly.
    ///
    /// Integer formats return the sum of the wrapping products with wrapping
    /// addition, the exact value modulo `2^bits`.
    ///
    /// `f64`, `f32`, `F64` and `F32` try a certified error-free kernel first
    /// (Ogita–Rump–Oishi `Dot2` with a rigorous a-posteriori bound for `f64`;
    /// exact products summed in `f64` for `f32`) and fall back to an exact
    /// long accumulator only when the bound cannot place the rounding: heavy
    /// cancellation, a result very near a rounding midpoint, non-finite
    /// inputs, or products and totals outside the kernel's range. Every other
    /// floating format uses the long accumulator. The accumulator is a fixed
    /// array on the stack (two banks of 1080 bytes for full-width `f64`), so nothing allocates, and
    /// the cost is linear in the length.
    ///
    /// # Panics
    ///
    /// If `left` and `right` have different lengths.
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::RealElement;
    ///
    /// let big = 2.0_f64.powi(53);
    /// let jacobian = [big, 1.0, -big];
    /// let column = [1.0, 1.0, 1.0];
    /// let naive: f64 = jacobian.iter().zip(&column).map(|(a, b)| a * b).sum();
    /// assert_eq!(naive, 0.0);
    /// assert_eq!(f64::fused_dot(&jacobian, &column), 1.0);
    ///
    /// // Products that overflow on their own cancel exactly.
    /// let m = f64::MAX;
    /// assert_eq!(f64::fused_dot(&[m, -m, 0.5], &[2.0, 2.0, 3.0]), 1.5);
    /// assert_eq!(f64::fused_dot(&[], &[]).to_bits(), 0.0_f64.to_bits());
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    fn fused_dot(left: &[Self], right: &[Self]) -> Self {
        assert_eq!(
            left.len(),
            right.len(),
            "fused_dot: the slices must have equal lengths"
        );
        Self::component_dot(left, right)
    }

    /// `Σ values[i]` over any number of terms, rounded once.
    ///
    /// The terms are summed as if exactly and the total is rounded once to
    /// `Self`, to nearest with ties to even, with the special-value, overflow,
    /// saturation and signed-zero rules of [`fused_dot`](Self::fused_dot)
    /// (a total of exact zeros is `-0` only when every value is `-0`; an
    /// empty slice is `+0`). `fused_sum(values)` equals
    /// `fused_dot(values, ones)` bit for bit, without the products. Integer
    /// formats return the wrapping sum.
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::RealElement;
    ///
    /// let values = [1.0e308, 1.0, -1.0e308, 2.0f64.powi(-30)];
    /// let naive: f64 = values.iter().sum();
    /// assert_eq!(naive, 2.0f64.powi(-30));
    /// assert_eq!(f64::fused_sum(&values), 1.0 + 2.0f64.powi(-30));
    /// assert_eq!(f32::fused_sum(&[f32::MAX, f32::MAX, -f32::MAX]), f32::MAX);
    /// ```
    #[inline]
    #[must_use]
    fn fused_sum(values: &[Self]) -> Self {
        Self::component_sum(values)
    }
}
