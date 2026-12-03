# Eunomia checklist

[Atlas v1 dependency backlog and release checklist](docs/atlas-v1-handoffs.md)

## Stable release checklist

Basis `31f90b4808c0`, representative manifest `eunomia 0.12.1`. Target 1.0.0. [Backlog item](backlog.md#eunomia-stable-qualification).

- [ ] [patch] Compare the subnormal sweeps and boundary rows in EUNOMIA-POWI-SUBNORMAL-SWEEP to the derived error bound. Establish which carry-drop mutant is detected in each format and retain the exact original regressions.
- [ ] [patch] Reconcile the 0.12 cohort milestone with the indexed 0.12.1 pair. Re-run layout-derive contracts in a Hephaestus consumer and verify the scalar law shared with Aequitas.
- [ ] [major] Freeze numeric representation and promotion contracts with explicit rounding, accumulator and rejection cases for owned parity rows. Attach target-specific results before release review.
- [ ] [patch] **0.12.2.** Replay subnormal integer powers across supported formats at the carry boundary. Record the reference result, bound in ULPs, and a failing case for a dropped carry. Cut it from a branch at the `0.12.1` tag: `main` carries the breaking `Complex` bound of ADR 0013 ([EUNOMIA-REAL-COMPONENT-RELEASE](backlog.md#EUNOMIA-REAL-COMPONENT-RELEASE)). [Source and baseline](gap_audit.md#incremental-release-baseline).
- [ ] [minor] **0.13.0.** Qualify special functions and layout derives as separate exits. Check representation in a Hephaestus consumer and scalar behavior in Aequitas with one resolved provider. The layout-derive exit is not closed: the committed exit also requires the E-026 bytemuck gating with its consumer gates and the Hephaestus GPU-buffer verification of the marker bounds. The merged feature contract establishes the derive opt-in: the derive macros are optional, the package-identity test compares Cargo's own identifiers, and the derive-off example is a compile-fail doctest that CI runs without default features. The feature matrix compiles the default and the no-default configuration; the derive-only configuration is read by the contract test through Cargo’s metadata and dependency tree but is not compiled by the matrix. The special-function and the Hephaestus and Aequitas consumer exits run against the published 0.13.0 provider.
- [ ] [major] **1.0.0-beta.1 → 1.0.0-rc.1 → 1.0.0.** Freeze the supported surface at beta. The number-format and layout guarantees survive a packaged downstream build, with rounding and exceptional values covered. Repeat the applicable exits on the exact RC before stable promotion. Run the [release scope](docs/adr/0012-release-scope-1-0.md) exits and attach reviewed, exact-revision evidence for this member’s [Atlas qualification criteria](https://github.com/ryancinsight/atlas/blob/17b0124a7548ad81e817284afc5cb115c1d1bc78/docs/parity/repositories.json).

Target version: 0.13.0

Sprint phase: Execution

## EUNOMIA-0121 [patch] — release the accepted numeric corrections

- [x] Backport complex fold identities, finite real extremes, and bounded
  integer powers without adding the unsigned-exponent method to the 0.12 API.
- [x] Verify the released API baseline and both workspace archives.
      The published 0.12.0 consumer reproduces the failures. The
      maintenance source passes 237 tests, 196 API checks, and strict
      Clippy. The derive crate source matches 0.12.0.
- [ ] Publish derive before the scalar crate and verify registry-only consumers.

## EUNOMIA-NUMPY-030-UNRELEASED-BUNDLE [major] — 0.12.0 cohort integration

- [x] Record the approved 0.11/0.4/binding 0.2/common FFI 0.30 plan as resolved.
- [x] Stage the assessed optional NumPy/PyO30.30 requirements and lock delta in
      an isolated clone, preserving factory source/tests and package versions.
- [x] Add explicit Breaking/Migration coverage and accepted ADR 0011 without
      changing accepted ADR 0010's factory rationale.
- [x] Have the existing PR #182 owner review the staged bundle and accept
      ADR 0011 for integration into the unreleased 0.11 source.
- [x] Rebase the bundle onto the published 0.11.0 baseline and carry it in the
      0.12.0 cohort; the derive crate keeps the workspace version.
- [ ] Renew all final-head feature/native/NumPy/MSRV/API/package/supply-chain/
      documentation gates and independent review on the integrated source.
- [ ] Satisfy actual GitHub checks/reviews and coordinated consumer floors.
- [ ] Merge in approved bridge-first order, then verify immutable publication.

Earlier factory-only receipts below keep their original revision scope; they
do not certify this combined bundle. No publication is authorized before the combined final-head gates and
bridge-first integration requirements pass.

## EUNOMIA-CONST-NATIVE-FLOAT [minor] — current slice

- [x] Reproduce the missing const factory and preserve the full input domain.
- [x] Centralize native const/runtime construction without changing the guard.
- [x] Execute analytic const and differential exponent/sign boundary regressions.
- [x] Classify the public addition as minor; retain the workspace version.
- [x] Pass local six-feature checks, strict all-feature lint, 220 native and
      215 NumPy tests (zero skips), 26 doctests per configuration, warning-denied
      docs, MSRV 1.95 and both standard package builds at implementation head
      `5929293`. Local NumPy 2.5.1 uses Python 3.14; hosted 3.13 remains pending.
- [x] Pass the additional stricter additive API comparison (223 applicable
      checks, 30 inapplicable skips) and unchanged supply-chain gate.
- [ ] Pass final-head hosted CI and the blocking release API validation.
- [ ] Review the exact final PR head and prepare current Git consumer floors.
- [ ] Merge normally only when applicable gates and coordination are complete.
- [ ] Verify automatic publication and immutable archive identity/checksum.

## EUNOMIA-DEFAULT-RELEASE-VERSION [major] — current slice

- [x] Distinguish published 0.9.2 from default's merged breaking API retirement.
- [x] Align workspace/internal versions and record the 0.10 migration boundary.
- [x] Pass the unchanged six-way feature matrix, native/NumPy tests, strict
      all-target Clippy, documentation and doctests.
- [x] Pass blocking API classification and verify both standard packages.
- [x] Coordinate provider-first publication with the downstream owners; consumer
      requirements and final acceptance follow provider availability.
- [x] Collect required CI at the exact final PR head, merge normally, and
      verify both immutable registry receipts before marking delivery complete.
- [x] Verify both 0.10.0 archives, checksums and VCS metadata from the published
      merge; ADR 0009 records the source, checks and publisher receipts.

## E-037 [patch] — Remove the external reduced-precision oracle (Owner: Codex)

- [x] Claim the provider-local test, manifest, ADR, and PM scope on the clean
      default head.
- [x] Replace the `half` dev oracle with an independent IEEE-754 reference
      module while preserving exhaustive and rounding-boundary coverage.
- [x] Remove the workspace and crate `half` declarations and synchronize the
      E-025c records; retain the documented Criterion/ciborium transitive edge.
- [x] Pass format, strict all-target/all-feature Clippy, Nextest, doctests,
      Rustdoc, and the standalone locked lockfile check.
- [ ] Push, merge, and refresh the Atlas provider pointer in a separate
      convergence increment.

## ATLAS-EUNOMIA-NAN-CONTRACT-2026-08-21 — current slice

- [x] Define one real-scalar min/max contract: one NaN is ignored, two NaNs
      remain NaN, `min(-0, +0)` is `-0`, and `max(-0, +0)` is `+0`.
- [x] Implement the contract in the `NumericElement` default and document the
      native primitive-float overrides; keep Complex's explicit ordering.
- [x] Add generic value-semantic tests for all shipped real scalar types and
      `RealField::clamp` NaN-bound cases.
- [x] Synchronize the numeric book and accept ADR 0005.
- [x] Run exact-head format, strict all-target/all-feature Clippy, Nextest
      **138/138**, doctests **9/9**, Rustdoc, and locked package listing at
      final code head `0cf3c7d`. The focused signed-zero regression also passes
      under Nextest.
- [x] Fresh staged-library `mdbook test` and `mdbook build` passed at the
      implementation head `ba51a16`; the later commits change only tests,
      checklist state, and the Unreleased changelog. The static `mdbook build`
      passes at `0cf3c7d`.
- [ ] Re-run local staged-library `mdbook test` against `0cf3c7d` after the
      shared target cache is uncontended and lane-owned artifacts are rebuilt;
      the current retry is invalidated by cached artifacts whose dep-info points
      at `D:/atlas/repos/eunomia` and by missing fresh `rkyv` compiler-artifact
      messages. Hosted fresh-build coverage remains pending.
- [ ] Push the provider branch, open the PR, and collect terminal hosted gates.
- [ ] Merge the provider change, then refresh the Atlas gitlink in a separate
      convergence increment.

## ATLAS-EUNOMIA-NUMPY-CI-2026-08-20 — current slice

- [x] Confirm the optional NumPy boundary is consumed by Hephaestus and
      Kwavers, while Eunomia has no standalone Python packaging surface.
- [x] Add the dedicated Python 3.13 / NumPy 2.5.1 CI job with pinned action
      SHAs and finite 20-minute execution budget.
- [x] Add a runtime dtype contract for `Complex32` (`complex64`, 8 bytes) and
      `Complex64` (`complex128`, 16 bytes); focused Nextest passes 4/4.
- [x] Install `nextest@0.9.140` in the NumPy job after hosted run
      `32412277378` failed because the command was not on `PATH`.
- [x] Confirm the feature compiles locally. The locked overlay gate and strict
      local Clippy remain blocked by the shared `[patch.unused]` lock state and
      GNU/MSVC shared-cache mismatch respectively; no such claim is made.
- [ ] Collect hosted CI at the exact branch head, then synchronize the Atlas
      and provider completion records.

## E-036 [patch] — strict Clippy Rustdoc closure — closed 2026-08-16

- Owner: Codex; claimed 2026-08-16 from the clean provider default `58e5715`.
- Scope: `crates/eunomia/src/types/complex/numpy_element.rs` Rustdoc and this
  provider checklist/gap audit only. No numeric or public API behavior changes.
- Acceptance: standalone format, locked workspace check, warning-denied
  all-target/all-feature Clippy, Nextest, doctests, Rustdoc, and cargo-deny
  pass at the final provider head; the corrected terminology is documented.
- [x] Correct the Clippy `doc_markdown` failure and synchronize the audit
      evidence. The exact default head is now verified by standalone format,
      locked all-target/all-feature check, strict Clippy, Nextest 135/135,
      doctest 9/9, Rustdoc, and cargo-deny advisories/bans/licenses/sources.

## FloatElement sign-preserving roots (cbrt/rsqrt/nth_root) — done

- [x] Add sign-preserving `cbrt` to `FloatElement` — PR #60 (`bba10b6`).
- [x] Add sign-preserving `rsqrt` and `nth_root` to `FloatElement` — PR #63,
      merged `1a52590`.
- [x] Verify the consumer migrations resolve against `1a52590`: CFDrs PR #341
      (`e30704b2`), kwavers PR #364 (`1cb63974`), ritk PR #139 (`ec7e2e4c`).

## E-REL-001 [patch] — crates.io Trusted Publishing

- [x] Add and validate the release workflow, then register `eunomia` against
      `ryancinsight/eunomia/.github/workflows/rust-release.yml` in crates.io.
- [x] Confirm Eunomia `0.8.0` is indexed on crates.io (2026-08-09) and validate
      the clean-provider package gates: metadata, formatting, all six feature
      checks, warning-denied Clippy, 116/116 Nextest, 9/9 doctests, Rustdoc,
      and `cargo package --locked --list`.
- [x] Re-verify 2026-08-12 at the provider worktree head: no-default-feature
      check, warning-denied all-target/all-feature Clippy, Nextest 117/117
      (all features), 9/9 doctests, and strict all-target check pass.
- [x] Run an online `cargo publish --locked --package eunomia --dry-run` from
      exact default head `d252f968`; Cargo packages 73 files, verifies the crate,
      and stops at the expected dry-run upload boundary.
- [x] Add a hosted Rust 1.95.0 all-target/all-feature MSRV gate using the
      committed lockfile and pinned action SHAs; run `31789001841` passes at
      PR head `b6c3d9a`.


## E-034 [minor] — provider relative equality (Owner: Codex `/root`)

- [x] Take over the stale staged provider increment blocking Helios hosted
      compilation without disturbing any unrelated repository state.
- [x] Correct relative scaling to use both operands' absolute magnitudes and
      cover negative `f32`/`f64` values.
- [x] Pass Eunomia format, no-default-feature check, warning-denied Clippy,
      Nextest (94/94), doctest (9/9), warning-denied Rustdoc, and SemVer
      (196/196), plus clean-provider Helios compilation.
- [x] Publish Eunomia at `884d193`, advance Atlas to `a5279bf`, and pass hosted
      Helios run `29882508040` at the pinned consumer head `22bea48`.

## E-025c [major] — retire the production raw-half surface (Owner: Codex)

- [x] Reconcile the live consumer graph: Hermes and Leto use native Eunomia
  reduced-precision types; Apollo's remaining raw-half FFT surface is
  Apollo-owned and does not consume Eunomia's foreign impls.
- [x] Delete the foreign raw-half numeric/cast surface and remove the external
      reduced-precision dependency from the provider graph.
- [x] Update provider tests, Rustdoc, README, changelog, and residual-risk
  records for the breaking 0.6.0 contract.
- [x] Pass format, feature, warning-denied Clippy, Nextest (86/86), doctest
  (5/5), rustdoc, semver, and path-overridden Hermes/Leto/Hephaestus checks.
  Hephaestus also proves its lock must advance from Hermes 0.3/Leto 0.38 to the
  merged native-provider Hermes 0.4/Leto 0.39 defaults.
- [x] Publish Eunomia `0.8.0`; crates.io indexing is confirmed at
      https://crates.io/crates/eunomia and the provider release workflow is
      verified. The exact online dry-run remains tracked under E-REL-001.
- [x] Merge the 0.8.0 provider revision into the remote default and refresh the
      Atlas gitlink/convergence audit; current default is `d252f968` and the
      parent pointer already records that exact head.


## E-021 [arch] — native complex provider cutover

- [x] Audit direct and transitive `num-traits`/`num-complex` ownership in
  Eunomia, Leto, and Hephaestus.
- [x] Record the breaking contract and migration in ADR 0002.
- [x] Remove Eunomia's direct `num-traits` dependency and foreign identity
  implementations.
- [x] Add compile-time complex ABI assertions and value-semantic provider tests.
- [x] Align the optional NumPy/PyO3 boundary with version 0.29.
- [x] Pass format, warning-denied Clippy, Nextest, doctest, rustdoc, feature,
  and semver gates.
- [x] Publish Eunomia first, then update and verify Leto and Hephaestus:
  Eunomia PR #36 (`34d0cc8`), Hephaestus PR #48 (`82bb3a7`), and Leto PR
  #42 (`cf47686`) are merged into their remote defaults.

## E-022 [minor] — native binary16/bfloat16 conversion kernel (Owner: Claude)

Next increment after E-022: E-023 (fold sub-byte formats onto the kernel + pin
conventions). See ADR 0003 / gap_audit §Byte-layout for the full workstream
(E-022…E-030).

- [x] Audit eunomia vs bytemuck/zerocopy/half/`TransmuteFrom`; record ADR 0003 +
  gap_audit findings + backlog E-022…E-030.
- [x] Add `convert::{narrow, widen}` generic const-parameterized IEEE kernel
  (RNE ties-to-even, subnormals, inf/NaN, f32-subnormal).
- [x] Differential-verify bit-exact vs `half`: exhaustive widen (2¹⁶ × 2),
  exhaustive finite round-trip, ~4.2M rounding sweep, pinned ties-to-even.
- [x] Pass fmt, clippy `-D warnings`, nextest (52/52), doctest, rustdoc.
- [x] Commit and merge PR #37 (`6f431f2d`) into `main`.

## E-023 [minor] — canonical sub-byte conversion (Owner: Codex)

- [x] Pin the existing E5M2, E2M1, E4M3, and E3M0 conventions with analytical
  known-value, special-value, round-trip, and ties-to-even tests.
- [x] Generalize the native conversion kernel over the finite-only
  reserved-top-exponent policy without duplicating the arithmetic.
- [x] Replace all four hand-written type conversions and packed conversion
  tables with the canonical kernel.
- [x] Correct sub-byte numeric constants to match their declared layouts.
- [x] Pass format, feature, warning-denied Clippy, Nextest, doctest, rustdoc,
  semver, and downstream Leto/Hephaestus checks.

## ADR governance — generated index refresh

- [x] Confirm ADR 0001–0004 already carry canonical `Status: Accepted`
  headers; no decision content changes are in scope.
- [x] Regenerate `docs/adr/README.md` from the provider ADR headers and verify
  exact generator equality in the Atlas overlay.
- [x] Synchronize the provider backlog and gap audit with the derived-index
  refresh; retain the root Atlas ADR-governance item as the cross-repository
  status owner.
