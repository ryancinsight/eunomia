# ADR 0012: Eunomia release scope for 1.0

Status: Accepted  \
Date: 2026-11-10  \
Change class: [arch] (pre-1.0 ladder; no numeric kernel, representation, or public-surface change)  \
Delivery: backlog/milestones.md  \
Revision 2026-12-14: M-layout-derives moves from 0.13.0 to 0.14.0 because
0.13 shipped without the layout-derive exits. M-0.12-cohort closes and
leaves the ladder: tag `crate-eunomia-v0.12.0` (`b2477bd8fde1`) published
eunomia and eunomia-derive 0.12.0 on 2026-10-29 with the NumPy 0.30 bundle,
so M-1.0 no longer needs it.

## Context

Eunomia (workspace 0.12.0) provides the stack's scalar datatype law: native
complex, reduced-precision conversion kernels, the `RealField`/`ComplexField`
scalar field surface, const native float construction, and the unit-scalar
provider seam. The backlog carries open provider work (the 0.12 cohort
bundle, since published; the landed digamma provider (PR #185); the
in-progress layout-derive migration) and consumer-owned migrations chained
through apollo, and no milestone ladder exists to 1.0.

## Decision

Adopt a five-milestone ladder to 1.0 recorded in `backlog/milestones.md`:

- **M-special-functions** (0.13.0): the special-function surface (digamma
  provider) lands with hosted gates.
- **M-layout-derives** (0.14.0, moved from 0.13.0): the provider-owned
  `Pod`/`Zeroable` derives and the proposed default-on bytemuck feature land
  independently, with the
  complete no-default consumer matrix in ADR 0003 passing before gating lands.
- **M-0.12-cohort** (0.12.0): the NumPy 0.30 bundle publishes with
  receipts. Closed: delivered by the 0.12.0 release (tag
  `crate-eunomia-v0.12.0`).
- **M-1.0** (1.0.0): stable scalar-law surface (authority-gated) with
  documented contracts and release gates satisfied.
- **M-ecosystem** (needs M-1.0): consumer-owned migrations (apollo-first chain,
  ritk, CFDrs, gaia remainder) and on-demand OCP-MXFP formats proceed against
  the stable surface; they do not gate 1.0.

## Alternatives

- Leave progress implicit in backlog items: rejected because stack policy
  requires a runnable capability ladder, and every ladder above Eunomia cites
  scalar law.
- Target 1.0 in one step: rejected because the then-unpublished cohort bundle and the
  in-flight provider migrations are unresolved.
- Gate 1.0 on the apollo-first consumer chain: rejected because consumer-owned
  migrations follow the stable surface; ordering is M-ecosystem needs M-1.0,
  not the reverse.

## Consequences

- Open items carry `milestone:` assignments; milestones close only when exit
  checks pass on fetched default commits; 1.0 release/publication remains
  authority-gated.
- Proposed ADR 0007 (retire CastFrom/CastTo) must resolve to Accepted or
  Declined before M-1.0 closes; the ladder does not prejudge it.
- E-024 (OCP-MXFP formats) stays on-demand: it enters M-ecosystem only when a
  driving quantization consumer appears.
- This ADR is rewritten in place as scope evidence changes.
