# Aurora 0.10 development qualification

**Draft, not release-qualified.** [PR #17](https://github.com/Hemansh2633B/Auorora/pull/17) develops against merged 0.9 `0ce4d54b6033aa8a107c205d9688822d450ab32c`. The 17 workspace packages and lockfile use `0.10.0-dev.1`; Fedora sorts `0.10.0~dev.1` before the eventual final version. No tag, stable RPM repository or physical compatibility entry is published. The [0.9 ledger](QUALIFICATION_0.9.md) is a different revision.

## What changed and how to reproduce it

| Boundary | Action and observable result | Evidence limit |
|---|---|---|
| Portal | `scripts/test-portal.sh` and `--reference` start a private frontend; join public handle → backend registration → mapped chooser and check independent responses, admission and retirement. Separate grant job tests revocation. | Earlier error and fix analysis in [Portals](PORTALS.md); retain installed Wayland as a separate gate. |
| Providers | `tests/services/hotkey-worker.py` replaces bus owners mid-session. Verify readback on the replacement, no stale notification ID, bounded discovery, no repeated mutation. | Private buses, not brightness hardware. No claim about all failure categories. |
| Seat, displays | Workspace tests cover removing a non-owning gesture device, stale card epoch, disruptive preview and lost restoration owner. Native diagnostic lists routes and pending flips; old held input is discarded on graphics reopen. | No real reset, atomic commit failure, VT or scanout here. |
| Supervision | `bash tests/services/supervisor-cleanup.sh`: clean and unresponsive children terminate, unrelated process survives. Run normal nested supervision separately. | Child ownership, not an application sandbox. |
| Input and shell | `tests/nested/function_row.py`: client-side key delivery, extended F-row and navigation. GTK overview obtains grouped, bounded task metadata; AT-SPI test requires a workspace switch and actual Terminal file creation after Return. | No physical Fn row or spoken Orca evidence. |
| Applications | Files/Terminal/Monitor fixtures exercise real operations. Monitor drops invalid network deltas across topology change/reset. | No general app, X11 or toolkit certification. See [compatibility](COMPATIBILITY_MATRIX.md). |
| Packaging | Fedora build, base, independently installable apps including Settings/config, installed session and real 0.9 upgrade. | No physical login, interrupted transaction or signed stable distribution. |
| Resources and hardware | `tests/apps/measured_run.py`, `scripts/compare-services.sh` and `scripts/hardware-evidence.py` separate reproducible CI workloads from human observations. | Synthetic schema fixtures are not database entries for a real machine. |

## Workflow and job snapshots

For revision `96055c3accd35cf07fc5b6d81f1defd10cfda916`, the following are **observed statuses**, not a pass projected onto later commits. Follow the links for eventual results. Pending downstream Fedora jobs are not qualified by the RPM build.

| Workflow | Job | Status at inspection |
|---|---|---|
| Rust CI | [Rust checks (stable)](https://github.com/Hemansh2633B/Auorora/actions/runs/49751031706/job/153262236301) | IN_PROGRESS · Clippy |
| Native backend | [native](https://github.com/Hemansh2633B/Auorora/actions/runs/49751031716/job/153262236028) | PASS |
| Native application suite | [Wayland suite (1800s)](https://github.com/Hemansh2633B/Auorora/actions/runs/49751031731/job/153262236870) | PENDING |
| Native application suite | [Wayland suite (0s)](https://github.com/Hemansh2633B/Auorora/actions/runs/49751031731/job/153262237267) | PENDING |
| Native application suite | [GTK desktop soak (1800s)](https://github.com/Hemansh2633B/Auorora/actions/runs/49751031731/job/153262237361) | PENDING |
| Desktop services | [document-grant](https://github.com/Hemansh2633B/Auorora/actions/runs/49751031763/job/153262236614) | PASS |
| Desktop services | [laptop-controls](https://github.com/Hemansh2633B/Auorora/actions/runs/49751031763/job/153262236998) | PASS |
| Desktop services | [portal](https://github.com/Hemansh2633B/Auorora/actions/runs/49751031763/job/153262237045) | PASS |
| Fedora package | [rpm](https://github.com/Hemansh2633B/Auorora/actions/runs/49751031619/job/153262236068) | IN_PROGRESS · Build locked offline RPM and inspect payload |

Earlier exact revision evidence:

- `d71b6e45fd0c051a5fc366324a6dbd8c7eb04440`: [reference chooser](https://github.com/Hemansh2633B/Auorora/actions/runs/49750017755/job/153258844809), [hotkey turnover](https://github.com/Hemansh2633B/Auorora/actions/runs/49750017755/job/153258845240), [document grant](https://github.com/Hemansh2633B/Auorora/actions/runs/49750017755/job/153258845638) and [native](https://github.com/Hemansh2633B/Auorora/actions/runs/49750017729/job/153258844462) PASS. The [Rust public frontend step](https://github.com/Hemansh2633B/Auorora/actions/runs/49750017758/job/153258844644) also passed. These results are not a final installed-payload result.
- `c7f74a657d6d73ffb180bc7210b0a242c9d4fefc`: [native](https://github.com/Hemansh2633B/Auorora/actions/runs/49750454784) PASS including graphics reopen code. [Short applications](https://github.com/Hemansh2633B/Auorora/actions/runs/49750454720/job/153260325938) FAIL at AT-SPI `Component.grabFocus` on a mapped overview row. Both long jobs on this revision were cancelled, not passes.
- `e30ac297117f9182e49bd902a33b99a6447c9da5`: overview now navigates with actual seat keys and observes focused rows instead of calling unsupported focus injection. [Rust checks](https://github.com/Hemansh2633B/Auorora/actions/runs/49750596185) passed the focused Wayland function-row step; [desktop services](https://github.com/Hemansh2633B/Auorora/actions/runs/49750596022) PASS; [native](https://github.com/Hemansh2633B/Auorora/actions/runs/49750596153) FAIL at dependency installation (exit 100), not an observed Rust test failure. The later shared Ubuntu archive installer retains failure status and reports bounded error details.

- The [short application job on `e30ac29`](https://github.com/Hemansh2633B/Auorora/actions/runs/49750596074/job/153260786255) subsequently **passed**, including overview activation, PTY input and the HighContrast bottom panel. This closes the focus-injection reproduction on that SHA, not the physical accessibility gate.
- `3e167e89b09306067b54c6f40228478b757410a6`: [desktop services](https://github.com/Hemansh2633B/Auorora/actions/runs/49751340623) PASS. [Native Clippy compilation](https://github.com/Hemansh2633B/Auorora/actions/runs/49751340518/job/153263264459) caught an unintended change to the separate current-workspace switcher while correcting overview row counts. The follow-up restores the switcher's original count and leaves the overview based only on task rows, not header widgets.

## Measurements (not a matched comparison)

From the `c7f74a6` short application job above: Ubuntu 24.04 runner, Winit under 1280×800 Xvfb, software renderer, Cairo GTK, no 1800 s soak. Six Files launches had frame median/p95 **93.49/147.37 ms**, usable median/p95 **139.21/184.89 ms**, PSS median/p95 **24,199/24,356 KiB**, median **15 FDs**. The 13,631,488-byte copy interaction took **60.55 ms**; the 15,000-line PTY **producer** took **98.85 ms** (not a per-line presentation time). Four foreground Monitor CPU intervals had median/p95 **1.0/5.5% of one core**. The separate GTK overview failure invalidates the whole job as a release gate but does not erase its earlier observations. No threshold or battery implication follows from them.

Matched 0.9→0.10 baseline/candidate service soak: **no completed pair reviewed**. Do not subtract numbers from different runners, compare a historical Python reference to a Rust release, or describe a missing result as zero growth. See [performance protocol](PERFORMANCE.md). Installed RPMs, long idle/activity and real devices are separate environments.

## Local and operator gates

- Local: locked manifest metadata (17 members); rustfmt; direct card model tests (6); native-report and hardware-export fixtures (3 each); graceful/escalated/no-collateral cleanup under an 8 s outer deadline. The latter is an assertion, not a shutdown performance target.
- Offline build/check/test/doc for both feature selections could not resolve uncached `gtk4-layer-shell`; Clippy was not installed in the local toolchain. Refer to the hosted jobs instead. No local RPM, public frontend or graphical desktop result is claimed.
- **NOT RUN:** physical startup/pixels, output hotplug and rollback, VT, suspend/wake, held modifiers across revocation, touchpad/firmware combinations, multi-monitor timing, installed real login and manual Orca. Haptics **NOT AVAILABLE** without a genuine tested provider. Do not populate these fields from a mock bus.
- **Next:** first get a green short overview/installed payload and matched baseline/candidate with raw distributions on one exact SHA. Then follow the [single-card Fedora operator procedure](HARDWARE_VALIDATION.md). The [sixteen gates](ROAD_TO_1.0.md) remain the release decision, not a feature-count target.
