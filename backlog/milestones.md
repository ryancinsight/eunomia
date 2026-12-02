# Eunomia release sprints

[Release scope](../docs/adr/0012-release-scope-1-0.md) ·
[Backlog](../backlog.md#eunomia-stable-qualification) ·
[Execution checklist](../checklist.md#stable-release-checklist) ·
[Source audit](../gap_audit.md#incremental-release-baseline)

Both crates advance in lockstep. Each minor line starts at `.0` and has
individual `.1` through `.9` sprints before advancing. A line can
continue with `.10`, `.11` and later compatible follow-ups if evidence
or defects remain. Name the later patches consecutively as they are
filed. A `.9` exit records the disposition of every earlier sprint,
including carried work. Unresolved release blockers keep the line open.

The core and derive crate share the workspace version and the
derive dependency requirement. Each row names a sprint target and the
evidence for closing it. Keep version changes off `main` until the release
cut is approved because the pending-version publisher runs on pushes
and schedule. Compare patch releases with the published contract of their
line. Route incompatible feature or behavioral changes to the next
minor boundary. If a new incompatible change is needed after 0.14.9,
plan 0.15.0 through 0.15.9 before resuming stable qualification.

<a id="M-0.12-cohort"></a>

## Published 0.12 baseline

0.12.0 shipped the NumPy/PyO3 0.30 cohort. Both 0.12.1 tags point to
[`b05dc0611628`](https://github.com/ryancinsight/eunomia/commit/b05dc06116286e195203c67e54727b6703356195).
Use the archived pair for API, macro acceptance, binary layout and
performance comparisons. Older versions remain release history.

<a id="M-012-maintenance"></a>

## 0.12.2–0.12.9 · conditional maintenance

Each remaining 0.12 slot is a triage checkpoint for consumers pinned to
0.12.x. Work starts from the shared release tag, or a later approved
0.12.x tag. Main already carries the incompatible `RealElement` bound.
Release a compatible fix only for a documented 0.12.x need. If a slot
closes through evidence or carry-forward, record that disposition and
use the next available patch number for an approved registry cut. Track
the sprint-to-release mapping if the two differ. The maintenance line
runs independently of 0.13.0. Use 0.12.10+ only for a continuing pinned
consumer and the same compatibility gates.


| Version | Sprint | `eunomia` | `eunomia-derive` | Acceptance evidence |
| --- | --- | --- | --- | --- |
| 0.12.2 | Integer-power maintenance | If a pinned consumer needs a correction, isolate `traits/float/power.rs` and port relevant [#237][powi-pr] tests to the 0.12.1 tag. | Rebuild the published expansion contract and both packages. | Identify the consumer failure and replay the original and boundary rows. Test-only sweep evidence can close the checkpoint without a registry cut. |
| 0.12.3 | Padded `Zeroable` backport | Verify the re-export and native byte behavior against the 0.12.1 graph. | If needed, backport only padded C `Zeroable` acceptance from [#241][padding-pr]. | Padded C `Zeroable` compiles and zeroes fields. Padded `Pod` still fails. Test a pinned Electra-style fixture with both feature profiles. |
| 0.12.4 | Checked-count maintenance | Qualify a reported legacy range or rounding correction in `convert/{integer,count}.rs`. | Compile published marker fixtures at MSRV. | Cover last representable and first rejected `usize` inputs by target width. Compare exact, rounded, saturating and typed-error outcomes to 0.12.1. |
| 0.12.5 | Byte views maintenance | Triage fixes in `layout/bytes.rs`, including empty or unaligned views and rejected vector casts. | Replay positive and negative padding fixtures. | Verify sizes, alignments and offsets. Retain the original vector on rejection and verify allocation identity on successful reinterpretation. |
| 0.12.6 | Packed archive maintenance | Qualify a pinned archive issue in `packed/{slice,vec,cow,rkyv}.rs` while preserving the 0.12 wire contract. | Check package behavior with `rkyv` and `serde` toggled. | Read released and candidate fixtures, including empty and odd-length containers, and compare validated outcomes. |
| 0.12.7 | NumPy bridge maintenance | Reproduce a pinned 0.30-cohort interop issue under the original Rust and Python requirements. | Build direct and re-exported derives in core and NumPy consumer fixtures. | Verify dtype, item size and re/im round-trip with the affected binding, preserving the published optional-feature contract. |
| 0.12.8 | Native dispatch maintenance | For a reported discrepancy, exercise the affected scalar, NEON, AVX2, AVX-512 or F16C path from the maintenance tag. | Check unchanged layout acceptance on the same target. | Attach actual CPU/feature evidence and compare edge and tail bits on the old and corrected revisions. |
| 0.12.9 | Maintenance closeout and provenance | Reconcile 0.12.0/0.12.1 notes, interpreter documentation and pinned consumers. | Reconcile matching tags, checksums, archive provenance and macro support. | Record a disposition for every slot and carry relevant cases forward. Compare any released patch with the 0.12.1 pair. |

<a id="M-real-components"></a>
<a id="M-special-functions"></a>
<a id="M-numeric-hardening"></a>

## 0.13.0–0.13.9 · scalar and macro contracts

Start with the 0.12.1 baseline and a staged Leto candidate. Update
Aequitas, Hermes and Mnemosyne to the same candidate package identity
before testing Leto. A Leto-only upgrade fails when Hermes traits belong
to the old provider. Keep release and adoption receipts separate from
the [local staging result](../gap_audit.md#staged-0130-leto-handoff). The patch
sprints then build the compatibility, feature and migration evidence
needed for 0.14.0. Capture 0.13.0 benchmark inputs before the feature
change. Use 0.13.10+ for compatible fixes or remaining verification.
The 0.13.9 gate must account for the resulting exact approved head.


| Version | Sprint | `eunomia` | `eunomia-derive` | Acceptance evidence |
| --- | --- | --- | --- | --- |
| 0.13.0 | Real complex components | Ship [ADR 0013][complex-adr] with 23 real markers, 18 admitted complex component rows, nested `NumericElement` rejection and the inherited float bound. | Ship padded `Zeroable` acceptance. Verify padded C, padding-free C, generic transparent and rejected generic C `Pod`. | Build staged Leto with `Scalar + RealElement + Neg` and one Eunomia identity across Aequitas, Hermes and Mnemosyne. Check Coeus, Apollo F16 and Electra. Rerun Leto with adopted pins and registry packages after indexing. |
| 0.13.1 | Integer-power proof | Review [#237][powi-pr], retain the old pins and ten format sweeps, and resolve the bound margin, quotient bias, saturation guard and extreme-value findings. | Recheck the 0.13.0 macro acceptance and packaged fixture. | Record independent error estimates, eight carry-drop detections, F4/Bf4 limitations and surviving mutant disposition. If #237 lands before `.0`, use `.1` for residual proof. |
| 0.13.2 | Scalar conversions and checked counts | Audit `count.rs`, `integer.rs`, `odd.rs` and `kernel.rs`. Cover count reciprocal, double rounding, const/runtime parity, and 32/64-bit boundaries where supported. | Compile fixed-size scalar and array layout fixtures across target widths. | Replay ≤8-bit encoding sweeps and existing 16-bit cases with the independent oracles. Verify width-aware `ceil` conversion, typed errors and unchanged test coverage after count-test consolidation. |
| 0.13.3 | Extrema, ordering and signed zero | Reconcile ADR 0005, primitive and wrapper ties, complex lexicographic selection, fold identities and NaN behavior. | Recheck float and complex marker acceptance. | Record both argument orders and `to_bits` for real and imaginary axes. Send proposed behavior changes to 0.14.0. |
| 0.13.4 | Special functions | Audit `traits/digamma.rs` and `float_special` against independent fixtures for reflection, poles, roots and overflow transitions. | Build default and no-default macro consumers on MSRV. | Retain per-format error budgets and references for digamma, Bessel functions and roots. Document cases where a finite error bound is inapplicable. |
| 0.13.5 | Complex range and branch-cut audit | Pin the observed magnitude range failures in `types/complex/float.rs`. Trace `ln`, `sqrt` and `powf`, and audit `ComplexField::modulus` and `UnitScalar` separately. | Recheck native `Complex32`/`Complex64`, F16/Bf16 field offsets and derived containers. | Distinguish `norm` and `norm_sqr` range guarantees. Record scaled reference and signed-zero branch-cut rows. Route approved observable changes to 0.14.0. |
| 0.13.6 | Representation and promotion evidence | Inventory storage versus arithmetic/intermediate precision in `ops/floats/arithmetic` and `impls/field.rs`, including reduced complex and accumulator paths. | Record layout checks for mixed-field containers, zero-sized fields and padding. | Map NUM-REP/NUM-PROMOTE to each format, operation, tie rule, exceptional value and rejection. Compare with independent specifications or exact reference values. |
| 0.13.7 | Proc-macro compile contract | Exercise canonical re-exports in a fresh package consumer and manual native marker implementations. | Qualify direct and re-exported macros, struct shapes, array and const generics, align/packed modifiers, padding, invalid fields and aliased dependencies. | Compile positive and negative fixtures at MSRV and the CI toolchain. Record the alias failure and proposed policy for 0.14.0. |
| 0.13.8 | Feature and downstream preview | Model independent bytemuck and derive graphs under both default settings. Recheck Hephaestus and Coeus GPU call sites under E-027. | Preview [#239][derive-pr] on a candidate branch with default macros and explicit `derive` for no-default users. | Prove isolated and feature-unified graph behavior using Electra, Apollo, Kwavers GPU, RITK Snap, Metis Platform and Helios. Preserve 0.13.x feature defaults. |
| 0.13.9 | Last 0.13.x gate | Resolve ADR 0007 source/consumer evidence, `from_f64` naming, `RealField` constants and observable numeric changes for 0.14.0. | Finish macro-path and acceptance decisions and list intended feature or impl differences. | Compare both packages with 0.13.0 and accept or defer each proposed break with rationale, evidence and migration instructions. |

<a id="M-layout-derives"></a>
<a id="M-platform-qualification"></a>

## 0.14.0–0.14.9 · feature transition and platform qualification

Start after the 0.13.x gate and staged downstream migrations. 0.14.0 is
the planned last incompatible line. The remaining patches qualify its
published contract. Use 0.14.10+ for compatible corrections or missing
evidence. Rerun the freeze-entry gate on the last required patch.


| Version | Sprint | `eunomia` | `eunomia-derive` | Acceptance evidence |
| --- | --- | --- | --- | --- |
| 0.14.0 | Feature and API boundary | Land approved contract changes. Complete E-027 before E-026 gating and revise ADR 0003 if the default-on `bytemuck` bridge changes. Preserve native markers and byte APIs. | Land the approved derive feature and macro-path decision independently of the bridge. Qualify default macros and explicit `derive`. | Allowlist the exact API, runtime and macro delta. Rerun staged consumers before approval and registry consumers after derive-first publication. |
| 0.14.1 | Packaged feature matrix | Prove no-default native layout, explicit bridge, serde, rkyv and NumPy combinations. Record normal/build trees and feature unification. | Test default, direct and explicit derive graphs. Confirm the isolated lean Electra fixture excludes the derive parser stack. | Both normalized manifests resolve with a clean lockfile and no checkout override. Identify which features bring each dependency into the graph. |
| 0.14.2 | Byte layout and GPU ABI | Qualify `layout/bytes.rs` for empty, unaligned, zero-size, incompatible lengths and capacities, mutable write-through and allocation identity. | Run packaged `repr(C)` and transparent acceptance and rejection across supported ABIs. | Verify exact sizes, offsets, bytes and ownership behavior. Attach Hephaestus/Coeus GPU layout witnesses and actual execution status. |
| 0.14.3 | Native SIMD and no-std dispatch | Rerun E-030 on native AArch64. Exercise x86-64 scalar/AVX2/AVX-512/F16C and the no-std dispatch contract where supported. | Run target-dependent compile fixtures at the supported toolchains. | Record dispatch, CPU features, alignment, tails, finite bits, signed zeros and documented NaN behavior. Distinguish target builds from native execution. |
| 0.14.4 | Packed storage and archival compatibility | Qualify nibble order, odd tails, zero-copy slices, COW mutation, serde data and rkyv archives. Audit logical length and archived-width policies for Cow and Vec. | Check package/macro behavior under archive feature combinations. | Read released reference bytes and independently constructed valid fixtures for both formats. Verify checked views and the legacy read policy. |
| 0.14.5 | NumPy complex interop | Extend dtype assertions with complex64/128 interchange, contiguous and strided round-trips, ownership and re/im ordering. | Run packaged derives with NumPy on and off. | Execute supported interpreter/NumPy floors and a nominated recent combination. Record matched Rust/Python dependency versions and platform exclusions. |
| 0.14.6 | Performance and memory | Benchmark conversion/unpack, reduced arithmetic, layout-cast reuse and allocations versus a recorded 0.13.0 baseline. Preserve the existing AVX2 gather evidence. | Measure clean build cost with `derive` enabled and with the isolated lean graph. | Record CPU, toolchain, features, repetitions and uncertainty. Approve per-target regression limits before judging measurements. |
| 0.14.7 | Cross-platform and numeric parity | Close unfinished NUM-REP/NUM-PROMOTE rows and confirm Windows/macOS/Linux and supported no-std target status. Recheck widths, endianness and error classes. | Replay supported marker shapes at MSRV and the CI toolchain by target. | Each owned parity row has runnable evidence or a reviewed scope disposition. Record native runs, compile-only rows and unsupported configurations. |
| 0.14.8 | API, book and migration parity | Reconcile README, book, generated figures, Rustdoc and examples with actual API, archive and feature contracts. | Document both macro entry points, feature activation, padding errors, macro-path policy and supported layouts. | Run warning-denied rustdoc, doctests, book/figure checks and examples from shipped package contents under their declared features. |
| 0.14.9 | Freeze entry and release controls | Close known correctness gaps and rehearse manifests, lockfiles, package plans, API and consumer evidence on the candidate. | Compare the proc-macro API and acceptance grid, confirm derive-first order and rehearse interrupted publication handling. | Review the freeze packet with both API/macro diffs, exact package plan, provenance evidence and applicable downstream reports before beta. |

<a id="M-1.0"></a>

## 1.0.0-beta.1 · freeze the two-crate contract

**Dependency:** 0.14.9 (or the last required 0.14.x patch) and reviewed ADRs.

Freeze exports, macro acceptance, feature defaults, Rust/platform support,
the guarantees for packed/archive bytes and optional interop, and the
[Atlas NUM-REP and NUM-PROMOTE criteria][atlas-criteria]. For each owned
parity row record the encoding, exact or rounded conversion, tie rule,
intermediate precision/accumulator behavior, rejection and special-value
cases, and reproducible evidence. Record representation and interop
guarantees only for interfaces Eunomia owns. Build the book, migration
guide and both archives. Test clean package consumers against the exact
beta dependency graph.

## 1.0.0-rc.1 · rehearse stable release

**Dependency:** beta review and closure of its findings.

Run the full gate matrix on the exact RC. Review both API diffs and the
derive acceptance matrix against the beta contract. Execute downstream
release smoke tests for Leto, Electra, Aequitas, Hephaestus, Coeus and the
other feature-specific consumers as applicable. Run the publish-plan
gate, verify the archives and dependency order, and resolve each package
from an isolated consumer without workspace/path overrides. Use another
`rc.N` for any candidate correction and refresh affected evidence. Reopen
beta review if the frozen public contract changes.

## 1.0.0 · stabilize and publish

**Dependency:** RC acceptance, reviewed final-head evidence, and release
approval.

Repeat the shared gates on the final versioned commit. Review the diff
from RC, including manifests and lockfile. Publish and verify
`eunomia-derive` before `eunomia`. Confirm both registry checksums, tags,
archive source identity, docs.rs and book links, and clean post-index
resolution. Record candidate-versus-final evidence and hand off Atlas
pins after the real consumer gates pass. If only the derive crate indexes,
record its immutable receipt and recover the scalar publication using the
same qualified source and verified dependency; track any required package
correction under a new version.

<a id="shared-release-gates"></a>

## Shared release gates

For each sprint record both crate versions, exact SHA, feature graph,
target/toolchain, pass/fail/skip status, and receipt links. Use the
repository's locked checks for formatting, workspace type checking, strict
Clippy, Nextest, doctests, warning-denied rustdoc, MSRV, separate NumPy CI
and supply-chain policy. Exercise actual feature splits and independent
numeric/layout oracles where changed. Run package planning on the exact
tree and compare both public API surfaces. Compile fixtures cover macro
behavior beyond what an API diff can see. Record applicable Atlas
qualification and independent review. Qualify the intended registry graph
in staged packages before publishing and again against registry-only
packages after indexing. Give each authorization an exact commit and
package pair. Record the baseline, command, expected result, actual result,
and evidence location for each gate. Run `cargo fmt --all -- --check`, the
locked feature and Clippy matrices, `cargo nextest run --locked --workspace`,
`cargo test --locked --workspace --doc`, and the package plan with the sprint's
applicable features and target flags. Record independent review and
explicit status for any unavailable gate.

<a id="M-ecosystem"></a>

## After 1.0.0 · consumer-owned follow-up

Continue the Apollo-first num-complex migration (E-011), then RITK
(E-012), CFDrs (E-012b), the CFDrs/Gaia num-traits remainder (E-013), and
OCP-MXFP (E-024) when a driving consumer exists. These broad migrations
follow stability. The targeted consumer migrations needed by ADR 0013
and feature gating remain explicit sprint gates above.

[powi-pr]: https://github.com/ryancinsight/eunomia/pull/237
[derive-pr]: https://github.com/ryancinsight/eunomia/pull/239
[padding-pr]: https://github.com/ryancinsight/eunomia/pull/241
[complex-adr]: ../docs/adr/0013-real-complex-components.md
[atlas-criteria]: https://github.com/ryancinsight/atlas/blob/17b0124a7548ad81e817284afc5cb115c1d1bc78/docs/parity/repositories.json
