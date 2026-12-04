# ADR 0003: Native byte-layout & reduced-precision vocabulary

- Status: Accepted (native conversion and runtime dependency retirement landed)
- Date: 2026-07-18
- Class: [arch] (grows eunomia's owned surface; shrinks external deps; ripples to
  every reduced-precision / GPU-byte consumer)
- Supersedes/relates: [ADR 0001](0001-eunomia-datatype-ssot.md) (datatype SSOT),
  [gap_audit.md](../../gap_audit.md) §Byte-layout / reduced-precision.

## Context

Eunomia is the datatype law but does not fully own two datatype concerns it is
the natural home for:

1. **Reduced precision.** `F16`/`Bf16` previously wrapped the external
   `half::f16`/`half::bf16`; the provider did not own their representation. The sub-byte
   `F8`/`Bf8`/`F4`/`Bf4` are already native but hand-rolled four times, and they
   **truncate** instead of rounding to nearest-even and pin an unpinned,
   non-standard special-value convention.
2. **Byte layout / transmutation.** Eunomia borrows `bytemuck::{Pod,Zeroable}`
   for its scalar markers and owns no "safe to view as bytes" / slice-reinterpret
   vocabulary; the stack reaches for `bytemuck` directly at ~530 call sites.

The audit established the constraints that bound the decision:

- Eunomia targets **stable 1.95.0** → the std `core::mem::TransmuteFrom` trait
  (nightly `#![feature(transmutability)]`, experimental, no stabilization track,
  open soundness hole [#129097]) is **not adoptable**.
- **wgpu/metal/cuda contractually require `bytemuck::Pod`** at the buffer
  boundary (all ~530 stack sites are internal GPU-ABI structs, no cross-crate
  public `Pod` type) → bytemuck cannot be removed, only bridged.
- **The external reduced-precision implementation has no required lock-in**;
  its stack surface was a bounded set of conversion methods and public element
  types. It is fully replaceable by provider-owned representations.
- The stack's entire `zerocopy` need is one call (`IntoBytes::as_bytes`, in
  out-of-scope consus). The earlier external reduced-precision implementation
  supplied a differential oracle, but it is not required by Eunomia's native
  implementation or test source.

## Decision

**D1 — Own reduced-precision conversion and arithmetic; retire the `half`
runtime dependency.** One generic const-parameterized conversion kernel
(`convert::{narrow, widen}`, `<const E, const M>`) owns nearest-ties-to-even
narrowing, subnormals, infinities, and NaNs. Binary16, bfloat16, and sub-byte
formats instantiate it without an external reduced-precision dependency.
Arithmetic decodes exact integer significands, computes add, subtract,
multiply, divide, and Rust `%` remainder, then rounds once to the destination
format using nearest-ties-to-even. IEEE formats retain infinity and NaN
results; finite-only formats saturate overflow and infinity results to signed
maximum finite and preserve invalid-operation NaNs. NaN payload bits are not a
contract. Tests use an independent value-level oracle.

**D2 — Own a byte-layout vocabulary at zerocopy's checked tier; bridge, do not
replace, bytemuck.** Eunomia gains marker traits (`Zeroable`, `Pod`-equivalent)
and the safe reinterpretation the stack actually uses (`cast_slice`(+mut),
`bytes_of`, `from_bytes`, unaligned read), machine-checked for eunomia's own
types via the existing `const _` size/align assertions + per-impl `// SAFETY:`.
Eunomia-owned wrappers and `Complex<T>` may additionally implement the foreign
`bytemuck::{Pod,Zeroable}` traits at GPU boundaries. A blanket bridge is not
possible under Rust's orphan rules. The re-exported derives support concrete
`repr(C)` and one-field `repr(transparent)` ABI types; generic `repr(C)` `Pod` derives are rejected
because stable Rust cannot prove that arbitrary field combinations contain no
padding. Backend-owned ABI structs continue to own their direct `bytemuck`
contracts. Scope is bounded to what the audit found consumers use — **no
OCP/checked-transmute surface is built speculatively.**

**D3 — Pin the sub-byte special-value convention explicitly; add OCP-MXFP as a
distinct format family only when a consumer needs it.** `Bf8` (E5M2) uses the
IEEE infinity/NaN convention. `F8` (E4M3), `Bf4` (E2M1), and `F4` (E3M0) are
finite-only: the whole top exponent is reserved for NaN, and narrowing
saturates infinity or overflow to the signed maximum finite value. Arithmetic
also saturates overflow and nonzero division-by-zero results. Invalid
operations produce NaN. These contracts are documented and reference-tested.
OCP-MXFP FP8/FP4 (no infinity; the emerging GPU-quantization standard, which
Eunomia's `F4`=E3M0 matches no
format of) is added as new types selected through a public special-value policy
parameter **when Coeus/Hephaestus quantization requires it** — not before.

**D4 — `TransmuteFrom` and `zerocopy` are reference tier only**, not
dependencies: `TransmuteFrom` is an internal, nightly-gated audit aid at most;
`zerocopy`'s design (derive + `KnownLayout` compile-checked safety) is the model
D2's checked tier emulates on stable.

## Options considered

- **Adopt `std::mem::TransmuteFrom` as the transmutation foundation** — rejected:
  nightly-only, unstable, unsound today; eunomia must stay stable (D4).
- **Reimplement all of bytemuck/zerocopy in eunomia and drop both** — rejected:
  over-engineering (anti-cargo-cult) and impossible for the wgpu boundary that
  fixes `bytemuck::Pod`. D2 bridges instead and scopes to used surface.
- **Keep wrapping `half`; only fix the sub-byte truncation** — rejected: leaves a
  removable runtime dep on the datatype-law crate and forgoes the consolidation
  of five conversion implementations into one kernel (D1).
- **Re-back `F16`/`Bf16` on `u16` and drop `half` in one commit** — rejected:
  breaking field-type change with ≥1 external constructor (`hermes` test builds
  `Bf16(half::bf16::…)`); sequenced as a co-evolution unit instead (E-025).
- **Match OCP-MXFP for the existing sub-byte types now** — rejected: a behavior
  change with GPU-quantization impact and no current consumer; additive new
  types when needed (D3, justified-constructs).

## Consequences

- Eunomia's datatype code owns reduced-precision representations and
  conversions; tests use an independent IEEE-754 oracle. Criterion resolves
  `half` only through its benchmark serializer.
- One conversion kernel replaces five implementations and fixes the
  truncation/convention defects (G-C2/G-C3/G-A3).
- Stack consumers use Eunomia's reduced-precision types directly.
- Exhaustive encoding, rounding-decision, packed-dispatch differential, and
  special-value tests pin every shipped format. Host-supported AVX2/AVX-512 is
  exercised; AArch64 remains compile-checked only.
- Delivered work is in [CHANGELOG.md](../../CHANGELOG.md); open residue is in
  [backlog.md](../../backlog.md).

## Revision note — 2026-09-28

Reduced-format operators now compute exactly and round once; finite-only
overflow saturates, while `%` follows Rust truncating-quotient semantics.
Rounding follows SoftFloat §6.1; remainder follows the Rust Reference.
The assignment regression compares `%=` with `%`: E2M1 finite-only arithmetic
saturates `2 * 2` to its maximum finite value `3`, so `3 % 2` is `1`, not `0`.

## Revision note — 2026-12-02

The 0.12 bridge remains unconditional. For 0.13, D2 proposes a default-on
`bytemuck` feature that gates only Eunomia's foreign bytemuck implementations;
the native markers, checked byte operations, and independent `derive` feature
remain available without it. This preserves the default API while allowing
lean consumers to exclude bytemuck.

At the fetched defaults, 22 first-party consumers disable Eunomia's defaults.
Six also declare bytemuck directly (Apollo, Athena, CFDrs, Kwavers, Mnemosyne,
and RITK); the other 16 do not. Electra is the driving lean consumer. Its exact
candidate must pass the ordinary dependency audit and metadata must show only
two first-level external provider edges: Eunomia to `libm` and Aequitas to
`typenum`. The zero-external `--strict-transitive` goal remains open.
Hephaestus and Coeus do not require the bridge: neither names bytemuck in its
current manifests or Rust source.

The migration therefore requires one reviewed co-evolution unit: add the
default-on feature, verify default/no-default/no-default-plus-feature graphs,
enable it explicitly only for consumers whose public contracts need Eunomia
types to implement foreign bytemuck traits, and pass all 22 consumer gates plus
Electra's ordinary audit and metadata-edge check. No source, version, or
publication change implements this proposal before that review.

[#129097]: https://github.com/rust-lang/rust/issues/129097
