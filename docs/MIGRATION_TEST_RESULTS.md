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
