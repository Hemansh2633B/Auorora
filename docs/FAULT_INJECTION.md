# Fault tests and evidence scope

| Run | Injected condition | Oracle |
|---|---|---|
| `python3 tests/services/profile-faults.py` | file fsync / final rename failure, independent writer holding a lock, expanded migration exceeding the cap, unsafe modes/nonregular files | old bytes remain, temporary file removed, stale revision rejected; no GTK required. Doesn't simulate power loss after directory fsync. |
| `cargo test --locked -p aurora-compositor` | in-process Wayland display, bad proposals, stale inventory/confirmation, deadline forced into the past | state remains or is restored; Keep requires a presentation; no DRM device opened. |
| `scripts/test-nested-compositor.sh` | SIGKILL the actual editor during a second scale preview | another client's wl_output returns to scale 1 before the fallback timeout. X11 fixture separately kills only the private X server. |
| `scripts/test-portal.sh` | exceed concurrent dialogs, unsupported choices, cancel individual requests; terminate test-owned frontend then backend with open choosers | count visible GTK windows, make and close another public request. Test only on its disposable displays/buses. |
| `tests/services/system-pages.py` (Xvfb + dbus-run-session, dbusmock system bus) | deny and deliberately withhold a reply, release/reacquire the same name on the same connection, close page with call pending | bounded GIO timeout, error shown, no callback into the new page generation. |
| `scripts/soak-desktop-integration.sh` | bounded Notify burst then idle with settings, history and chooser backend alive | real request round trips, process PSS/CPU and liveness after idle. |

The native build job tests acquisition refusal. It does not inject GPU resets or prove a physical modeset, suspend or lid switch. No intentional fault is applied to a personal system service or real monitor in CI.

The public FileChooser fixture also opens two requests with the same handle token, closes an independent client connection mid-dialog and shortens only the separately started backend's timer to check expiration (response code 1, no URI). The production entry point always uses 300 seconds. `profile-faults.py` exits a child immediately before final rename, verifies old profile/backup and exercises recovery with a second writer.

Selection churn exposed an intermittent missing offer with Settings/history and the burst running: [2428c3c soak](https://github.com/Hemansh2633B/Auorora/actions/runs/48828148702). The standalone nested clipboard suite passed on the same build. The soak now separates its fixture windows onto workspace 2 and waits for actual text formats, not just XDG activation. Failure diagnostics count protocol events on the two synthetic clients only. To investigate the original overlap, run the soak on `2428c3c`; do not weaken focus/serial checks or retry a failed paste until it passes.

## 0.5 development

0.5: `display_plan::tests` checks complete two/three/eight-connector plans and rejects one bad row. The compositor test `two_head_preview_is_all_or_nothing` uses an in-memory Wayland server to check both targets, stale generation, prior scales, primary and identity restoration. `repeated_device_and_seat_lifetimes` checks 128 simulated cycles. These are not kernel atomic commits or physical device removals.

`disable_restore_and_hotplug_allocate_new_instances` repeatedly disables the second head, loses seat focus during preview and checks fresh identities after restoration. `native_batch_fails_before_recreation_and_restoration_is_verified` uses a test inventory, checks that a native batch never asks for graphics recreation, then distinguishes an unavailable head from failure to restore a still-connected one. The flip deadline used by the native loop is driven by explicit instants in `flip_backpressure`. A driver rejecting a test-only ioctl, an actual EGL/GBM allocation failure and a failed hardware restore remain unmeasured; the simulated tests do not synthesize success for unsupported kernel operations.

`broken_virtual_restore_never_acknowledges_success` injects an invalid saved scale after a valid preview. Revert must report failure and stop instead of publishing a false success. The native `presentation_errors_revert_before_retry_and_fail_closed_on_restore` unit drives the same recovery decision used by DRM events, frame completion, GBM/render errors and flip timeouts. Preview failures must request rollback; a failed restored presentation is fatal. Outside preview there is one renderer rebuild budget. This exercises policy with injected errors, **not** a kernel rejecting an ioctl.

## 0.8 seams

`cargo test --locked -p aurora-core card::tests` drives the routing budget, invalid handles, conflicts, partial slot allocation, identical property rows on test and apply, test/commit rejection, acquisition invalidation, all-disabled and duplicate/stale/missing completion cases. `cargo test --locked -p aurora-compositor --features native` also checks staging vs published state, invalid confirmation, restoration policy and sleep-clock discontinuities. These are ordinary tests with fake allocation/issue functions or an in-memory Wayland display. They do **not** inject a failed kernel RMFB or simulate a successful driver reset. See [0.8 qualification](QUALIFICATION_0.8.md).

The native card tests also use a property sink with one required plane property withheld at a time (including 16.16 source vs integer destination dimensions) and a failing retirement callback. Failed release latches a device fault; a revoked or potentially scanned slot must not issue RMFB. Both allocated slots must bind and render before modeset testing; GPU sync uses a bounded fence wait. These tests do not deliberately revoke a real display.
