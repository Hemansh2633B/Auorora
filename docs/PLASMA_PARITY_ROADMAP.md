# Desktop foundation programme

Use [feature IDs and acceptance contracts](PLASMA_FEATURE_PARITY.md) to track work. Dates are not release criteria. Each slice needs a Rust owner, a user-visible interaction, a failure case, accessible keyboard behavior, migration/recovery and an exact-revision evidence link. An implemented profile field is not an EQUIVALENT rating.

| Foundation | Deliverables | Exit gate |
|---|---|---|
| A · 0.11 | Shared panels, four edges, multiple output placements, validated widget layouts, editor, tray/task host foundation | Compare actual pixels and work areas in both shells through restart and hotplug. Finish panel focus traversal, complete SNI/DBusMenu host, qualify installed portal cancellation and preserve v1. |
| B · 0.12 | Desktop containment/placement, timer/notes/folder/catalogue, bounded asynchronous runner, recent/forget, calculator and explicit commands | Slow runner cancelled, no shell evaluation, widget crash isolated, workloads measured. |
| C · 0.13 | Independent Activities, per-output desktops, placement/rules and task grouping, present/grid/effects | Migrate and delete a context without losing apps; reduced-motion fallback and stable focus. |
| D · 0.14 | Module search/deep links, theming/validated import, shortcuts, startup/defaults and accessibility | Revert/backup; no scripts in themes; keyboard and spoken operation on named modules. |
| E · 0.15 | Capability-aware hardware, power, printers/storage, Fedora/Flatpak software management | Provider loss/denial/identity turnover verified; no service-manager replacement or permission widening. |
| F · 0.16 | OSK, dwell, magnification, isolation for extensions, backup, reviewed capture/remote and companion design | Consent, visible indicator, protected surfaces, revocation and crash cleanup before any remote or capture exposure. |
| 1.0 | Agreed capability scope, compatibility list, reproducible packaging, security review and supported hardware | [Sixteen release gates](ROAD_TO_1.0.md) plus honest parity inventory; no inference from synthetic CI to physical support. |

### Evidence for A

`tests/apps/panel_review.py` runs via `tests/apps/session.py --panel-count 1` or `2` in the short applications job. Each GTK/SCTK pair uses the same Winit/Xvfb 1280×800×24 host, software GL, two virtual outputs, separate cold processes, the same launcher click, output withdrawal/reappearance and a forced shell restart. The current fixture assigns the panels to the removable connector and checks that no top role is left on the primary during withdrawal. On GTK it additionally checks forward and reverse keyboard traversal against the focused committed layer. PNGs and JSON go to `native-applications-0/panels`. Five-second post-restart shell CPU/PSS/FD observations are **not** whole-session idle, battery, GPU latency or widget-heavy benchmarks. Compare only completed scenarios on one runner. Long-lived services, heavy widget loads, search, overview and physical measurements remain independent gates.

[0.10 installed failure](https://github.com/Hemansh2633B/Auorora/actions/runs/49753562372/job/153277364806): timeout after Escape while waiting for public user-cancel response, not an observed wrong response code. Mapping alone did not establish focused input. The Wayland fixture now waits for a focused descendant in the actual chooser before sending Escape, still requires response 1, no URIs, exactly one terminal response and unregistration. Rust routes plain Escape in the dialog to its cancel response; already-disconnected cancellation receivers never map UI. This is a targeted change, **not proof of the historical root cause**. Keep both four-request, non-FIFO sibling/overflow cycles, frontend authorization and independent document revocation tests. Source X11 alone does not close the installed Wayland gate.

### Recorded comparison (not a release benchmark)

[Short application job](https://github.com/Hemansh2633B/Auorora/actions/runs/49768108199/job/153319628317), `a0a1bae10b586936339fbe9a97fda53718559515`: all four scenarios passed. [Download actual PNGs and JSON](https://github.com/Hemansh2633B/Auorora/actions/runs/49768108199/artifacts/16985020907) in `panels/`. Hosted Ubuntu 24.04 x86_64 VM, kernel `7.0.0-1020-azure`; software GL Winit on Xvfb, GTK Cairo, no physical display. 1280×800 host canvas split into two virtual heads. Each workload clicks the launcher, dismisses by keyboard, withdraws/reannounces the second (unassigned) head and kills/restarts the shell; the observation interval is five seconds after the replacement renders. One observation per setup, not percentiles. PSS is the **shell process only**.

| Shell | Panels on first head | Reserved top / right (logical px) | PSS start → end (KiB) | FDs start → end | CPU ticks over 5 s |
|---|---:|---:|---:|---:|---:|
| SCTK | 1 | 40 / 0 | 32,842 → 32,843 | 13 → 13 | 0 |
| SCTK | 2 | 40 / 80 | 35,849 → 35,681 | 13 → 13 | 0 |
| GTK | 1 | 40 / 0 | 77,731 → 77,738 | 17 → 17 | 0 |
| GTK | 2 | 40 / 100 | 78,893 → 78,899 | 17 → 17 | 0 |

GTK's 80-pixel request expanded to fit its clock control. The test reads the committed work area, not the requested width. Zero tick delta means below the sampling resolution, **not** a claim of zero energy cost. This run predates GTK live edits and the portal Escape change. Hotplugging a populated physical connector, repeated layout-edit latency and sustained paired loads remain unqualified.
