# ADR 0012: Eunomia release scope for 1.0

Status: Accepted  \
Date: 2026-11-10  \
Change class: [arch] (pre-1.0 ladder and qualification scope)  \
Delivery: [versioned sprint ladder](../../backlog/milestones.md)

Revision 2026-12-02: Record the published 0.12 cohort, add ADR 0013's first
release and Leto co-evolution to 0.13.0. Assign each planned minor line
its own `.0` through `.9` sprints and retain `.10+` for compatible
follow-up work. Continue the released 0.12 line from `.2` as needed.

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

- **0.12.2 through 0.12.9** are conditional maintenance checkpoints
  from the published line. Cut a patch for a documented 0.12.x need.
- **0.13.0** carries the ADR 0013 bound with Leto co-evolution and the
  landed layout-derive repair. **0.13.1 through 0.13.9** close the
  compatible numeric, macro and dependency qualification sprints.
- **0.14.0** carries approved public API and feature decisions, including
  the E-027/E-026 migration and separate derive feature. **0.14.1 through
  0.14.9** qualify its artifact, platform, performance and feature contract.
- Keep each minor line open for its required `.10+` patches before
  advancing. A further incompatible change needs a new minor line with
  the same patch cadence.
- **1.0.0-beta.1**, **1.0.0-rc.1** and **1.0.0** freeze, rehearse and
  stabilize the documented two-crate contract respectively. Promotion
  depends on passing evidence at the tested revision and release approval.
- **M-ecosystem** follows 1.0. The broader Apollo-first dependency
  migrations and on-demand OCP-MXFP work remain consumer-owned.

## Rationale

A single release would couple the known Leto bound migration to the
draft derive change, the bytemuck decision, and native target evidence.
Separate incompatible lines permit staged consumers and a registry
baseline for each compatibility patch. The `.9` exit makes the disposition
of each earlier sprint visible before another minor line or beta. The 0.12.x maintenance branch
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
