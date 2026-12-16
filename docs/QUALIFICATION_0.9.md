# 0.9 development qualification — not signed off

Use [draft PR #14](https://github.com/Hemansh2633B/Auorora/pull/14) for the revision being tested. Pin both git SHA and RPM revision before comparing results. The [audit](USABILITY_AUDIT_0.9.md) describes the merged 0.8 starting point, not a list of 0.9 passes.

| Gate | Evidence / remaining work |
|---|---|
| Local shared metadata | Standalone rustc tests `precedence_and_metadata`, `no_shell_or_unexpanded_codes` passed at the shared-discovery change. Formatting and patch whitespace checked. Not a workspace build. |
| Rust and native CI | Intermediate builds caught a desktop-grid lint, missing GLib API and missing test import. At `76aa560` [native CI](https://github.com/Hemansh2633B/Auorora/actions/runs/49720882664/job/153163877338) passed workspace build/tests, native Clippy, docs and no-seat diagnostics. Later changes require fresh results. Verify final SHA `cargo test --locked --workspace`, Clippy and both feature profiles on CI. |
| Exact installed RPMs | Not qualified. Build once, install base, independent apps and suite in clean Fedora; upgrade merged 0.8 with config/data checksums; remove session entry and verify non-Aurora logins remain. |
| Graphical / accessibility | Not qualified. Run nested real clients and GTK/SCTK restart; capture every output and AT-SPI trees, high contrast/large text, keyboard task restoration and context menus. A virtual capture is not a scanout. |
| Performance / long tests | No matched 0.9 vs 0.8 result recorded. Repeat the same nested and installed workload, resolution, sample interval and foreground task; record CPU/PSS/FD slopes, launch latency, shell replacement and output reconnect. |
| Native/GDM/physical/manual Orca | NOT RUN. No `/dev/dri` or `/dev/input` in the agent; no observed physical gestures, backlight, multi-output pixels or spoken navigation. Haptics NOT AVAILABLE. |

Baseline installed evidence: [0.8 Fedora two-output top and large/contrast bottom](https://github.com/Hemansh2633B/Auorora/pull/13#issuecomment-7753700730). These numbers must not be reused as 0.9 results. Keep SCTK default and experimental login optional until the installed and manual gates are satisfied.
