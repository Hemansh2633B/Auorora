# Release readiness

## Current candidate: 1.0.0-rc.1

Qualify a single commit, not a collection of green steps from different builds. Record the commit, workflow run IDs, the Fedora artifact ID and the digest printed by the [RPM manifest verifier](FEDORA_INSTALLATION.md#verify-a-ci-candidate). Install these same bytes for the physical and manual accessibility runs. The upgrade baseline for this series is merged 0.11 (`2a8e0d37`). Required software runs on this commit:

- Rust CI and Native backend, including nested X11 startup correlation, portal responses, player owner turnover and paired service measurements.
- Desktop services: portal, laptop controls (including a packaged VLC player), host document revocation and `flatpak-document` (the sandbox must actually lose read access).
- Native application suite: short graphical interaction and both 1800-second soaks.
- Fedora package: RPM build, clean base/apps, upgrade/removal, and installed graphical user. A historical replay or a source-tree launch is not the installed candidate gate.

Use the [physical worksheet](HARDWARE_VALIDATION.md#08-operator-worksheet-separate-run-per-shell), [manual accessibility procedure](SHELL_ACCESSIBILITY_TESTING.md) and [full release gates](ROAD_TO_1.0.md) for the remaining observations. See [compatibility evidence](COMPATIBILITY_TESTING.md#evidence-boundary) for results that apply only to earlier commits. This checklist is not a sign-off.

### Launcher acceptance before promotion

Run this on the proposed release revision, not on a previous successful build. Record the SHA, package versions (or checkout command), shell, and observed result.

- [ ] In both the default SCTK shell and the GTK shell, press **Super+D**, search for **Aurora Terminal**, press **Enter**, and run `pwd`. A matching row alone does not prove the app can launch.
- [ ] Repeat in a checkout session without a system-installed Aurora Terminal, then on the installed Fedora login session and desktop suite without the checkout on `PATH`.
- [ ] Verify the base-only install does not advertise an uninstalled Terminal. Install just `aurora-desktop-terminal`, reopen the launcher, and repeat the launch check.
- [ ] Verify a user `Hidden=true` override suppresses the packaged entry; perform this check only in a disposable XDG data directory.

**Decision:** retain candidate status until the exact-build software, hardware, and accessibility gates have recorded results. Version consistency and successful documentation checks are not release sign-off.

## Historical Aurora 0.9 checklist

PR merge readiness is not release sign-off. Complete these for the **final proposed release artifact**, not merely for an earlier dev build. Attach evidence before checking a box.

- [ ] Pin final SHA, Cargo version, lockfile, RPM NEVRA, artifact origin and release notes; compare to [changelog](../CHANGELOG.md).
- [ ] Link exact-head Rust CI: both supported feature profiles, formatting, Clippy with warnings denied, tests and rustdoc.
- [ ] Link exact-head native backend and desktop service runs, including no-seat rejection, provider failure/recovery and portal authorization.
- [ ] Link application and shell tests, screenshots and AT-SPI results for the installed revision.
- [ ] Validate RPM spec, payload, desktop entries/icons, single suite transaction, base-only install and independent app install/remove. Verify old→new upgrade preserves synthetic config/data; removal restores chooser state.
- [ ] Exercise real login, shell failure/restart, exit to a working session and VT recovery. Record operator, display manager, kernel and driver.
- [ ] Qualify single-card multi-output hotplug, rollback, suspend/resume and actual readable frames using [hardware validation](HARDWARE_VALIDATION.md).
- [ ] Complete the [laptop worksheet](LAPTOP_FUNCTION_KEYS.md#physical-qualification), including external keyboard reconnect, touchpad and real provider state.
- [ ] Record keyboard-only, large-text, HighContrast and **manual Orca** results, focus restoration and known exceptions.
- [ ] Review authorization boundaries, private clipboard handling, denied operations, sandbox document grant/revocation and unsupported portals.
- [ ] Attach matched idle/activity PSS, CPU, FD counts, latency and cleanup evidence; identify what was not measured.
- [ ] Run docs checker and tests; verify user commands on installed artifacts and reconcile [limitations](KNOWN_LIMITATIONS.md) and [qualification](QUALIFICATION_0.9.md).

## Historical gates and observations

The material below is the earlier 0.3/0.4 checklist, retained as evidence only. Its package, display and release assumptions do not apply to 0.9.


## Additional 0.4 gates

Require independent app RPMs, installed runtime checks, real document mount/grant/revocation, a rendered interaction per app, no orphaned PTY shell, stale-PID rejection, reverse/forward task focus, visual review, and complete [application soak artifacts](APPLICATION_TESTING.md). A green head build by itself does not qualify 0.4.

1. On the candidate SHA, run all four workflows. Record run URLs, distribution/package versions and runner renderer. Require `cargo fmt --all -- --check`, locked workspace check, Clippy all targets `-D warnings`, tests, rustdoc `-D warnings`, both feature sets as in CI. Don't reuse a predecessor's green result as head evidence.
2. On a disposable Linux session run `AURORA_TEST_QT=1 AURORA_TEST_X11=1 scripts/test-nested-compositor.sh` with pinned satellite on PATH. Inspect framebuffer and package artifacts. Require transient focus/restore, both INCR directions, interrupted requestor, surviving Wayland window, preview timeout/editor death and usable input afterwards. Record failures rather than broadening an allowlist.
3. Run the private service fixtures from the services workflow and `scripts/test-settings.sh`; check denial, peer loss, concurrency and stale replies. Manually exercise real sandbox Open/Save and document permissions with an exported parent (deny/cancel, close parent mid-request, verify only selected documents granted). Do not enable capture to pass this gate.
4. `xvfb-run -a /usr/bin/python3 tests/nested/supervisor.py`: require child cleanup after shell crashes and TERM. `AURORA_SOAK_SECONDS=300 AURORA_SOAK_RESULT=/tmp/aurora-soak.json scripts/soak-desktop-integration.sh`; repeat at 1800 seconds before release. Record per-process and sum of PSS, CPU, startup/control and burst latency; distinguish idle from stress and render submit from display latency.
5. In a disposable Fedora 44 container reproduce `.github/workflows/fedora.yml`: build actual predecessor and candidate, install core-only candidate, then actual 0.3.2 base/config/Settings/ui-common, upgrade and add optional packages, verify profile digest after removal, no dangling helpers, no active display-manager entry. A transaction in a container doesn't test live user processes: stop a running preview first and check for children/sockets after uninstall on a spare system.
6. **Manual hardware gate:** from a separate login/VT use `scripts/test-native-session.sh --inventory-json` before a non-root native session. Follow [hardware validation](HARDWARE_VALIDATION.md); record readable presentation/Keep/timeout, hotplug final and secondary output, VT away/back, input remove/return, ten start/stop cycles and resource observations. Record PASS/FAIL/NOT RUN per device/path. Do not promote the staged session entry without this evidence.
7. Run a keyboard-only, high contrast, large text and Orca walkthrough of chooser, Settings and errors. Verify focus return and tab order. Record actual assistive technology and toolkit versions. See [accessibility](ACCESSIBILITY.md) for the shell boundary.

Still gating broader claims: satellite bounded streaming/deadlines, DnD peer loss and FD plateau, real polkit prompts and device turnover, sandbox grants, physical display rollback. Atomic multi-head edits are not implemented. Protected capture is a separate security review, not an undocumented fallback. Link evidence in the PR before promoting the candidate.

8. Require **both** the full installed payload audit and installed-only preview step on the merge candidate. Confirm absolute-interpreter negative controls ran, source paths were absent, settings loaded, device and clipboard clients ran, X11 was authenticated, shell/Settings1 restarted, and the private runtime was removed.

### 0.4 development evidence, not physical sign-off

- [x] [Installed Fedora transaction and interpreter-restricted interactive suite](https://github.com/Hemansh2633B/Auorora/actions/runs/49597562571/job/152731581615); separate [real document grant and revocation](https://github.com/Hemansh2633B/Auorora/actions/runs/49598527169/job/152735075642).
- [x] [Rendered application behavior, repeated launches and 30 minutes of resource samples](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807711); screenshots inspected and [resource tails documented](PERFORMANCE.md).
- [x] [Native build/tests/docs](https://github.com/Hemansh2633B/Auorora/actions/runs/49598527007) and [paired compositor/services regression run](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807642).
- [ ] Profile post-activity visible Monitor CPU on a representative installed system before claiming low power use.
- [ ] Physical DRM/GPU, VT/logind, suspend/resume, input/output and removable-media tests; full assistive-technology review. No change to the staged login entry or a stable-release claim.

## 0.5 development

0.5 gates: [AT-SPI and manual listening worksheet](SHELL_ACCESSIBILITY_TESTING.md); matched Monitor CPU/FD/PSS phases; virtual transaction failure and rollback; installed GTK restart and discovery; [physical recovery](HARDWARE_VALIDATION.md). Native atomic multi-head remains unsupported. Keep the fallback and staged login entry until separately qualified.

For PR #12 record the final SHA and each independent Fedora build/upgrade/installed job in the [qualification ledger](QUALIFICATION_0.5.md). An explicit replay of a historical artifact is not the final candidate's installed job. Require live output-specific panel names, committed work areas, full-resolution host pixels, actual panel/launcher keyboard routing, app survival and clean teardown before marking this draft ready.

## Applying the checklist to 0.10 and 1.0

Use the [sixteen acceptance gates](ROAD_TO_1.0.md) and [0.10 revision ledger](QUALIFICATION_0.10.md) for the current development series. Attach the reviewed hardware record and operator observations, not only a `--diagnose` transcript. Confirm same-host paired service measurements, all three application jobs, and the installed upgrade from the actual 0.9 RPM. Keep the historical checklists above tied to their original revisions.
