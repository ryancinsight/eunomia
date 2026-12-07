# Eunomia gap audit

## Incremental release baseline

Reviewed live `main` at
[`eb44a5014ad8`](https://github.com/ryancinsight/eunomia/commit/eb44a5014ad84e386ba045b4020bffa0e90d4710)
on 2026-12-02. The manifest remains 0.12.1. The latest tagged and
documented pair is [eunomia 0.12.1](https://docs.rs/crate/eunomia/0.12.1)
and [eunomia-derive 0.12.1](https://docs.rs/crate/eunomia-derive/0.12.1).
Use their shared release commit as the published comparator.

| Area | Evidence at planning time | Remaining release gate |
| --- | --- | --- |
| Core trait/API | [#229](https://github.com/ryancinsight/eunomia/pull/229) merged the `Complex<T>` bound. Leto `main` still has the earlier generic `Scalar` bound. | 0.13.0 candidate/package test with Leto's `RealElement` bound. A 0.12.2 backport starts at the released tag. |
| Integer-power proof | Draft [#237](https://github.com/ryancinsight/eunomia/pull/237) carries the all-format sweep and prior pins. Its local evidence identifies carry-loss sensitivity on eight formats and a distinct surviving branch mutation. | Review and rerun on integrated source. Retain the F4/Bf4 limitations and remaining power evidence in 0.13.1. |
| Checked counts | `convert/integer.rs` derives the range from the integer type's `BITS`. The existing [`usize` test item](backlog.md#EUNOMIA-USIZE-CHECKED-COUNT-ROWS) proposes 64-bit rows. | Record target-width-aware positive and rejection boundaries for supported targets. |
| Macro acceptance | [#241](https://github.com/ryancinsight/eunomia/pull/241) landed padded C `Zeroable` acceptance alongside `Pod` rejection. The derive macros are available with defaults disabled at the baseline. | Qualify packaged compile-pass and compile-fail fixtures before freezing macro acceptance. |
| Feature boundaries | Draft [#239](https://github.com/ryancinsight/eunomia/pull/239) separates derive availability. `bytemuck` remains unconditional in `crates/eunomia/Cargo.toml`, and ADR 0003 currently describes that contract. | Resolve the two feature decisions independently and prove the actual downstream opt-in/opt-out and GPU ABI graphs in 0.14.0. |
| Supported targets | [Linux CI](https://github.com/ryancinsight/eunomia/actions/runs/46290187611) and the [Rust 1.95 MSRV check](https://github.com/ryancinsight/eunomia/actions/runs/46290187265) passed at the reviewed head. The NEON differential is AArch64-only. | Native AArch64 baseline now passed. Obtain final-head AArch64 and native x86-64 dispatch, archive/NumPy, and performance evidence before beta. |
| Release controls | Main pushes and a schedule can activate pending-version publication. The explicit SemVer job names only `eunomia`. | Keep version bumps gated, compare both public surfaces, run macro compile fixtures, and record derive-first publication plus a registry-only consumer graph. |

See the [sprint ladder](backlog/milestones.md) and
[execution checklist](checklist.md#stable-release-checklist) for the
assigned versions and gates.


### Native replay and focused probes

The baseline was reconstructed from exact Git objects at `eb44a5014ad8`
and run on Apple Silicon (`aarch64-apple-darwin`) with Rust 1.97.0.
The locked offline workspace suite with `rkyv,serde` passed **249 tests
and 30 doctests**. The native test
`neon_f8_unpack_bit_matches_scalar_for_every_byte_and_phase` passed
with all 256 encodings, 16 phases and lengths 0 through 256. This
provides current E-030 execution evidence for the reviewed revision.
The final candidate still needs its own native receipt.

The locked all-target workspace check with
`--no-default-features --features rkyv,serde` passed. With CPython 3.14.7
and NumPy 2.4.5, the locked all-feature workspace run passed **251 tests
and 30 doctests**. Rust 1.95.0 passed the locked all-feature, all-target
workspace check on the same host. Array transfer and interpreter-floor
evidence remain open.

| Finding and source | Observation | Sprint disposition |
| --- | --- | --- |
| Complex range in [`types/complex/float.rs`](crates/eunomia/src/types/complex/float.rs) | `Complex64::new(f64::MAX / 4.0, 0.0).norm()` returned infinity, and the same construction with `f64::MIN_POSITIVE` returned zero. Both magnitudes are representable. `norm` computes `sqrt(norm_sqr)` and the intermediate square changes range. | 0.13.5 pins these witnesses, audits the downstream complex methods and proposes a range/branch-cut contract for the 0.14.0 decision. |
| Proc-macro crate path in [`expand.rs`](crates/eunomia-derive/src/expand.rs) | A fresh consumer resolved Eunomia as `datatype`. Applying `datatype::Pod` and `datatype::Zeroable` to a one-field transparent `u32` wrapper failed with E0433 for the generated `::eunomia` path. | 0.13.7 adds the packaged compile matrix and records the canonical-name requirement or the accepted alias behavior for 0.14.0. |
| Archive compatibility in [`packed/rkyv.rs`](crates/eunomia/src/packed/rkyv.rs) | Cow and Vec record an archived logical length and verify it against archived byte capacity. The current tests exercise in-memory round-trips and rejection. The manifest selects 32-bit archive pointers. | 0.14.4 records accepted byte/length policies and uses immutable release fixtures in addition to round-trips. |
| Runtime NumPy coverage in [`complex_provider_contract.rs`](crates/eunomia/tests/complex_provider_contract.rs) | The tests assert the selected `Element` implementation, dtype name and item size. Rust–Python array-transfer coverage remains open. | 0.14.5 adds contiguous/strided round-trips and covers the declared runtime matrix. |
| Conversion migration in [`ADR 0007`](docs/adr/0007-retire-castfrom.md) | The public crate source contains neither `CastFrom` nor `CastTo`, and the book describes them as historical. The decision record still reads Proposed. | 0.13.9 reconciles the source, publication and consumer evidence before the last incompatible API line. |
| SIMD dispatch, baseline versus candidate | Current native AArch64 test passed. The existing AVX2 differential covers the gather path. Current hosted CI uses Linux. Fresh x86 native and cross-platform evidence remain open. | 0.14.3 records actual CPU features and dispatch. 0.14.7 closes the remaining target matrix. |

The replays used `cargo +1.97.0 nextest run --offline --locked --workspace`
and its `cargo test --doc` counterpart under both feature profiles.
The checks used `cargo check --offline --locked --workspace --all-targets`
and the feature flags above. The two probes were separate path-dependent
consumer fixtures. These receipts apply to the baseline source.


### Staged 0.13.0 Leto handoff

At [Leto `beebc302`](https://github.com/ryancinsight/leto/commit/beebc302c3e6b676860e21c6184bd5ebffbe03c3),
the locked `leto-ops` check passed with published Eunomia 0.12.1.
Staging both 0.13.0 archives from [#244](https://github.com/ryancinsight/eunomia/pull/244)
and updating Leto's direct requirement and `RealElement` bound produced
two Eunomia identities. Hermes's implementations of `LaneScalar`,
`SimdOps` and `BackendKernel` applied to its 0.12.1 F16/Bf16 types,
so Leto's 0.13.0 types failed the bounds.

| Staged source | Requirement change exercised |
| --- | --- |
| Aequitas 0.5.0 archive | Point its scalar/layout dependency at 0.13.0. |
| Hermes `87832abef93a` | Point Hermes SIMD, core and intrinsics at that same identity via the workspace requirement. |
| Mnemosyne `e14d388d5b71` | Point the arena and memory paths at the same identity. Moirai picked it up through Mnemosyne. |
| Leto `beebc302c3e6` | Move the direct requirement and add the ADR 0013 complex `Scalar` bound. |

With those temporary provider requirement changes and Cargo path
overrides, `cargo tree --locked --offline -p leto-ops -i eunomia`
resolved one Eunomia 0.13.0. `cargo +1.97.0 nextest run --offline --locked
-p leto -p leto-ops` passed **1,263 tests** on Apple Silicon. These
receipts qualify the staged graph. Actual upstream releases/pins and
Leto's registry-only pair remain 0.13.0 exit evidence.


## Apollo-facing surface — zero-cost verification, 2026-09-06 — clean

Method: codegen inspection of the three surfaces Apollo consumes at scale,
chosen from an import census of Apollo's crates (503 `Complex`, 66
`layout::Pod`, 60 `layout::cast_slice`/`cast_slice_mut`). Load-invariant, so
the host's concurrent compiler load does not bear on the result.

- **Complex layout is pinned, not merely documented.** `types/mod.rs` asserts
  size, alignment, and both field offsets for `Complex32`, `Complex64`,
  `Complex<F16>`, and `Complex<Bf16>` in a `const _` block. Apollo reinterprets
  `&mut [Complex64]` as `*mut f64` inside its AVX kernels, so drift here would
  be silent; the assertions make it a build failure.
- **Complex arithmetic crosses the target-feature boundary.** `complex/ops.rs`
  carries `#[inline(always)]` on all 26 operator methods and `complex/mod.rs`
  on its 5 constructors, so an Apollo kernel under
  `#[target_feature(enable = "avx,fma")]` inlines them rather than calling out
  (the failure mode ADR 009 records in Hermes). `complex/float.rs` uses plain
  `#[inline]`, which is sound here: no Apollo file combines `target_feature`
  with `conj`/`norm_sqr`, and `apollo-fft` uses neither.
- **`cast_slice` folds to a pointer cast.** The size and alignment checks and
  the panic path are in `try_cast_slice`/`try_cast_slice_mut`, which carry no
  inline attribute — but they are generic, so their MIR ships and LLVM inlines
  them on cost. Measured cross-crate in release from a dependent crate,
  `cast_slice::<Complex64, f64>` emits `movq 8(%rcx),%rax; addq %rax,%rax;
  retq` and the `_mut` form emits `movq (%rcx),%rax; retq` — three and two
  instructions, no branch, and no panic string anywhere in the object. Adding
  `#[inline]` to the `try_*` functions would buy nothing.

Conclusion: Apollo's remaining non-power-of-two and `f32`-width gaps are not
upstream in Eunomia. Limits: this establishes emitted code for these layout
pairs on x86-64 release; it is not a throughput measurement and says nothing
about the reduced-precision types Apollo does not use.
## Strict Clippy Rustdoc closure — 2026-08-16

The fetched default head `58e5715` failed the repository's denied pedantic
Clippy floor because `crates/eunomia/src/types/complex/numpy_element.rs:8`
used the bare term `NumPy` in module documentation. The source behavior and
public API were already correct; the fix adds the required Markdown code span
around the proper noun.

Standalone verification with the Atlas overlay disabled passed: formatting,
locked workspace all-target/all-feature check, strict Clippy, Nextest 135/135,
9/9 doctests, Rustdoc, and cargo-deny 0.20.2 (`advisories ok, bans ok,
licenses ok, sources ok`). Cargo-deny reports the existing duplicate `syn`
versions as a warning; no advisory, license, source, or ban failure remains.

The audit does not claim runtime performance, GPU behavior, or release/publish
state; those remain governed by the provider's release and consumer records.

## 0.8.0 provider closure refresh — 2026-08-10

The provider's current 0.8.0 source surface is complete for its committed scope
and the version is indexed on crates.io. A clean exact-head clone passed locked
metadata, formatting, all six CI feature checks, warning-denied all-target
Clippy, 116/116 Nextest, 9/9 doctests, Rustdoc, and locked package listing. The
offline `cargo publish --dry-run` attempt is not a release failure: Cargo tried
to query the registry while `CARGO_NET_OFFLINE=true`; the online exact-revision
dry run remains an external release verification.

The provider-local closure does not claim the Atlas parent gitlink or parent
convergence audit. E-024 remains intentionally gated on a driving OCP-MXFP
quantization consumer. E-027 remains consumer-owned co-evolution: the layout
vocabulary is delivered, while optional bytemuck gating must be verified across
every no-default consumer. Hephaestus and Coeus are lean consumers, not bridge
dependencies.

## Physical-unit scalar conversion (E-035)

**Resolved 2026-07-28.** The stack audit found that Aequitas could convert
`FloatElement` values but had no provider-owned conversion seam for Eunomia's
native complex phasors. Eunomia now owns `UnitScalar`, implemented for every
shipped real float storage type and `Complex32`/`Complex64`. Scaling a complex
value applies one real coefficient to both components; Eunomia's `Complex::i()`
is a numerical imaginary unit, not a physical unit. Aequitas consumes this
single seam, so no overlapping real/complex conversion implementations or
consumer-local wrappers remain. Evidence is the Eunomia provider test and the
Aequitas complex-unit contract test. See
[ADR 0004](docs/adr/0004-unit-scalar-provider-seam.md).

## Byte-layout / transmutation / reduced-precision (E-022…E-030)

Audit of eunomia's datatype surface against `bytemuck`, `zerocopy`, `half`, and
the std `core::mem::TransmuteFrom` trait — what eunomia should own natively to
shrink its dependency surface and consolidate the stack's byte/precision
vocabulary. Method: full read of eunomia internals + web-grounded capability
matrix + stack-wide consumer sweep (12 repos). Decision:
[ADR 0003](docs/adr/0003-native-byte-layout-and-reduced-precision.md). Baseline:
stable **1.95.0** pin (no `#![feature]` gates; SIMD via stable `#[target_feature]`
+ `is_x86_feature_detected!`).

### Owns vs delegates

| Concern | State | Backing |
| --- | --- | --- |
| `Complex<T>`, `F32`/`F64`/`I8`/`I16`/`I32` | Native | `#[repr(C/transparent)]` + `const _` layout asserts |
| `F8`(E4M3)/`Bf8`(E5M2)/`F4`(E3M0)/`Bf4`(E2M1) | **Native** with canonical RNE conversion | `u8`, `convert` kernel (E-023) |
| `F16`/`Bf16` | **Native** | transparent `u16` wrappers (E-025) |
| f16/bf16 ↔ f32 conversion | **Native** | `convert::{narrow,widen}` (E-022/E-025) |
| `Pod`/`Zeroable` markers | **Native + bridged** | Eunomia markers; foreign impls now, optional gating proposed by E-026 |
| `cast_slice`/`bytes_of`/`from_bytes` / `pod_read_unaligned` | **Native** | checked `layout` vocabulary (E-026) |

### Capability matrix (BM bytemuck 1.14 · ZC zerocopy 0.8 · HF half 2.3 · TF std TransmuteFrom · EU eunomia)

| Capability | BM | ZC | HF | TF | EU |
| --- | --- | --- | --- | --- | --- |
| Compile-time layout check | ✗ silent-UB marker | ✓ derive+`KnownLayout` | — | ✓ compiler-proven | partial (`const _`) |
| Unaligned read | ✓ | ✓ | — | ~ | ✓ |
| Runtime-checked transmute | ✓ `CheckedBitPattern` | ✓ `TryFromBytes` | — | ✗ | ✗ |
| Slice reinterpret | ✓ `cast_slice` | ✓ DST/`Ref` | ~ `HalfFloatSliceExt` | ~ Sized | ✓ `layout` |
| Sub-byte floats (f8/f4) | ✗ | ✗ | ✗ | ✗ | **✓ only provider** |
| f16/bf16 hardware conversion | ✗ | ✗ | ✓ F16C/fp16 | ✗ | ✓ F16C + scalar |
| Derive-checked safety | partial | ✓ | — | ✓ | ✗ |
| no_std | ✓ | ✓ | ✓ | ✓ nightly | ✓ |

Safety-model spectrum: bytemuck (`unsafe` marker, silent UB) → zerocopy (derive
compile-checked) → std `TransmuteFrom` (compiler-proven, but nightly/unstable/
[unsound #129097]). **`TransmuteFrom` is not adoptable** (stable pin);
**bytemuck cannot be dropped** (wgpu/metal/cuda fix `Pod` at the buffer
boundary); the external reduced-precision provider is fully replaceable (no
required lock-in; the current tests use an independent IEEE-754 oracle).

### Gaps

Correctness — **G-C1 (resolved E-028)** the no_std `has_avx512f` branch tested
`"avx512bw"` (copy-paste) and both no_std AVX-512 branches dropped `avx512vl`;
`arch.rs` now tests `avx512f`/`avx512bw` respectively and both branches require
`avx512vl`, mirroring the `std` runtime check and the intrinsics'
`#[target_feature]` set.
**G-C2 (resolved E-023)** sub-byte narrowing now uses round-to-nearest-even.
**G-C3 (pinned E-023)** Bf8 is IEEE E5M2; F8/Bf4/F4 are finite-only with the top
exponent reserved for NaN. OCP types remain gated on a consumer (E-024).
**G-C4 (resolved E-029)** the dispatch `unsafe` blocks, the 18 intrinsic
`unsafe fn`, the sole `transmute` (`avx512.rs:56`), and the `unsafe impl
bytemuck::…`/`layout` marker impls now all carry `// SAFETY:` (or a rustdoc
`# Safety` section); the crate-wide `#![allow(clippy::missing_safety_doc)]` is
gone. The `Pod`/`Zeroable` justifications are backed by the `const _`
size/alignment/offset assertions in `types/mod.rs`.
**G-C5 (resolved E-029)** the `impls/field.rs` "frozen" tests' `#[cfg(any())]`
gate had landed inside a doc-comment, leaving the tests live; the stray gate is
removed.

Architecture — **G-A1 (resolved E-025c/E-037)** the external reduced-precision
provider was removable; Eunomia's provider and test source are now direct-
dependency-free. Criterion's benchmark-only `ciborium` edge still resolves
`half` transitively and is not used by datatype code.
**G-A2 (partially resolved E-026)** Eunomia owns markers and checked byte
operations; default-on bytemuck gating remains proposed with E-027 consumer
co-evolution. **G-A3 (resolved E-023)** all
sub-byte scalar and packed-table conversions use the E-022 kernel.
**G-A4 (resolved E-025b)** native `F16`/`Bf16` exposed storage only through
their tuple field, forcing SIMD consumers to couple to representation details.
Const `from_bits`/`to_bits` methods now own the representation-preserving
boundary and round-trip every `u16` pattern exactly.

Tests/docs — **G-T1 (resolved E-023)** analytical and exhaustive sub-byte
conversion tests now pin all four formats. **G-T2 (decode delivered E-030;
execution evidence open)** `neon::unpack_f8_to_f32` is now a branchless
16-lane arithmetic decode. Its exhaustive differential against the scalar
kernel is `cfg(target_arch = "aarch64")` and has not been executed: every
CI job runs on `ubuntu-latest` (E-030).
**G-D1**
`impls/wrappers/numeric.rs:217` mislabelled Bf8 "1.4.3"; corrected by E-023.

**Resolved:** G-C1 via E-028 (arch.rs no_std `avx512vl` guard); G-C4/G-C5 via
E-029 (unsafe SAFETY across the packed SIMD path + scalar `bytemuck` impls;
field.rs doc cruft); G-C2/G-C3/G-A3/G-D1 via E-023 (sub-byte fold onto the kernel:
RNE + pinned conventions + one generic home); G-A2 byte-layout vocabulary
delivered via E-026 (native `layout` module; default-on `bytemuck` gating
proposed with E-027 consumer co-evolution); G-A1 fully resolved by E-025/E-025b/E-025c
(`F16`/`Bf16` native `u16`, explicit bit access, foreign raw-half impls deleted,
independent IEEE-754 test oracle); G-T2 via E-030 (branchless NEON F8 decode; the aarch64
differential is written, not executed). Still open: E-026/E-027 (optional
foreign bridge and consumer co-evolution), E-030 (aarch64 execution evidence).

**Re-verified 2026-07-27** (source audit, independent of the E-028/E-029
delivery claims): `arch.rs` `has_avx512f`/`has_avx512bw` test the correct
feature strings and both no_std branches gate on `avx512vl`; all 18
`pub unsafe fn` carry a rustdoc `# Safety` section; every `unsafe impl` in
`types/mod.rs`, `layout/marker.rs`, and `types/complex/numpy_element.rs` has a
`// SAFETY:` justification (the `numpy::Element` impls document layout
equivalence with `num_complex::Complex`); no crate-wide `#![allow(...)]`
remains in `lib.rs`; no `cfg(any())` remains in `impls/field.rs`. G-C1/G-C4/G-C5
were previously listed unannotated in **Gaps** while their resolution was
recorded only in this paragraph — the inline markers above now match their
siblings so the section cannot be misread as open work.

Non-gaps (verified, do not chase): `TransmuteFrom` not adoptable; `zerocopy` not
a migration target (sole stack use is out-of-scope consus `IntoBytes::as_bytes`);
bytemuck bridged not dropped.

### E-025b (native reduced-precision bit-pattern contract) — delivered

- Hermes' scalar and ISA kernels require raw lane construction/extraction, not
  a numeric conversion. Eunomia now owns that contract through const
  `F16::from_bits`/`to_bits` and `Bf16::from_bits`/`to_bits`.
- Evidence: exhaustive round trips over all 65,536 patterns for both formats,
  explicit signed-zero and NaN-payload preservation, four runnable doctests,
  the full 81-test suite, warning-denied Clippy, no-default build, rustdoc,
  baseline-revision semver checks, and a Hermes all-feature check using Cargo's
  local path override.

### E-025c (production raw-half retirement) — delivered

- Deleted Eunomia's foreign `NumericElement`, `FloatElement`, sealing, and
  `CastFrom` implementations for `half::f16`/`half::bf16`; native `F16`/`Bf16`
  remain the only reduced-precision provider types.
- Eunomia's direct `half` declarations and imports were removed; an independent
  IEEE-754 reference preserves exhaustive conversion coverage. Criterion's
  benchmark-only serializer dependency still resolves `half` transitively.
- Current consumer evidence shows Hermes and Leto are raw-half-free. Apollo's
  raw-half FFT type remains an Apollo-owned surface and does not depend on the
  deleted Eunomia implementations.
- Evidence: direct manifests and source exclude `half`; all-feature check and
  warning-denied Clippy pass; Nextest passes 86/86; doctests pass 5/5;
  no-default check, rustdoc, and 0.5→0.6 semver classification pass. Hermes 0.4
  and Leto 0.39 pass all-target/all-feature checks. Hephaestus 0.17 passes the
  same workspace check after its stale Hermes 0.3/Leto 0.38 lock entries advance
  to those merged native-provider defaults.

### Consumer blast radius (source sites; `/target/` excluded)

The current no-default sweep finds 22 first-party consumers. Six also declare
bytemuck (Apollo, Athena, CFDrs, Kwavers, Mnemosyne, and RITK); 16 do not.
E-027 preserves the six direct consumers' foreign contracts only where their
Eunomia types require the bridge. The raw-half provider gate is closed:
Hermes and Leto use native Eunomia reduced-precision types. Apollo retains an
independent raw-half FFT surface that belongs to its transform contract.

### E-022 (native f16/bf16 kernel) — delivered

- `convert::{narrow, widen}`: one generic const-parameterized IEEE narrow/widen
  kernel (RNE ties-to-even, subnormals, inf/NaN, f32-subnormal path).
- Evidence: bit-exact vs `half` — exhaustive widen (all 2¹⁶, f16+bf16), exhaustive
  finite round-trip, ~4.2M-case rounding sweep (every exponent/round/guard/sticky
  decision), pinned known-value + ties-to-even cases. `fmt`/`clippy -D warnings`/
  `nextest` 52/52 / doctest / rustdoc clean. Additive `pub mod convert` — [minor].

### E-023 (canonical sub-byte conversion) — delivered

- E5M2 instantiates the IEEE policy; finite-only E2M1/E4M3/E3M0 instantiate the
  reserved-top-exponent policy. Both policies monomorphize the same arithmetic.
- The four scalar conversion bodies and the separate packed-table conversion
  module are deleted. Exact widening, finite-encoding round trips,
  special-value mappings, ties-to-even boundaries, and every packed scalar/ISA
  dispatch encoding are value-tested.
- The cutover corrects E5M2/E2M1 subnormal scales, E2M1 finite limits, and the
  four-bit negative-limit sign encodings.
- Evidence: no-default/all-feature checks, warning-denied all-target/all-feature
  Clippy, Nextest 60/60, doctest 1/1, rustdoc, and semver checks pass. A
  temporary integration workspace path-patched Leto, Hephaestus Core, and
  Hephaestus WGPU to Eunomia 0.4.0 and passed `cargo check`. An AArch64
  dependency-free compile harness includes the actual kernel and NEON module,
  verifying the changed cross-ISA source at compile time; execution evidence is
  x86-64.

### Residual risk (byte-layout / reduced-precision)

- **R1** Native RNE is bit-exact vs `half` for f16/bf16 (E-022). Sub-byte
  formats have no external oracle; E-023 therefore pins them with analytical
  reference values, exhaustive finite-encoding round trips, and rounding laws.
- **R2** OCP-vs-IEEE sub-byte convention (G-C3) is a product decision with GPU-
  quantization impact; settle before E-024 migrates formats onto the kernel.
- **R3 (closed)** E-025 re-backed `F16`/`Bf16`; E-025b supplied the bit contract;
  Hermes/Leto migrated; E-025c removed the obsolete foreign raw-half surface.
- **R4** bytemuck 1.14 (pin) predates several 1.25 helpers; E-026 changes only
  feature ownership and existing foreign impl availability.
- **R5** 22 fetched first-party defaults disable Eunomia defaults; E-026 must
  pass their candidate gates before the provider change is ready.

---

## E-021 (complex provider cutover) — delivered

- Eunomia PR #36 (`34d0cc8`) removes the direct `num-traits` dependency and
  publishes the native complex identity, ABI, and NumPy contracts.
- Hephaestus PR #48 (`82bb3a7`) removes direct `num-complex` ownership from its
  manifests and production sources. Device eigenvalue buffers and Python NumPy
  results now use Eunomia complex values without an intermediate vector copy.
- Leto PR #42 (`cf47686`) removes the root `num-complex` dependency and direct
  source use. Its production graph contains no `num-complex`, `nalgebra`, or
  `ndarray`; `nalgebra` and `ndarray` remain test/benchmark oracles with their
  retirement tracked in Leto.

### Evidence

- Compile-time assertions pin both complex layouts and the selected NumPy
  `Element` implementations.
- Eunomia passes no-default/all-feature checks, warning-denied all-target and
  all-feature Clippy, Nextest 53/53, doctests, rustdoc, and semver checks. The
  provider-contract suite covers ABI round-trips, native/generic identities,
  and NumPy trait identity.
- Hephaestus passes affected all-target/all-feature checks and Clippy, Nextest
  264/264 on real devices, the supported minimal feature set, doctests,
  rustdoc, semver checks, and the installed PyO3 NumPy eigenvalue test.
- Leto passes warning-denied all-target/all-feature Clippy, Nextest 305/305,
  doctests 8/8, rustdoc, and semver checks. Manifest/source and production-graph
  residue scans confirm the dependency boundary.

## ADR governance — generated index refresh

The four ADR source headers already use the canonical `Status: Accepted` token.
The tracked `docs/adr/README.md` table was stale and now records those same
statuses. The change is derived documentation only; no decision content or
provider contract changed. The cross-repository status remains owned by Atlas
`ATLAS-ADR-GOV-058`.
