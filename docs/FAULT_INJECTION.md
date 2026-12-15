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
