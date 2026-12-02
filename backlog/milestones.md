# Eunomia release sprints

[Release scope](../docs/adr/0012-release-scope-1-0.md) ·
[Backlog](../backlog.md#eunomia-stable-qualification) ·
[Execution checklist](../checklist.md#stable-release-checklist)

Both workspace crates, `eunomia` and `eunomia-derive`, advance in lockstep.
`x` identifies the stable contract, `y` groups coordinated pre-1.0 API,
behavior, or feature changes, and `z` carries compatible fixes and
qualification. Cargo treats each `0.y.0` line as incompatible with the
previous line. Each sprint ends at a verified source revision. A target
version is a release candidate only after its gates pass and release approval
is recorded. Leave the workspace version and the derive dependency
requirement alone during implementation sprints: the `main` publisher can
publish pending versions on push or schedule.

<a id="M-0.12-cohort"></a>

## Published baseline · 0.12.0 and 0.12.1

Both crates shipped in the NumPy/PyO3 0.30 cohort. Both 0.12.1 tags point to
[`b05dc0611628`](https://github.com/ryancinsight/eunomia/commit/b05dc06116286e195203c67e54727b6703356195).
Use the published pair for API, macro acceptance, binary layout, and
performance comparisons. Record archive checksums and provenance separately
from release availability when reconciling historical receipts.

<a id="M-012-maintenance"></a>

## 0.12.2 · conditional maintenance patch

**Dependency:** 0.12.1 tags. This sprint does not gate 0.13.0.

- **`eunomia`** — Backport only a concrete compatible fix needed by a
  remaining `0.12.x` consumer. The test-only [powi sweep][powi-pr] is a
  candidate for backport evidence. Its presence alone does not require a
  registry release.
- **`eunomia-derive`** — Carry the published macro contract. If a 0.12.x
  consumer needs the padded `Zeroable` correction, qualify its isolated
  backport while preserving `Pod` rejection of padding.
- **Exit** — Start at the shared tag commit and compare both crates with the
  0.12.1 archives. Preserve public paths, features, layouts, and documented
  behavior. Keep ADR 0013 out of the patch. Dry-run the maintenance-tag
  publishing path and test a registry-only `^0.12.1` Leto consumer before an
  authorized release. Record the reason and carry-forward plan if skipped.

<a id="M-real-components"></a>
<a id="M-special-functions"></a>

## 0.13.0 · publish the real-component contract

**Dependency:** 0.12.1 baseline and the [ADR 0013][complex-adr] co-evolution
plan. Prepare the Leto change against the exact candidate before approval.

- **`eunomia`** — Ship the merged `RealElement` bound. Prove the 23 admitted
  real markers, all 18 existing signed/float complex component rows, nested
  `NumericElement` rejection, and the inherited `FloatElement` bound.
  Preserve complex layout, reductions, and reduced-precision FFT use.
  Confirm the already-shipped digamma paths still conform. Close the
  existing [powi sweep][powi-pr] against the integrated head or record what
  still needs verification before the cut.
- **`eunomia-derive`** — Ship the landed [padded `Zeroable` repair][padding-pr].
  Compile padded C `Zeroable`, padding-free `Pod`, and generic transparent
  fixtures. Reject padded `Pod` and unconstrained generic C `Pod`. Exercise
  an Electra-style parameter struct in a fresh package consumer.
- **Exit** — Allowlist the expected 0.12.1 API and macro delta. Build and
  test Leto with `T: Scalar + eunomia::RealElement + Neg<Output = T>`
  against the candidate pair, then verify the same graph from the released
  pair after authorized derive-first publication. Verify one `eunomia`
  identity in the Leto graph. Keep Coeus's `FloatElement` implementation
  and Apollo's `Complex<F16>` call site in the smoke matrix.

<a id="M-numeric-hardening"></a>

## 0.13.1 · numeric and macro regression patch

**Dependency:** 0.13.0 and its exact consumer receipts.

- **`eunomia`** — Close the remaining power-bound margin, quotient-bias, and
  saturation-guard findings. Keep format-extreme bit fixtures and the
  F4/Bf4 limitations visible in mutation evidence. Qualify complex/real
  signed-zero ties and checked `usize` count conversions against
  target-width limits. Preserve the documented behavior in patch changes
  and route any change to a published guarantee to 0.14.0. Consolidate
  count-test placement and measure existing cast-lint allowances.
- **`eunomia-derive`** — Add packaged positive and negative compile fixtures
  for representation, field bounds, and padding. Cover the re-export path,
  the direct proc-macro dependency, and the documented trait namespace.
  Baseline supported generic bounds and diagnostics.
- **Exit** — Tests or derived bounds explain every retained numeric
  exception. Record the input/oracle, target, error bound, and expected
  failing rows for mutation checks. Compare to 0.13.0 for API, features,
  representative bytes, and macro acceptance, then run the shared gates.

<a id="M-layout-derives"></a>

## 0.14.0 · settle the feature and public API boundaries

**Dependency:** 0.13.1 and compatible downstream previews.

- **`eunomia`** — Qualify E-027 consumer migration before E-026 bytemuck
  gating. Audit current Hephaestus and Coeus GPU ABI call sites, keep
  native marker/byte APIs available, and add an explicit default-on
  `bytemuck` bridge only with a reviewed ADR 0003 revision and working
  bridge-enabled, bridge-disabled and `default-features = false` graphs.
  Prove identical sizes, alignments, offsets, and byte views at the GPU
  boundary.
- **`eunomia-derive`** — Use the [derive feature candidate][derive-pr] as a
  separate decision from the bytemuck bridge. Keep macros in defaults and
  qualify explicit `derive` in no-default builds. Prove the lean Electra
  graph excludes `eunomia-derive`, `syn`, `quote` and `proc-macro2` in an
  isolated fixture with no other dependencies that pull them in. Build
  Apollo, Kwavers GPU, RITK Snap and Metis Platform with explicit `derive`
  on the affected manifests and record Helios's default-feature control.
  Recheck real feature-unified graphs against the release after indexing.
- **Public API decisions** — Resolve ADR 0007 after checking current
  exports and consumers, with a migration for any retained removal
  requirement. Decide the `from_f64` rename with an ADR and caller
  census. Accept the `RealField` constants only with consumer evidence
  and native-bit conformance, or defer them explicitly. Land approved
  contract changes in this line and record both crates' migration
  guidance before freeze.
- **Exit** — Feature trees and consumer tests demonstrate both opt-out
  paths, including a mixed graph whose feature unification could conceal
  a missing manifest declaration. Package tests cover the default,
  no-default native layout, explicit derive, and explicit bridge paths.
  If a default-feature decision changes, review its migration and update
  the stable-scope criteria before advancing.

<a id="M-platform-qualification"></a>

## 0.14.1 · platform, persistence, and performance qualification

**Dependency:** 0.14.0 and its declared feature contract.

- **`eunomia`** — Execute the native E-030 NEON f8 bit differential on
  AArch64. Compare supported x86-64 SIMD paths and scalar fallback on the
  same vectors, including tails, alignment, NaN payload and signed zero.
  Exercise the no-std dispatch contract for EUNOMIA-NOSTD-AVX512-DETECTION-TEST.
  Check packed odd lengths and borrowed/owned paths, cross-version rkyv
  reads and validation failures, serde round-trips, and NumPy complex dtype
  identity, strides and round-trips under the supported interpreter
  matrix. Record applicable pointer-width and target exclusions.
- **`eunomia-derive`** — Run the packaged macro fixtures under default and
  explicit derive features on supported target/toolchain combinations,
  including the declared MSRV. Confirm a clean native-marker-only consumer
  keeps the derive feature disabled. Audit expansion and layout cases for
  any target-dependent acceptance.
- **Exit** — Attach native CPU/target/toolchain metadata and execute the
  applicable rows on x86-64 Linux and AArch64, plus Windows/macOS on the
  supported surfaces. Cross-compilation is compile evidence. Compare
  conversion, unpack, layout-cast codegen, and allocation/reuse to a
  recorded 0.13.0 baseline using fixed workloads and repeat runs.
  Set and review per-target regression tolerances before judging
  candidate results. Close unexplained deviations and document the
  supported matrix before beta.

<a id="M-1.0"></a>

## 1.0.0-beta.1 · freeze the two-crate contract

**Dependency:** 0.14.1 and reviewed ADRs.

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
packages after indexing.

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
