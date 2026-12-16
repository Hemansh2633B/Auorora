# 0.9 development qualification — not signed off

Use [draft PR #14](https://github.com/Hemansh2633B/Auorora/pull/14) for the revision being tested. Pin both git SHA and RPM revision before comparing results. The [audit](USABILITY_AUDIT_0.9.md) describes the merged 0.8 starting point, not a list of 0.9 passes.

| Gate | Evidence / remaining work |
|---|---|
| Local shared metadata | Standalone rustc tests `precedence_and_metadata`, `no_shell_or_unexpanded_codes` passed at the shared-discovery change. Formatting and patch whitespace checked. Not a workspace build. |
| Rust and native CI | Intermediate builds caught a desktop-grid lint, missing GLib API and missing test import. At `1e1e1ef` [native CI](https://github.com/Hemansh2633B/Auorora/actions/runs/49721268380/job/153165159189) passed workspace build/tests, native Clippy, docs and no-seat diagnostics. Later changes require fresh results. Verify final SHA `cargo test --locked --workspace`, Clippy and both feature profiles on CI. |
| Exact installed RPMs | At `fa3f811` the [Fedora run](https://github.com/Hemansh2633B/Auorora/actions/runs/49719969470) passed all four jobs: RPM, base-install, installed and upgrade. At `498924a` the [RPM job failed](https://github.com/Hemansh2633B/Auorora/actions/runs/49721524432/job/153165992579), so the downstream installation jobs did not run. Neither revision qualifies the current candidate. |
| Graphical / accessibility | Not qualified. Run nested real clients and GTK/SCTK restart; capture every output and AT-SPI trees, high contrast/large text, keyboard task restoration and context menus. A virtual capture is not a scanout. |
| Performance / long tests | No matched 0.9 vs 0.8 result recorded. Repeat the same nested and installed workload, resolution, sample interval and foreground task; record CPU/PSS/FD slopes, launch latency, shell replacement and output reconnect. |
| Native/GDM/physical/manual Orca | NOT RUN. No `/dev/dri` or `/dev/input` in the agent; no observed physical gestures, backlight, multi-output pixels or spoken navigation. Haptics NOT AVAILABLE. |

For the implementation merge `a170ba6`, check the [native workspace run](https://github.com/Hemansh2633B/Auorora/actions/runs/49722217159) and [Fedora run](https://github.com/Hemansh2633B/Auorora/actions/runs/49722217146) directly. Results apply to the revision shown on each run.

Baseline installed evidence: [0.8 Fedora two-output top and large/contrast bottom](https://github.com/Hemansh2633B/Auorora/pull/13#issuecomment-7753700730). These numbers must not be reused as 0.9 results. Keep SCTK default and experimental login optional until the installed and manual gates are satisfied.

Laptop/Fn acceptance requires the [physical worksheet](LAPTOP_FUNCTION_KEYS.md#physical-qualification) on a native seat. No physical PASS is recorded. `tests/nested/function_row.py` targets real wl_keyboard forwarding on two synthetic layouts; `tests/services/hotkey-worker.py` exercises private providers. Neither qualifies firmware or final RPMs.
