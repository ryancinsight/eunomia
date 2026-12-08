# Changelog

All notable changes to Eunomia are documented here.

## [0.13.0]

### Added

- `RealElement`, a sealed marker for every element type that is not `Complex`:
  the primitive floats and integers, `F16`, `Bf16`, `F32`, `F64`, `Bf8`, `Bf4`,
  `F8`, `F4`, `I8`, `I16` and `I32`. `FloatElement` has it as a supertrait.

- `AbsoluteTolerance` lets custom epsilon types supply the typed zero used by
  the absolute-difference macros.

### Breaking

- [major] `Complex<T>` is a `NumericElement` only for
  `T: RealElement + Neg<Output = T>`. `Complex<Complex<T>>` is no longer a
  `NumericElement`: its `min_scalar` and `max_scalar` returned the second
  argument for every pair, so a fold seeded from `MIN_VALUE` or `MAX_VALUE`
  dropped the element, and its `sqrt` was wrong. Every admitted component is
  unchanged. See [ADR 0013](docs/adr/0013-real-complex-components.md).
- [major] The `Pod` and `Zeroable` derive macros are exported only with the
  `derive` feature. The macro crate is an optional dependency, so a build
  without that feature does not compile the procedural macros. The default
  configuration keeps both macros, and the native marker traits are unchanged.
- [major] Eunomia no longer enables bytemuck’s `derive` feature. Eunomia’s own
  bytemuck interoperability is unaffected for a consumer that keeps the
  default features.

- [major] Complex-by-complex multiplication and division, including assignment
  and reference forms, now require `T: 'static` for `Complex<T>`.

### Migration

- Use a real component, such as `Complex<f64>`, where `Complex<Complex<f64>>`
  was spelled; a pair of complex values is a `[Complex<f64>; 2]` or a domain
  type.
- Generic code that relies on `Complex<T>: NumericElement` under
  `T: NumericElement + Neg<Output = T>` adds `T: RealElement`. Code bounded by
  `FloatElement` needs no change.
- A consumer that disables the default features and derives `Pod` or
  `Zeroable` enables the `derive` feature on its Eunomia dependency:
  `eunomia = { version = "0.13.0", default-features = false, features = ["derive"] }`.
  A consumer that keeps the default features needs no change.
- A consumer that derives `bytemuck::Pod` or `bytemuck::Zeroable` while
  depending on Eunomia with its default features no longer receives bytemuck’s
  `derive` feature through Eunomia. Enable `features = ["derive"]` on the
  consumer’s own `bytemuck` dependency.

- For complex multiplication or division with a custom component that carries
  a nonstatic borrow, use an owned component or use its scalar operators
  directly. All shipped component types satisfy the new bound.

### Fixed

- Append packed four-bit values at the logical end when a copied view has
  extra backing bytes. Preserve bytes beyond the region being appended.
- `Zeroable` can be derived for a padded `#[repr(C)]` struct: the marker needs
  only a valid all-zero representation. `Pod` still rejects padding, because
  the padding bytes of a padded struct belong to no field.
- `min_scalar` and `max_scalar` on the eight float wrappers select the signed
  zero from the sign bit when the two arguments are zeros of opposite sign:
  `F32(0.0).min_scalar(F32(-0.0))` is `-0.0` and `F32(0.0).max_scalar(F32(-0.0))`
  is `+0.0`, in either operand order. The primitive `f32` and `f64` keep their
  documented tie behavior, which admits either sign.

### Performance

- Compute the reciprocal of a count with native division when the count is at
  most 2^24 in `f32` or 2^52 in `f64`, so one division rounding replaces the
  integer round-to-odd construction; larger counts keep the round-to-odd path.
  Use 64-bit integer division where the intermediate fits. Keep the
  single-rounding fallback and specialize nearest and round-to-odd paths at
  compile time.
- Compare the reduced float formats by their encodings, reusing the conversion
  format policies for NaN classification and ordering, and share the
  monomorphized scalar extrema.
- Copy packed backing bytes once for clone-on-write and archived containers.
  Extending an odd-length packed vector reserves the backing bytes and then
  fills the spare nibble of the last byte before appending the remaining
  elements.

## [0.12.1]

### Fixed

- `Complex<T>::MIN_VALUE` and `MAX_VALUE` are now `(T::MIN_VALUE, T::MIN_VALUE)`
  and `(T::MAX_VALUE, T::MAX_VALUE)`, the least and greatest pairs under the
  `re`-then-`im` order of `max_scalar`/`min_scalar`. The previous
  `(T::MIN_VALUE, 0)` and `(T::MAX_VALUE, 0)` were not fold identities: a Max
  fold dropped an element with `re = MIN_VALUE` and `im < 0`, and a Min fold one
  with `re = MAX_VALUE` and `im > 0`. A fold through `max_scalar`/`min_scalar`
  seeded from the constants now returns the element.
- `FloatElement::powi` with a negative exponent inverted the clamped upward
  power on `Bf4`, `F8` and `F4`: `F8` `powi(2, -9)` returned `2^-8` for the
  correct `2^-9`, and `Bf4` `powi(2, -2)` returned `0.5` for `0`. A saturated
  power now rounds the exact power once into the format; other formats are
  unchanged. The `powi` docs now state the error bound.
- `FloatElement::powi` with a negative exponent now stays within a stated
  bound where the upward power is subnormal, whose rounding the reciprocal
  carried into the result: `Bf8` `powi(7 * 2^-8, -3)` and an `f32` row
  returned `+inf` for finite results near `49152` and `f32::MAX`, and `F16`
  `powi(1031 * 2^-18, -2)` returned 64512 for 64640. A subnormal result adds
  half the least positive value to the bound.
- `RealField::max_value()` and `min_value()` returned `+inf`/`-inf` for
  `f32`, `f64`, `F32` and `F64` although the contract is the largest and
  smallest *finite* value. They now return `MAX` and `MIN` of the format
  (exact value tests in `tests/float_special/finite_extremes.rs`). The
  `NumericElement::{MIN_VALUE, MAX_VALUE}` constants are unchanged: for the
  float formats and integers they are the Min/Max reduction identities
  (`-inf`/`+inf` where the float format has an infinity, the saturated
  extreme finite value for `Bf4`, `F8` and `F4`) that SIMD and tensor
  reductions seed their folds with, and their documentation now says so
  instead of calling them finite.
- Bounded `benches/conversions.rs` to the stack's flat wall-clock budget
  (10 samples, 100 ms warm-up, 500 ms measurement per benchmark, both
  workload sizes kept): the five conversion groups previously ran unbounded
  Criterion defaults (100 samples) and the reduced-arithmetic block ran
  1 s / 3 s at 10 samples. Regimes and workloads are unchanged; the five
  conversion groups drop from 100 samples to 10, the reduced-arithmetic
  block keeps 10; `cargo bench --test` smoke passes.

## [0.12.0] - 2026-10-29

### Added

- [minor] `F32::from_float(f64)` provides const-capable native binary64-to-binary32
  construction over the full input domain. Preserve nearest-even rounding,
  signed zero, overflow/underflow and Rust's NaN conversion semantics.

### Changed

- Primitive and wrapper `FloatElement::from_f64` delegate to the same canonical
  native factory.
- Git and registry consumers requiring 0.10 or 0.11 cannot resolve this
  version; advance the requirement to 0.12 together with the public-provider
  update. See ADR 0010.

### Breaking

- [major] The optional `numpy` feature now implements the NumPy 0.30 element
  contract and depends on PyO3 0.30. These are distinct Rust dependency/trait
  identities from the 0.29 line; old NumPy/PyO3 Rust consumers must migrate
  together. The Python minimum for this optional boundary rises from 3.8 to
  3.9. The core datatype contract and Rust MSRV 1.95 remain unchanged.

### Migration

- Use Eunomia `0.12` with NumPy `0.30` and PyO3 `0.30` throughout a Python
  extension's dependency graph. Rebuild the extension; the old and new PyO3
  native-link families cannot coexist in one Cargo graph. Consumers without
  the `numpy` feature do not acquire a Python dependency.
- Eunomia 0.11.0 predates this boundary and keeps NumPy `0.29` and PyO3
  `0.29`; the const factory and the NumPy 0.30 boundary first ship together in
  0.12.0. See ADR 0011 for the integration decision.

## [0.11.0] - 2026-10-26

### Added

- Real `FloatElement::digamma` with native `f32`/`f64`/`F64` evaluation,
  documented reduced-storage software boundaries, signed pole behavior and
  analytic, identity, high-precision and encoding-boundary tests.
  CPU provider slice for differentiable gamma-log; no device claim.
- Pre-merge release-cohort packaging verification through the existing Atlas
  planner, covering unpublished workspace dependencies without publishing.

### Fixed

- `FloatElement::nth_root`'s `f32`-routed default now forms its exponent as
  the correctly rounded `1/n` (`FloatElement::from_count_reciprocal`) instead
  of `1.0 / n as f32`, which rounded the degree itself for `n > 2^24`. The
  native-`f64` override spells the same value via the exact `f64::from(n)`.
  Results are unchanged within `f32` resolution; the casts are gone.

## [0.10.0] - 2026-10-15

### Breaking

- The merged CastFrom/CastTo retirement now has its required pre-1.0 minor
  version boundary. `eunomia::{CastFrom, CastTo}` and the
  `NumericElement: CastFrom<i32>` supertrait are removed. The published 0.9.2
  maintenance release retains that surface; current default source does not.

### Migration

- Advance Git and registry requirements to `0.10`. Replace former pair-generic
  casts with standard `From`/`TryFrom` or the contract-named conversion APIs:
  `TryFromCount::try_from_count`, `FloatElement::{from_count, from_integer,
  from_f64}`, `NumericElement::to_f64`, and `convert::IntegerTarget`.
  [ADR 0007](docs/adr/0007-retire-castfrom.md) records the complete pair table;
  [ADR 0009](docs/adr/0009-default-release-version.md) records this release
  reconciliation. No compatibility aliases are introduced.

### Changed

- Align both workspace package versions and the internal derive requirement
  at 0.10.0. Preserve the merged native reduced-precision arithmetic and bulk
  conversion implementations and every existing regression test unchanged. Remove six
  redundant terminal ARM dispatch returns required by strict Clippy.

## Earlier changes carried by the default branch

### Added

- `layout::try_cast_vec` — reinterprets an owned `Vec<A: Pod>` as a
  `Vec<B: Pod>` by adopting its allocation, with no copy. It requires equal
  alignments and a byte length and capacity that are whole numbers of `B`s, and
  returns the source vector with the error otherwise so the caller can convert
  by copying. Added because Metis decodes PNG samples into one pixel buffer and
  takes ownership of RGBA byte buffers as pixel storage; the owned-buffer cast
  was the one `bytemuck` entry point this surface lacked.

- `FloatElement::Accumulator` — the associated type naming the format a
  reduction over `T` accumulates in, plus `to_accumulator`/`from_accumulator`
  to move values through it. Identity for `f32`/`f64`/`F32`/`F64`; `f32` for
  `F16`/`Bf16`/`Bf8`/`Bf4`/`F8`/`F4`, for which widening is exact (≤11-bit
  significand into 24) and necessary: the binding limit on a reduced-precision
  reduction is stagnation at `n ≈ 1/ε` (256 elements for `bf16`), not gradual
  accuracy loss. This is the crate's only sanctioned widening route — without
  it every downstream reduced-precision reduction must either lose precision or
  hand-roll a cast-compute-cast body, which is the fake-generic pattern the
  datatype law exists to forbid. Additive and non-breaking: `FloatElement` is
  sealed, so no out-of-crate implementor can exist to be broken.

- `FloatElement::cbrt` — the sign-preserving cube root, defined for all reals
  (`cbrt(-8) == -2`), unlike `powf(x, 1/3)` which is NaN for negative
  operands. The default routes through `libm::cbrtf` (the correct
  reduced-precision path for `F16`/`Bf16`); primitive `f64` and the `F64`
  wrapper override with native `libm::cbrt`. Added because Aequitas'
  `Quantity::cbrt` was rooting through `powf(1/3)` — this is the scalar-math
  SSOT home for the operation.

- `FloatElement::rsqrt` — the reciprocal square root `1 / √x`, computed as
  `sqrt(self).recip()` at native precision (no f32 widen-narrow). `NaN` for
  negative inputs. Consumers previously emulated it as `powf(x, -0.5)`.

- `FloatElement::nth_root(n)` — the real `n`th root, sign-preserving for odd
  `n` (`nth_root(-8, 3) == -2`), `NaN` for negative operands with even `n`.
  libm has no general-root primitive, so the default composes
  `powf(|x|, 1/n)` with `copysign` for the odd case; primitive `f64` and the
  `F64` wrapper override with native double-precision. Consumers previously
  emulated roots as `powf(x, 1/n)` / `powf(x, 0.25)` / `powf(x, 0.2)`.

- `FloatElement::binary_exponent` returns the floor binary exponent of a
  finite nonzero value; `scale_binary` scales by an integer power of two.
  Primitive `f64` and `F64` use native double-precision libm operations, while
  `f32` and reduced-format implementations retain their existing f32 route.
  The exponent contract normalizes to `[1, 2)`, which all shipped formats can
  represent exactly.

- `#[derive(Pod)]` and `#[derive(Zeroable)]` from the new `eunomia-derive`
  crate, re-exported at the crate root, so a C or transparent representation
  can prove the byte-layout marker traits without an `unsafe impl`. The
  derives enforce the same contracts the manual impls do: `Pod` requires
  `Zeroable` plus a padding-free layout, generic C representations are
  rejected (stable Rust cannot prove that arbitrary generic field
  combinations contain no padding), and default and packed representations
  are refused because their layout is not a stable byte contract for GPU or
  FFI transport. This is the crate's first published dependency, which is why
  the manifest version moves to 0.9.0 (a new dependency is a minor change)
  rather than 0.8.1.

### Fixed

- `NumericElement::min_scalar` and `max_scalar` now apply one shared
  real-scalar special-value contract: one NaN is ignored, two NaNs produce
  NaN, `min(-0, +0)` is `-0`, and `max(-0, +0)` is `+0` regardless of operand
  order. The contract is covered across every shipped real scalar and
  inherited by `FieldElement::clamp`; complex ordering remains explicit.

- The `F64` wrapper evaluated `log10`, `log2`, `erf`, `erfc`, and `lgamma` in
  single precision. Its `FloatElement` impl overrode 19 of the trait's 24
  `f32`-routed defaults but not these five, so each ran
  `from_f32(libm::<op>f(self.to_f32()))` — an `f64 → f32 → f64` round trip that
  discarded roughly nine decimal digits on the one type whose entire contract
  is `f64` precision. Measured before the fix: `log10(2.0)` returned
  `0.3010300099849701` against the true `0.3010299956639812` (error `1.4e-8`),
  and `lgamma(5.0)` returned `3.178053855895996` against `3.1780538303479458`
  (error `2.6e-8`). All five now dispatch the native `libm` `f64` entry points,
  matching the primitive `f64` impl, and `tests/float_special.rs` pins them
  against both that impl and closed-form references to `1e-15`.

- `Bf8`, `Bf4`, `F8`, and `F4` compared and ordered by raw bit pattern. They
  carried `#[derive(PartialEq, PartialOrd)]` over their `u8` code while the
  sign bit is that code's most significant bit, so every negative value sorted
  **above** every positive one, `-0` compared unequal to `+0`, and NaN compared
  ordered and reflexive. Because `NumericElement::min_scalar`/`max_scalar` are
  defaults over exactly that `PartialOrd` and are not overridden for these
  types, every Min/Max reduction, `clamp`, and sort over a sub-byte float was
  silently sign-inverted — and a Max reduction seeded with `MIN_VALUE` returned
  its own identity element for all input, since the seed's sign bit dominated
  every finite operand. All six bit-pattern float wrappers now share one
  float-semantic comparison (widening to `f32`, which is exact for each), and
  `tests/float_order.rs` verifies it exhaustively over every encoding against
  an independent sign-magnitude oracle. No `Eq`/`Ord`/`Hash` is added: these
  are floats. Bit-exactness contracts (encoding round trips, rkyv archive
  identity) now assert on the raw code rather than through `PartialEq`.

- ATLAS-EUNOMIA-044: Unsigned primitive `u8`/`u16`/`u32`/`u64`/`usize` and
  the wrapper integer types `I8`/`I16`/`I32` now correctly implement
  `checked_add`/`checked_mul` (returning `None` on overflow) and
  `saturating_add`/`saturating_mul` (capping at `MIN_VALUE`/`MAX_VALUE`) on
  `NumericElement`, matching their primitive `i8`/`i16`/`i32` siblings.
  Before this patch, all of these types inherited the trait's float default
  `Some(self OP self)`, which silently wrapped in release / panicked in debug
  on integer overflow. Wrapper `I32` sqrt (and the corresponding `I8`/`I16`
  wrappers for parity) now route through the exact `i32::isqrt` /
  `i8::isqrt` / `i16::isqrt` primitives instead of the previous
  `(self as f64/f32).sqrt() as Self` path, eliminating precision loss for
  operands near `MAX_VALUE`. New regression tests cover overflow and signed
  underflow; all 76+ existing focused Nextest cases, doctests, and
  `cargo clippy -D warnings` continue to pass.

### Changed

- Added a GitHub Release workflow that validates crate identity and package
  contents before publishing through crates.io Trusted Publishing.

- E-035 adds provider-owned `UnitScalar` conversion and scaling for all
  shipped real storage types plus `Complex32`/`Complex64`, allowing Aequitas to
  convert real quantities and complex phasors through one native seam.

- E-030 vectorizes `neon::unpack_f8_to_f32` as a branchless 16-element
  arithmetic decode, deleting the 1,024-byte scalar gather table. The NEON
  path is bit-exact against the scalar conversion kernel for every byte
  value, verified by an exhaustive phase-and-length differential test on
  aarch64. The `unsafe_intrinsics` re-export now includes aarch64, matching
  the inner module gate.

### Breaking

- `UnitScalar::scale_by_f64` and `divide_by_f64` are renamed
  `scale_by_factor` and `divide_by_factor`. The coefficient's concrete `f64`
  precision is a real ADR-0004 contract, so it stays in the signature
  (`factor: f64`); only the redundant type token in the identifier is
  removed. The old names raised the stack's `type_suffixed_fns` count from
  39 to 43 and blocked its pin sweep.

### Migration

- Call sites and `UnitScalar` impls rename `scale_by_f64` to `scale_by_factor`
  and `divide_by_f64` to `divide_by_factor`. The semantics are unchanged; the
  failure mode is a compile error naming the missing method.

## [0.7.0] - 2026-07-21

### Added

- E-034 adds provider-owned absolute and relative equality assertions for
  primitive, complex, reference, slice, and array values. Combined tolerances
  retain absolute-or-relative semantics, including negative-value scaling.

## [0.6.0] - 2026-07-19

### Breaking

- E-025c removes Eunomia's `NumericElement`, `FloatElement`, sealing, and
  `CastFrom` implementations for `half::f16`/`half::bf16`. Use Eunomia's native
  `F16`/`Bf16` provider types instead. The `half` crate is now a dev-only
  differential oracle and is absent from Eunomia's production dependency graph.

### Migration

- Replace `half::f16`/`half::bf16` trait-bound usage with `F16`/`Bf16`.
  Representation-preserving boundaries use `from_bits`/`to_bits`; numeric
  boundaries use `from_f32`/`to_f32`.

### Added

- Value-semantic `NumericElement`/`FloatElement` contract tests for the native
  float wrappers (`F16`, `Bf16`, `F32`, `F64`) in `tests/float_element.rs` — the
  float analogue of `integer_element.rs`. Pins, across all four types, that the
  reduced-precision wrappers are first-class scalars and not mere storage:
  constants, exact arithmetic, `abs`/`sqrt`/`signum`/`scalar_fmadd`, ordering
  reductions, `powi`, the transcendental defaults at exact points, `CastFrom<i32>`,
  and native-grid rounding (`F16`'s 10-bit grid strictly finer than `Bf16`'s
  7-bit at `0.1`). This is the contract the hermes SIMD kernels bind as
  `SimdKernel<F16>`/`<Bf16>`; every assertion is analytic, no tolerances.

## [0.5.0] - 2026-07-18

### Breaking

- E-025: `F16` and `Bf16` are now native `u16`-backed (`pub struct F16(pub u16)`)
  instead of wrapping `half::f16`/`half::bf16`. Conversions route through the
  native `convert` kernel (bit-exact vs `half`); `PartialEq`/`PartialOrd` are
  float-semantic (±0 equal, NaN unordered), not the `u16` bitwise derive. The
  wrapper and packed-unpack paths no longer use `half` — it remains only for the
  raw `half::f16`/`bf16` trait impls (consumers still on raw half) and the
  differential-oracle tests. Consumers constructing/reading `F16(_).0` as a
  `half::f16` must migrate to the native surface (`F16::from_f32`, `F16(bits)`).

### Added

- E-025b: const, representation-preserving `F16::from_bits`/`to_bits` and
  `Bf16::from_bits`/`to_bits` APIs for SIMD and device kernels. Exhaustive tests
  preserve every `u16` encoding, including signed zero and NaN payloads.
- E-033: bulk `bfloat16`↔`f32` conversion (`Bf16::widen_slice` /
  `Bf16::narrow_slice`) — ~16× (widen) / ~3.5× (narrow) faster than the scalar
  kernel via autovectorized shift/round-and-truncate (no intrinsics), bit-exact
  vs `half` and the kernel. Completes the bulk conversion surface.
- E-031: F16C-accelerated bulk `f16`↔`f32` conversion (`F16::widen_slice` /
  `F16::narrow_slice`) — ~38–49× faster than the scalar kernel on x86-64 with
  F16C (bit-exact vs `half`), scalar fallback elsewhere. Adds eunomia's first
  criterion benchmark suite (`benches/conversions.rs`) with committed baselines.
- E-026: native `layout` byte-layout vocabulary — `Pod`/`Zeroable` unsafe marker
  traits and the safe reinterpretation surface (`bytes_of`, `cast_slice`,
  `from_bytes`, `pod_read_unaligned`, fallible `try_*` variants, `PodCastError`),
  owned natively rather than borrowed from `bytemuck`. Impl'd for the primitives,
  scalar wrappers, and `Complex<T>`; `core`-only. The existing `bytemuck::Pod`
  impls are retained, so eunomia types satisfy both vocabularies.

### Fixed

- E-028: restore the `avx512vl` guard in `packed/unpack/arch.rs`'s no_std
  AVX-512 feature detection, matching the `std` check and the intrinsics'
  `#[target_feature]` requirement.

### Changed

- E-029: remove the blanket `#![allow(clippy::missing_safety_doc)]` and document
  every unsafe site in the packed/unpack SIMD path (`# Safety` docs on the 18
  intrinsic functions, `// SAFETY:` on the 18 dispatch blocks and the `avx512`
  table `transmute`) and the scalar `bytemuck` marker impls.

## [0.4.0] - 2026-07-18

### Changed

- E-023 routes E5M2, E2M1, E4M3, and E3M0 through the native conversion kernel.
  Narrowing now rounds to nearest with ties to even; finite-only formats
  saturate infinity and overflow at their signed maximum finite value.

### Fixed

- Correct E5M2 and E2M1 subnormal scales, E2M1 finite limits, and the sign bits
  of the four-bit minimum-value constants.
- Remove the duplicate scalar and packed-table conversion implementations.

## [0.3.0] - 2026-07-18

### Added

- E-022: `convert` module — `convert::{narrow, widen}`, a generic
  const-parameterized (`<const E, const M>`) IEEE-754 narrowing/widening kernel
  (round-to-nearest-ties-to-even, subnormals, infinity/NaN, `f32`-subnormal
  handling). The native conversion SSOT replacing `half`'s `f16`/`bf16`
  conversions; verified bit-exact against `half`. See ADR 0003.

## [0.2.0] - 2026-07-18

### Breaking

- E-021 removes the foreign `num_traits::Zero` and `num_traits::One`
  implementations from `Complex<T>`.

### Migration

- Use `Complex::ZERO` and `Complex::ONE`, or the generic
  `ComplexField::zero()` and `ComplexField::one()` identities.

### Changed

- Pin `Complex32` and `Complex64` size, alignment, and field offsets at compile
  time for GPU and FFI consumers.
- Align the optional NumPy/PyO3 element boundary with version 0.29.
