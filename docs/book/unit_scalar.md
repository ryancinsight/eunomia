# 7. UnitScalar: The Physical-Unit Seam

<!-- generated-figure-start -->
![Figure 7.1 — UnitScalar: The Physical-Unit Seam](figures/ch07/fig01_7_unitscalar_the_physical_unit_seam.svg)
*Figure 7.1 — UnitScalar: The Physical-Unit Seam*
<!-- generated-figure-end -->

## Governing equations

Physical quantities are real values scaled by an SI-unit coefficient:

$$Q = u \cdot s,$$

where `u` is the unit (metres, seconds, pascals…) and `s` is the scalar in
that unit. When a downstream physical-quantity crate (`aequitas`) types a
quantity, it needs one provider-defined path to scale a scalar by a real
coefficient — for real storage types *and* for complex phasors.

## The crate's abstraction

`UnitScalar` is the seam that makes that path single-source:

```rust,ignore
pub trait UnitScalar: Copy {
    /// Scale this value by a real coefficient, rounding the exact product once
    /// into the storage format.
    fn scale_by_factor(self, factor: f64) -> Self;

    /// Divide this value by a real coefficient, rounding the exact quotient
    /// once into the storage format.
    fn divide_by_factor(self, factor: f64) -> Self;
}
```

- **Owned by eunomia, used by aequitas.** The conversion is intentionally
  owned here so downstream physical-quantity crates use one provider-defined
  path for real storage types and complex phasors.
- **Componentwise complex scaling.** A complex value is scaled
  componentwise; its imaginary component is quadrature, *not* a second
  physical unit — the Eunomia real/complex rule that keeps SI units real.
- **One rounding.** The result is the stored value times (or divided by) the
  exact `f64` coefficient, rounded once into the storage format. The
  coefficient is never converted into the storage format first, so an SI
  prefix outside its range (`1e5` in `F16`, `1e3` in `F8`) is still applied
  exactly, and overflow or saturation occurs only when the exact result is out
  of range. Formats no wider than `f32` widen the stored value to `f64`
  (exact), round the exact product or quotient to odd at 53 bits with an FMA
  residual, and narrow once; `f64` storage rounds the native operation once
  (ADR 0004, revision 2026-12-14).
- **Direct inverse conversion.** `divide_by_factor` divides each real or complex
  component by the coefficient. It does not multiply by a computed
  reciprocal: for example, an `f32` value and coefficient near `1e-40` divide
  to one even though the coefficient's reciprocal overflows to infinity.

## Outline of this chapter

- Quantities as `unit × scalar` and why the conversion belongs in the
  datatype law
- The `scale_by_factor` and `divide_by_factor` contracts and single-rounding
  application
- The quadrature rule: complex imaginary parts are quadrature, never a
  second physical unit
- How `aequitas` consumes the seam (cross-reference to the aequitas book)
