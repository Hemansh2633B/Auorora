# Roadmap after the 0.9 integration

These are proposed decision gates, not release dates or commitments to specific hardware. [Implementation status](IMPLEMENTATION_STATUS.md) describes what is already in the tree.

| Milestone | Scope | Evidence needed to advance |
|---|---|---|
| **0.9 — integrated experimental desktop** (merged) | Native/Winit server, default SCTK and optional GTK shell, file desktop, standalone apps, provider-backed laptop controls and optional Fedora session/suite. | [Merge qualification](QUALIFICATION_0.9.md); a merged feature isn't a stable release. |
| **0.10 — reliability and compatibility** (in development) | Prioritize reproducible failures on real seats: reconnect, preview rollback, VT loss, suspend/wake, laptop key delivery and provider turnover. Repeat shell replacement, install/upgrade/remove and focus tests. | Publish per-device pass/fail observations; sustained matched workloads; keyboard-only, large text and human Orca walkthroughs with actionable failures. |
| **0.11 — desktop completeness** (proposed) | Use existing task IDs and workspace validation to improve task grouping/discovery; close tested context-menu and focus gaps rather than adding another window manager. | End-to-end interaction on both shells where supported, accessible fallback, bounded resource use and regressions tested on installed RPMs. |
| **1.0 — daily-use qualification** (gate, not forecast) | Define supported hardware and app/portal scope. Qualify recovery, accessibility, permissions, compatibility and upgrades on that scope. | Independent reproduction of the [release checklist](RELEASE_CHECKLIST.md), documented exclusions, reviewed security boundaries, measured performance and no unresolved release blockers. |

No universal Fn-lock, camera privacy switch, haptic interface or future capture protocol is implied by these milestones.

The first 0.10 slices are now implemented: request identity/cleanup checks, service turnover, graphics-only reacquisition, bounded shutdown, GTK task overview, and hardware evidence export. Results and gaps are tracked at [0.10 qualification](QUALIFICATION_0.10.md). The [road to 1.0](ROAD_TO_1.0.md) defines the proposed support boundary rather than a release date.
