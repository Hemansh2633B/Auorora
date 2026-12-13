# Aurora 0.3.3 qualification matrix — development, not release sign-off

Baseline `5e3ffcb` includes `89e1718`. The [last 0.3.2 Rust run](https://github.com/Hemansh2633B/Auorora/actions/runs/48956806613) passed configuration, GUI, nested, supervision and both 300 s process-set tests. The [0.3.2 Fedora run](https://github.com/Hemansh2633B/Auorora/actions/runs/48956806577) passed with Python Settings still installed. Neither qualifies the new RPM transaction. The previously failing independent Wayland client assertion was observed at `f530fbc` ([failure](https://github.com/Hemansh2633B/Auorora/actions/runs/48955172544)); the merged base already isolates native clients from the test X display. The strengthened probe requires the *same* GTK client to complete a Wayland round trip after both restarts.

| Component | Previous → new installed implementation | Exercised at 0.3.2 candidate | Gate beyond that evidence |
|---|---|---|---|
| Settings/profile | Python GTK3 → Rust GTK4; Settings1 Rust → Rust | External AT-SPI edits, stale revisions, restore/locking, two activated logins, interrupted write | Installed app and profile data across RPM upgrade |
| Device controls | Python adapters → Rust GIO + bounded pactl | BlueZ confirmation/rejection and owner loss, login1 cancellation/denial/inhibitor fd, virtual mixer and four-byte provider stream | PowerProfiles and session diagnostics new; no real hardware or polkit-agent certification |
| Clipboard | Rust → Rust | Two programs against an independent owner; opt-in capture, sensitive formats, limits, persistence, external restore | Installed X client/GTK actions |
| Notifications | Rust → Rust | Paired layer-shell toasts, sender-scoped action/close, limits, role teardown | Installed libexec and center lifecycle |
| File chooser | Rust → Rust | Real frontend Open/Save including user confirmation, request Close, restarts, deadlines | No Flatpak-grant or hardware-parent certification |
| Display editor, XWayland | Rust → Rust | Private preview rollback; authenticated X11, bidirectional INCR and crash recovery | Exact installed binaries; physical modes/seat untested |
| Launchers, shell, compositor | Bash + native → Bash + native | Shell restart/cleanup; independent client in nested compositor | Full installed preview with inherited executable-domain restrictions |

**Performance methodology.** `AURORA_COMPARE_DIR=/absolute/path scripts/compare-services.sh` now builds the actual archived 0.3.2 tree and the current tree with the same Cargo toolchain and dev profile. Only the 0.3.2 Settings program is Python. Each variant uses a fresh profile, private buses and 1280×800 Xvfb/llvmpipe. The `desktop-soak` artifact contains two JSON reports: first observed desktop pixels, compositor readiness, per-process initial/after-churn/idle PSS, summed PSS, synthetic login tree PSS (including private bus and clients, excluding measurement driver and host Xvfb), 128 Notify calls, 100 Reads, three copy batches and restarts, two provider restarts and 300 s idle CPU. This is process-cold, not disk-cache-cold. Time to accessible loaded field and mapped chooser are measured separately. Do not substitute these for hardware frame latency or a complete display-manager login.

**0.3.3 progress at `37daa06`** ([Rust job](https://github.com/Hemansh2633B/Auorora/actions/runs/49006915541/job/150736574788)). Build, unit tests, configuration transactions, public chooser, clipboard, notifications, status/mixer, nested XWM/Wayland and launcher gates passed. In the same Ubuntu run, reference GTK3 → candidate GTK4 was **350.8 → 1318.8 ms** from Settings spawn to visible X window and **380.5 → 1416.6 ms** to loaded accessible field. First public OpenFile to mapped chooser: **180.3 → 737.5 ms** (historical Python vs Rust implementations; both 0.3.2 and 0.3.3 ship Rust portal). These are regressions, not an activation speedup. Installed Fedora results are separate. The expanded device test failed on UPower without an exported display battery; the full-login PSS observer also failed reading a protected helper in `/proc`. Follow-up fixes retain root battery information and collect privileged rollup only in the external measurement harness. The failed soak produced no comparable pair.

**Matched 0.3.2 vs 0.3.3 source processes** at `af817b0`: [job](https://github.com/Hemansh2633B/Auorora/actions/runs/49008569516/job/150741929023), [raw JSON pair](https://github.com/Hemansh2633B/Auorora/actions/runs/49008569516/artifacts/16631647899). Both 300 s soaks completed; the *job* failed the separate UPower UI assertion. Eight named process PSS **224310 → 202081 KiB**, idle CPU **0.043 → 0.053%** of one CPU. First shell pixels **195.637 → 195.165 ms**, control ready **100.816 → 100.748 ms**. Read median/p95 **0.581/1.001 → 0.536/2.006 ms**; Notify **0.466/2.535 → 0.418/2.975 ms**. Full private-session tree samples and individual processes are in the artifact, not the eight-process sum. One pair is not a distribution of login times. Separately, `01be28e` [Fedora transactions](https://github.com/Hemansh2633B/Auorora/actions/runs/49008436915/job/150741489191) passed upgrade, payload audit and removal. On reinstall the preview exposed a **missing runtime `libxkbcommon-x11.so.0`** before compositor readiness. The negative absolute-interpreter controls worked; no full Fedora preview pass is implied.

At `98cd2d3`, the [Rust device/session step](https://github.com/Hemansh2633B/Auorora/actions/runs/49010489779/job/150748183484) passed the on-battery → external-power transition and the confirmed-only Session controls. The [installed Fedora step](https://github.com/Hemansh2633B/Auorora/actions/runs/49010489764/job/150748183629) progressed beyond winit and Settings1 activation after the XKB dependency fix, then timed out waiting for the notification owner. Portal fallback activation errors were observed during teardown, not proof of the original cause. Full installed graphical interoperability remains a blocker.

Historical same-host comparison at `89e1718` (all-Python 0.3.1 *service set* versus all-native candidate, not new-vs-0.3.2): eight-process idle PSS 266553 → 200073 KiB; idle CPU 0.037 → 0.057% of one core; Notify median/p95 2.160/10.285 → 0.373/2.710 ms; warm Read median/p95 0.367/1.341 → 0.544/2.531 ms. A lower PSS did not improve every latency.

# 0.3.2 migration evidence (draft)

## What ran

- Merged reference `99de138`: Rust CI, native, desktop services and Fedora passed (Actions runs 48846736064, 48846735978, 48846735974, 48846735114). For earlier nested performance evidence and its hardware limits see [performance](PERFORMANCE.md).
- Five local reference filesystem fault tests passed via `python3 tests/services/profile-faults.py`. These use the reference implementation; they are not Rust parity results.
- Rust CI at `dd776ad` passed the Settings1 comparison and nested smoke steps (run 48951137205). Native compile/test and the separate reference service job passed. This predates the native history and portal candidates.
- `a6c90e8`: Rust unit tests passed, but the docs step failed; no external Rust history parity evidence from that run. `fe15ceb`: portal's GTK title parameter failed native compilation; fixed before `e1ccf83`. Native checks at `e1ccf83` passed (48951800152). The green **Desktop services** job exercises the reference portal, not the Rust chooser.

## How to reproduce the gates

| Scope | Command | Required environment |
|---|---|---|
| Rust validation, profile locks/staging, history format, editor parsing | `cargo test --locked --workspace` | GTK4, Wayland and compositor dev libraries |
| Config activation, stale proposals and recovery, GTK profile editor | `scripts/test-settings.sh` | Private session buses, Xvfb, Python GTK/AT-SPI clients |
| Manual-only clipboard, sensitive hints, size bound, persistence | `scripts/test-history-compat.sh` | Same external GTK owner and AT-SPI actions for both histories |
| Portal selection, cancel, limits, frontend restart and deadline | `scripts/test-portal.sh --reference` then `scripts/test-portal.sh` | Real public xdg-desktop-portal frontend; synthetic local files |
| Integrated clients, X authentication, compositor display rollback | `scripts/test-nested-compositor.sh` with CI environment | Weston/Xvfb/llvmpipe, pinned XWM, GTK/Qt/X11 fixtures |
| Package upgrade | Fedora workflow, actual `99de138` source/locked build | Fedora 44, complete vendored old and new dependency sets |

## Measurements and release blockers

The Settings1 comparison reports first activation plus Read, 100 warm round trips (median/p95), daemon PSS before/after transactions, and 5-second idle process CPU on the same runner. This is a development-build subsystem comparison, not a whole-desktop benchmark. Shared caches and a short idle window affect the result. The historical 0.3.1 300-second nested sample was 251100 KiB summed PSS; **no like-for-like whole-desktop 0.3.2 delta is established**. Re-run both installed builds on the same host/display, renderer, profile, provider fixtures and workloads; collect process and total PSS, idle CPU, first pixels and dialogs, churn and provider restart, and notification and bus round trips. Do not infer an improvement from language choice.

Unqualified: complete native Settings/providers/status, notification migration, GTK4 chooser behavioral parity/document grants, Python-free integrated preview, native seat/hardware, accessibility on a real screen reader. Keep working predecessors installed where parity is missing. PR remains a draft.

### Same-runner Settings1 sample

On run 48951800168 (`e1ccf83`, Ubuntu 24.04 hosted runner), identical isolated profile transactions yielded:

| Backend | Activation + first Read | Warm Read median / p95 (100) | Daemon PSS first / after | 5 s idle CPU |
|---|---:|---:|---:|---:|
| 0.3.1 Python reference | 50.56 ms | 1.77 / 1.85 ms | 12724 / 13139 KiB | 0.00% |
| Rust development build | 5.17 ms | 0.60 / 0.64 ms | 7254 / 7274 KiB | 0.00% |

This measures the config daemon only (not transient validator subprocess peaks). The Rust portal in the same run handled cancellation, frontend Close and concurrency limits but did **not** complete the authorized OpenFile selection in the GTK4 chooser. A green compile does not qualify the portal for RPM cutover. Profile editor native checks passed at `9623fae` (48951947569).

Subsequent gates: `dd776ad` completed Rust CI including nested X11/editor and the 300 s soak. `a6c90e8` passed Fedora upgrade/removal (48951380807). At `b912027` native checks and both external Settings and history comparisons passed (48952248116, 48952248255); the Rust portal passed authorized OpenFile via keyboard but the SaveFile test timed out finding an enabled AT-SPI button. Keep the portal split on the reference backend until the same SaveFile and restart tests pass. Neither of those Fedora/soak results qualifies the later notification or device candidates.

At `ce748eb` Rust CI 48952708945 passed both portal frontend suites (including SaveFile, explicit Close, backend/frontend restarts and test-only short deadline), external history and Settings comparisons, the four-byte status restart oracle and private PipeWire mixer. This justified switching the portal and status payloads; not evidence that all optional packages are Python-free. The nested smoke step on the same commit failed and needs separate diagnosis. `e1ccf83` Fedora install/upgrade/removal and installed config-only empty-PATH activation passed (48951800171).

### Later paired GUI runs (not installed-release benchmarks)

At `f7f89c9`, [Rust checks 48953836842](https://github.com/Hemansh2633B/Auorora/actions/runs/48953836842) passed the isolated configuration and public portal steps. The external clients measured the following single observations on the same runner; these are not percentile estimates. Both candidate UI paths were **slower** on this run.

| Interval | Python reference | Rust candidate (development build) |
|---|---:|---:|
| Spawn Settings to accessible loaded field | 254.7 ms | 1229.8 ms |
| Public OpenFile to mapped chooser, backend already active | 132.7 ms | 554.6 ms |

The same job failed the clipboard restoration check, the native Bluetooth Pair control check, and notification/nested tests (the compositor reported a layer surface requesting zero width without both horizontal anchors). The paired soak did not establish a whole-session result. Do not substitute a daemon-only measurement for it. Fedora package installation/upgrade/removal passed at `2eba31a` ([48953157691](https://github.com/Hemansh2633B/Auorora/actions/runs/48953157691)); that run predates the expanded base-only transaction and payload audit. Settings, Notifications and their shared Python helpers remain transitional RPM payloads.

At `68a0439` ([48954522496](https://github.com/Hemansh2633B/Auorora/actions/runs/48954522496)), both external clipboard restoration tests passed after waiting for the selection owner change, as did the paired portal and configuration steps. The layer-shell trace showed a valid initial size, followed by role destruction, a final `wl_surface.commit`, then surface destruction. This distinguishes an obsolete role validator running during teardown from a client mapping a zero-width toast. The Bluetooth fixture exposed the unpaired device but not a Pair action. Neither failing service was switched in packaging.

At `f530fbc` the paired notification protocol and AT-SPI action step passed on Aurora layer shell ([48955172544](https://github.com/Hemansh2633B/Auorora/actions/runs/48955172544)); the full nested smoke and native device tests did not. Fedora [48954522516](https://github.com/Hemansh2633B/Auorora/actions/runs/48954522516) at `68a0439` passed the expanded base-only transaction, installed split audit, upgrade and removal. This still excludes the transitional Python packages from the interpreter audit.

The 300 s reference and candidate soaks both completed in 48955172544, including notification churn and shell/provider restarts. The `desktop-soak` artifact contains both JSON reports; the candidate/reference numbers have not yet been transcribed. These are sampled source-build processes, not all processes in an installed login. Both notification implementations also completed the full nested scenario’s notification phase; its later failure was the independent native client liveness check after XWM restart. The notification split now selects the Rust binary and adds it to the installed ELF/dependency audit. This does not qualify the Settings split or a release.
