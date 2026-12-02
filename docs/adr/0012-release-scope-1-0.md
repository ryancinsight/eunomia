# ADR 0012: Eunomia release scope for 1.0

Status: Accepted  \
Date: 2026-11-10  \
Change class: [arch] (pre-1.0 ladder and qualification scope)  \
Delivery: [versioned sprint ladder](../../backlog/milestones.md)

Revision 2026-12-02: Record the published 0.12 cohort, add ADR 0013's first
release and Leto co-evolution to 0.13.0, and sequence the compatibility
patches, feature decisions and stable qualification as distinct sprints.

## Context

Eunomia provides the Atlas scalar datatype contract: native complex,
reduced-precision conversions, scalar field traits, native float
construction, and the unit-scalar provider seam. The workspace releases
`eunomia` and `eunomia-derive` together. The NumPy/PyO3 0.30 cohort and
0.12.1 maintenance pair are published. Main carries the real-component
bound from [ADR 0013](0013-real-complex-components.md). Native byte-layout
derives have shipped, and feature gating needs downstream qualification.

## Decision

Use the versioned sprint ladder as the schedule and the stable-release
checklist as its execution record.

- **0.12.2** is a conditional maintenance patch from the shared 0.12.1
  tag commit for a documented 0.12.x consumer need.
- **0.13.0** carries the ADR 0013 bound with Leto co-evolution and qualifies
  the landed layout-derive repair. **0.13.1** closes compatible numeric
  and macro regression work.
- **0.14.0** resolves the remaining public API and feature decisions,
  including E-027 consumer migration, E-026 bytemuck bridge gating, and
  the separate derive-feature proposal. **0.14.1** closes platform,
  artifact and performance qualification.
- **1.0.0-beta.1**, **1.0.0-rc.1** and **1.0.0** freeze, rehearse and
  stabilize the documented two-crate contract respectively. Promotion
  depends on passing evidence at the tested revision and release approval.
- **M-ecosystem** follows 1.0. The broader Apollo-first dependency
  migrations and on-demand OCP-MXFP work remain consumer-owned.

## Rationale

A single release would couple the known Leto bound migration to the
draft derive change, the bytemuck decision, and native target evidence.
Separate incompatible lines permit staged consumers and a registry
baseline for each compatibility patch. The 0.12.x maintenance branch
lets caret consumers receive fixes while keeping their bound contract.

## Consequences

- Keep both package versions and the workspace derive requirement
  coherent. Verify both packages in dependency order and resolve clean
  staged and registry-only consumers.
- Resolve [ADR 0007](0007-retire-castfrom.md) to Accepted or Declined
  before freeze. Record any associated consumer changes and release
  notes in the last pre-freeze API sprint.
- Keep provider-owned Atlas NUM-REP and NUM-PROMOTE evidence scoped to
  representation, promotion, precision, rounding, and rejection. Native
  target, macro, and package evidence must identify the exact candidate.
- Keep version changes off the publishing branch until authorized release
  gates pass. This plan does not authorize publishing.
