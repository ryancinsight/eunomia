//! Scalar conversion required by multiplicative physical units.

/// A provider scalar that can be scaled by an SI-unit coefficient.
///
/// The conversion is intentionally owned by Eunomia so downstream physical
/// quantity crates use one provider-defined path for real storage types and
/// complex phasors. A complex value is scaled componentwise; its imaginary
/// component is quadrature, not a second physical unit.
///
/// # Rounding
///
/// The result is the stored value times (or divided by) the exact `f64`
/// coefficient, rounded once into the storage format with round-to-nearest,
/// ties to even. The coefficient is never converted into the storage format
/// first, so an SI prefix outside the format's range (`1e5` in
/// [`F16`](crate::F16), `1e3` in [`F8`](crate::F8)) is still applied exactly,
/// and overflow, saturation or underflow occurs only when the exact result is
/// out of range. Formats no wider than `f32` widen the stored value to `f64`
/// (exact), round the exact product or quotient to odd at 53 bits, and narrow
/// once; `f64` storage rounds the native operation once.
///
/// Special values follow the storage format's own operators: a zero
/// coefficient divides as `x / 0` does, `0 * inf` and NaN give NaN, and a
/// finite-only format saturates where an IEEE format reaches infinity.
///
/// # Migration
///
/// `divide_by_factor` is a required method, so external `UnitScalar`
/// implementations must add direct division by the coefficient, rounded once.
/// Implementing it as reciprocal scaling is not equivalent for coefficients
/// whose reciprocal overflows.
pub trait UnitScalar: Copy {
    /// Scale this value by a real coefficient, rounding the exact product once
    /// into the storage format.
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::{FloatElement, UnitScalar, F8};
    ///
    /// // 1000 saturates E4M3 (maximum 240), but the product 0.125 * 1000 = 125
    /// // does not: it rounds once to 128.
    /// assert_eq!(F8::from_f32(0.125).scale_by_factor(1.0e3).to_f32(), 128.0);
    /// ```
    fn scale_by_factor(self, factor: f64) -> Self;

    /// Divide this value by a real coefficient, rounding the exact quotient
    /// once into the storage format.
    ///
    /// The division is evaluated directly rather than by multiplying by the
    /// coefficient's reciprocal, which can overflow before it is applied to a
    /// small value.
    ///
    /// # Examples
    ///
    /// ```
    /// use eunomia::{FloatElement, UnitScalar, F16};
    ///
    /// // 1e5 overflows binary16, but 1000 / 1e5 = 0.01 is in range.
    /// let quotient = F16::from_f32(1000.0).divide_by_factor(1.0e5);
    /// assert_eq!(quotient, F16::from_f64(0.01));
    /// ```
    fn divide_by_factor(self, factor: f64) -> Self;
}
