# Hardware validation record

**0.2 beta: one user-reported successful Fedora native session**, AMD `amdgpu` on a laptop with built-in eDP at advertised 1366×768. No individual VT/suspend/hotplug check, exact commit, log bundle or performance result was supplied. **No driver qualification and no 0.3 hardware validation claimed.** CI runs nested X11 on Xvfb/llvmpipe and compiles the native path; it does not open physical displays. The development sandbox has no `/dev/dri` or `/dev/input`. Do not mark the physical tier complete from a build, socket, `wl_output` advertisement or a passing unit test.

## Opt in on a disposable test login

1. Prepare Fedora with a supported-by-Mesa kernel driver and libseat provider. Have another VT or recovery login available. Record Fedora/kernel/Mesa versions, GPU vendor/class and kernel driver, libseat provider, connector class, advertised modes, actual selected mode/refresh/scale/transform and input-device classes. Do not publish device serial numbers or key input traces.
2. From the local VT as the logged-in user run `cargo run --locked -p aurora-compositor -- --backend drm --diagnose`. Resolve missing prerequisites first. Run `scripts/test-native-session.sh --take-seat [config.toml]` only when ready to modeset. Without opt-in the script refuses to start. It records inventory and logs in a new private evidence directory and prints the path. For two monitors, configure different resolutions or integer scales and record both.
3. Verify **visible pixels** on each physical monitor: background, panel, readable clock, active workspace and cursor. Launch two ordinary Wayland apps from the actual desktop launcher, focus both, type in the configured XKB layout, test key repeat, relative motion, wheel/touchpad axes/buttons, move/resize, popup grabs, maximize/fullscreen, application transfer and restoration. Record an external photograph/independent capture if appropriate. A page flip by itself proves none of these visual/input checks.
4. Kill only the shell process. Verify existing apps survive, panels return once per connector, work areas and keyboard focus recover. Unplug/replug a keyboard while a modifier is held; repeat with a pointer during a drag. Confirm no stuck buttons, duplicate events or lingering grabs.
5. Disconnect the focused monitor, reconnect it, then test losing all monitors and restoring one. Check stable ownership of surviving windows, correct fallback, `wl_output` enter/leave, new layer surfaces, placement, no old pixels on the wrong output. Repeat several times; inspect frame, client and surface counts.
6. Switch away to another VT using the system session manager. Confirm no flips/input delivery while inactive, switch back and check redraw, shell/app contents, keyboard, pointer and monitor modes. Separately suspend/resume using normal system controls. Document failures independently; neither is demonstrated by CI.
7. Leave the scene still for at least 5 minutes; note start/end timestamps in the sample log. `resources.log` samples compositor/shell PSS and process CPU (100% = one core) every 5 s. Sum PSS for the same sample interval. Record renderer/GPU, output and surface count, submit-duration samples and DRM sequence/interval data. When KMS supplies monotonic timestamps, `kernel_flip_interval_us` and `sequence_delta` track completed presentations on each CRTC. Separate idle gaps and event-dispatch latency from monitor refresh. Do not compare these as equivalent to hosted software EGL timings.
8. Test SIGINT, SIGTERM, early startup failure, disabled output and a deliberately unavailable configured mode. Confirm supervisor exit code, released seat, restored original desktop/VT, no owned socket/child/fd leaks. Test acquisition denied without changing permissions. Stop if restore fails. Keep results per scenario as **passed / failed / not run**, with the commit and log excerpts; repeat on additional drivers before broad support claims.

Unvalidated failure paths include actual seat-daemon termination, revoked hardware fds, GPU resets, allocation/modifier failures, suspend/resume and hotplug under scanout. The tests in `aurora-core` exercise selection, state and ordering, not libseat, kernel ioctls or libinput hardware behavior. A failed modeset/restore needs its own incident record, not a checked release gate.

0.3.1 evidence: `scripts/test-native-session.sh --inventory-json` performs read-only inventory and reports NOT RUN for all physical checks. `--take-seat` additionally produces `report.json` with kernel, distribution, GPU class/driver (not serial), available modes, connected/output and input counts, requested seat backend (auto is not proof of logind), startup readiness, observed physical modes, bounded flip-interval samples, resources file and supervisor exit. Visual/input/resume checks remain NOT RUN until exercised and recorded by the operator. Keep the raw directory private; share the reviewed JSON rather than input traces. A successful exit alone is not a hardware pass.

## 0.5 evidence additions

The opt-in script now records a pre-test inventory and a post-session report. Keep the commit, kernel, distribution, driver class, actual libseat provider (mark unknown if automatic), observed timing/scale/transform, and aggregate input add/remove counts. Mode dimensions from KMS are not the same as a person's observation of legible output. Do not attach EDID blobs, serial numbers, raw input events or personal app data.

In addition to steps 1–8, explicitly test a failed configuration with a recovery login available: record the known-good modes; stage a conflicting proposal and verify the active display does not change; preview a supported change and kill the editor without Keep; verify the surviving outputs, focus and app identities. Repeat startup and clean shutdown three times, comparing private runtime sockets, helper processes and FDs after each cycle. Mark unsupported atomic batches **NOT AVAILABLE**, not passed modesets. Record **PASS / FAIL / NOT RUN / NOT AVAILABLE** for each test. In the agent environment there is no accessible card/input device; physical tests are NOT RUN.

To add operator results without re-probing a different machine, write a small JSON object with `checks` (test name → outcome), optional `visible_dimensions` (observed enabled connector → `[width,height]`) and optional `seat_provider` (`logind`, `seatd`, `builtin`, `unknown`). Run `python3 scripts/native-report.py --annotate report.json observations.json > reviewed.json`. The result preserves automatic checks and separates manual observations; it rejects arbitrary text, unknown connectors and attempts to override automatic startup/shutdown. Never infer visible dimensions from the requested mode. Leave unobserved fields empty.

The [0.5 qualification ledger](QUALIFICATION_0.5.md) distinguishes submissions to a Winit host, model-tested flip/restore policy, and physical outcomes. All physical 0.5 rows remain NOT RUN; never use an Xvfb image as the “after resume” observation.

## 0.8 operator worksheet (separate run per shell)

Use a disposable active local VT with another recovery login. Install the exact candidate RPMs, check out their source revision for the harness, then:

```sh
scripts/test-native-session.sh --inventory-json > inventory.json
AURORA_GTK_SHELL=0 scripts/test-native-session.sh --installed --take-seat /absolute/path/to/test.toml
AURORA_GTK_SHELL=1 scripts/test-native-session.sh --installed --take-seat /absolute/path/to/test.toml
python3 scripts/native-report.py --annotate /private/evidence/report.json observations.json > reviewed.json
```

`--installed` checks the package owner and embedded build revision before starting `/usr/bin/aurora-native-session`; no Cargo fallback. The inventory and annotation tools run outside the installed session. The default source harness can gather optional five-second PSS/CPU/FD samples; missing samples in installed mode are **NOT AVAILABLE**, not zeros. Preserve the raw directory privately; do not share private contents, EDID serials or keyboard events. Use `PASS`, `FAIL`, `PARTIAL`, `NOT RUN`, `NOT AVAILABLE` per scenario.

| Scenario | Required observation (not just successful command) | Agent physical result |
|---|---|---|
| 1/2 monitors; mixed resolution/refresh/scale/transform | independent visible mode and orientation on each monitor, panels, pointer crossing and window focus | NOT RUN |
| Reorder, move primary, disable/re-enable; Keep and timed rollback | verify every head, workspace, focus and exclusive area; no stale panel on the old instance | NOT RUN |
| Invalid mode; editor death while previewing; hot-unplug during restore | original layout stays visible on rejection; distinguish restored surviving heads from unavailable heads | NOT RUN |
| Remove focused output, remove all, reconnect in reverse order | no crash/reused global, existing apps survive, layers migrate/recreate and input reaches them | NOT RUN |
| Keyboard, pointer and touchpad turnover during modifier/drag/popup | repeat press/unplug/release cycles, verify no synthetic drop or stuck grab | NOT RUN |
| VT switch and actual suspend (separate tests) | no inactive input/flips; verify first fresh scene and typed input after each return | NOT RUN |
| GTK and SCTK restart; top/bottom panel keyboard and contrast | two independent visible panels, workspace reserved area, correct focus after restart, unrelated apps survive | NOT RUN |
| Orca with enlarged text | announcements and actual keyboard traversal per [worksheet](SHELL_ACCESSIBILITY_TESTING.md) | NOT RUN |
| Repeated shutdown / start | no owned child/socket/FD accumulation; prior VT usable | NOT RUN |

## Publish a 0.10 compatibility record

On a **disposable local session**, keep a fallback VT/login available. Build/install the exact revision first. Follow the opt-in `--installed --take-seat` procedure above. Do not test an unattended suspend or revoke another user's devices. Inspect the generated private report; annotate only what you observed, including the [function-row worksheet](LAPTOP_FUNCTION_KEYS.md#physical-qualification). Record PASS, FAIL, PARTIAL, NOT AVAILABLE (actually checked and absent), or NOT RUN. Native startup and shutdown remain automatic results; do not edit them in the observation file.

Use `scripts/native-report.py --annotate` as above to produce `reviewed.json`. Create `metadata.json` with the exact keys shown below. Replace placeholders with observed facts, or `unknown` for an unknown string. Do not include personal names, serials, EDID, keyboard traces, usernames or command lines. There is no automatic upload.

```json
{"package_version":"<installed NEVRA>","test_date":"YYYY-MM-DD","gpu_vendor_class":"<vendor and GPU class>","driver":"<driver>","input_classes":["keyboard","touchpad"],"keyboard_layout":"<layout>","power_provider":"<provider>","audio_provider":"<provider>","operator_notes":"<brief expected versus observed behavior without identifiers>"}
```

```sh
python3 scripts/hardware-evidence.py reviewed.json metadata.json > compatibility.json
```

The [schema](evidence/compatibility/aurora-hardware-schema.json) fixes field names, outcome vocabulary and dimensions. The exporter checks the reviewed report's shape and separates software startup from manually observed hardware. Its digest identifies the private source artifact; review/redact before sharing. Validation **cannot certify that a human performed a test**. Keep unobserved fields NOT RUN. The validator tests contain synthetic data, not supported hardware entries.
