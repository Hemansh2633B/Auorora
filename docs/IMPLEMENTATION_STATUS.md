# Aurora implementation status — 0.11.0-dev.1

This page separates code that exists from automated and physical/manual evidence. Its historical sections remain tied to their original revisions. The 0.11 panel host is under development: [panel system](PANEL_SYSTEM.md), [implementation boundaries](PLASMA_PARITY_ARCHITECTURE.md), and [open parity contracts](PLASMA_FEATURE_PARITY.md).

Implementation means code exists; the verification column describes its **oracle**, not a standing PASS. Consult the [pinned job results](QUALIFICATION_0.9.md) before reporting a tested revision.

| Component | Implementation | Automated verification | Physical/manual qualification | Remaining work |
|---|---|---|---|---|
| Compositor / Winit | Implemented: focus, mapped clients, tiling, minimize/restore and virtual outputs | Real clients, host pixels and workspace transitions | Not native scanout | Broader toolkit and interaction coverage |
| DRM/KMS | Experimental: single card owns atomic generation and flip barrier | Native build, synthetic submission/rollback and no-seat paths | NOT RUN on a physical card | Driver and resume matrix |
| SCTK / GTK shell | Default SCTK panel/launcher; optional GTK widgets, file desktop and task chooser | Per-output pixels, GTK actions, focus and restart | Manual Orca NOT RUN | Grouped taskbar, overview, more accessibility evidence |
| Files / Terminal / System Monitor | Implemented GTK4 clients with bounded file transfers, VTE PTYs and process sampling | Installed actions, rendered workloads and resource samples | Physical usability NOT RUN | Compatibility and sustained real workloads |
| Settings / Welcome / config | Revision-checked profile edits, provider pages, first-run guide | Config faults, service replacement, installed payload | Real first login NOT RUN | Display-manager and authorization-agent review |
| Display editor | Experimental complete-layout proposal/Keep/Revert | Virtual outputs and synthetic card events | Real rollback NOT RUN | Test hotplug under load |
| Keyboard / touchpad | F-key forwarding, configured shortcuts, focused recorder, native libinput modes | Two keymaps, seat transitions, provider mocks and readback | Laptop worksheet NOT RUN | Firmware/device matrix; haptics NOT AVAILABLE |
| Notifications / clipboard / portals | Notification service and center, explicit history, limited FileChooser/Settings backend | Private bus, cancellation, owner loss, document grant and selection tests | Real sandbox and assistive-technology review incomplete | No capture or remote-desktop portal |
| Fedora login / suite | Optional package splits; base install not default login | RPM build, installed preview, upgrade and removal fixtures | GDM/VT recovery NOT RUN | Qualify supported hardware |

## 0.10 reliability slices

The new GTK overview is backed by mapped compositor tasks, not a GTK window model. Portal tests join public handle, backend registration and visible chooser; notification IDs no longer cross daemon owners. KMS diagnostics and supervisor/gesture regressions are software evidence only. See [candidate-specific results](QUALIFICATION_0.10.md). The 0.9 table above is the integration baseline; no row establishes physical 0.10 qualification.

## Historical records

The following observations belong to their original milestones, not to the 0.9 merge.

## 0.4 candidate

Files, VTE Terminal, Linux System Monitor, private task summaries and live session diagnostics are implemented. [Application acceptance](APPLICATION_TESTING.md) tracks what was exercised. The [first suite native build and tests](https://github.com/Hemansh2633B/Auorora/actions/runs/49589492894) do not prove installed graphical parity or physical DRM.

0.3.3 installs native Settings and removes transitional first-party Python from the package manifests. Installation, behavior, measurement, and physical qualification are separate gates: [migration evidence and remaining gates](MIGRATION_TEST_RESULTS.md).


## 0.3.1 reliability work

The [reliability audit](RELIABILITY_AUDIT.md) records what changed from main; the [compatibility matrix](COMPATIBILITY_MATRIX.md) separates exercised toolkit and service paths from untested ones. Use the [release checklist](RELEASE_CHECKLIST.md) before promoting this development build. Winit remains the default; physical display recovery and sandbox document grants are not qualified.

## 0.3 desktop integration · development branch

Base: merged [PR #6](https://github.com/Hemansh2633B/Auorora/pull/6) at `9d4c52c`; [independent beta rerun, attempt 2](https://github.com/Hemansh2633B/Auorora/actions/runs/48785493624/attempts/2). Baseline two-output Winit preview: 133,367 + 10,381 = 143,748 KiB PSS, 125 s idle 0.05%/0.01% CPU and two submissions, not a native measure. Native and Fedora jobs on this main commit also passed. Reviewed v0.7.0 Anvil, XWM, seat selection delegates and system RPM dependencies; the sandbox has no live system bus, graphical session or Fedora devices.

Development evidence: [GTK3/4 Wayland clipboard and primary](https://github.com/Hemansh2633B/Auorora/actions/runs/48806790809); [real portal frontend + synthetic provider lifecycles + virtual PipeWire mixer](https://github.com/Hemansh2633B/Auorora/actions/runs/48809375166); [X11 translation, real-client regression and desktop soak](https://github.com/Hemansh2633B/Auorora/actions/runs/48810021764); [Fedora build/install/remove with optional services](https://github.com/Hemansh2633B/Auorora/actions/runs/48809375118). These are revision-specific, not blanket support claims. See PR #7 for current checks.

The serial-checked nested suite on [`946bf28`](https://github.com/Hemansh2633B/Auorora/actions/runs/48811998366) also covers a negotiated GTK pointer drop, Escape cancellation, and compositor-timed rollback observed by a separate `wl_output` client. Its [Fedora package build/install/remove](https://github.com/Hemansh2633B/Auorora/actions/runs/48812006374) passed. [Private history suite](https://github.com/Hemansh2633B/Auorora/actions/runs/48813026647) on `e0edbf6` exercises sensitive MIME exclusion, byte/count caps, deduplication, opt-in persistence and erasure.

Open gates: mediated screenshots and revocable screencasts; real GTK portal parent association and sandbox grants; X11 large selections and transient/HiDPI coverage; physical monitor reconfiguration/rollback, audio hotplug, pairing and privilege-denial testing. The beta single-laptop user report is not hardware qualification for 0.3.


## Native milestone · 0.2.0-beta development

| Validation tier | Evidence / boundary |
|---|---|
| Merged alpha baseline | `d8264fa`: [main CI](https://github.com/Hemansh2633B/Auorora/actions/runs/48779045559), [independent rerun](https://github.com/Hemansh2633B/Auorora/actions/runs/48780146453) with Weston, layer-shell, shell restart, framebuffer and 125-second idle gates |
| Winit regression | [Nested suite](https://github.com/Hemansh2633B/Auorora/actions/runs/48781867450), independent of native feature libraries |
| Native compilation and device-independent tests | [Native CI](https://github.com/Hemansh2633B/Auorora/actions/runs/48782135008) links the DRM/GBM/EGL, libseat, udev and libinput implementation; tests policy, bounds, diagnostics and safe rejection. It does not present to a monitor. |
| Fedora packaging | [Fedora 44 RPM build](https://github.com/Hemansh2633B/Auorora/actions/runs/48781473783); session entry staged, not installed into the display manager |
| Physical Fedora session / supported drivers | **Not validated / none qualified.** Missing DRM, input and active physical seat in the sandbox. Follow [Hardware validation](HARDWARE_VALIDATION.md). |

The native implementation includes seat activation/revocation, connector matching, output-local GBM rendering, flip-gated scheduling, libinput seat aggregation and a separate shell supervisor. These are implementation claims, not physical release sign-off. No XWayland runtime, hardware soak or native performance numbers. See [Native backend](NATIVE_BACKEND.md) and [compatibility investigation](XWAYLAND.md).


## Nested desktop preview · 0.1.0-alpha

The three-process-role preview (compositor, shell, ordinary clients) passed the [native-client and framebuffer suite](https://github.com/Hemansh2633B/Auorora/actions/runs/48773730006) at `2dac23f`. Evidence includes two independent work areas, output enter/leave, layer popup and remap, workspace switching, actual desktop-entry activation and shell restart. See [performance](PERFORMANCE.md) for sample conditions. Not a physical-output or login-manager milestone.

The [extended run at `e338c64`](https://github.com/Hemansh2633B/Auorora/actions/runs/48774934374) additionally verified maximize/fullscreen transfer and restore, two scale-two outputs stacked vertically after reconnect, the public supervisor's private socket selection/teardown and a 125-second idle interval. `nested-framebuffer` on that run contains `two-outputs.png` and `launcher.png`. Raw measurements and baseline comparison are in [Performance](PERFORMANCE.md).

## Historical milestone: Aurora 0.0.4

**Verified 2026-12-11:** [PR CI run 48769902489](https://github.com/Hemansh2633B/Auorora/actions/runs/48769902489) passed at implementation revision `d89124f`: formatting, Clippy, workspace check, unit tests, rustdoc, two rounds of floating/popup regressions and a ten-client workspace scenario with host framebuffer checks. Tests ran on Ubuntu 24.04 with Xvfb and Mesa llvmpipe.

The nested compositor now manages nine numbered workspaces with independent floating, master-stack or monocle layouts. Keyboard actions switch, send/follow, navigate, reorder and toggle modes. Layout cells, client configure sizes and committed content dimensions are distinct; tile cropping uses the same bounds for rendering and input. See [Window management](WINDOW_MANAGEMENT.md) and [Performance](PERFORMANCE.md).

## Historical milestone: Aurora 0.0.3

**Verified 2026-12-11:** [PR check 48766855058](https://github.com/Hemansh2633B/Auorora/actions/runs/48766855058) passed formatting, Clippy with warnings denied, all-targets check, unit tests, rustdoc and two full nested runtime rounds for `6cc3672`. This was a software-rendered Ubuntu runner, not the development sandbox.

Aurora remains a single-output, nested Smithay 0.7.0 compositor. No desktop shell or direct DRM backend has been added.

- XDG popups belong to a managed root, not the floating window list. The same transient tree is used for drawing, frame callback delivery and hit testing. Positioners, nested grabs, reposition tokens, outside-click dismissal and parent teardown are implemented.
- Super+left moves and Super+right resizes from a press snapshot. Client move/resize requests require the correct seat and an active implicit click grab on that toplevel's surface tree. Resize configures are coalesced to the frame loop; committed content sets the visible extent.
- Fullscreen and maximized are distinct requested and committed flags. They currently have the same target size because there is one output and no reserved panel area. Leaving fullscreen need not unmaximize. The original floating geometry survives both modes.
- Validation covers native clients and Xvfb framebuffer pixels, not just protocol roundtrips. See [test instructions and evidence](COMPOSITOR_TESTING.md), [compatibility](COMPATIBILITY.md) and [measured costs](PERFORMANCE.md). The 30-minute soak and hardware matrix remain outstanding.

## Historical milestone: Aurora 0.0.2

**Verified 2026-12-11:** [GitHub Actions run 48763086424](https://github.com/Hemansh2633B/Auorora/actions/runs/48763086424) passed formatting, Clippy, all-targets check, unit tests, docs and the nested runtime test on Ubuntu 24.04. Runtime evidence is from the Actions runner, not a graphical login on the development sandbox.

## What changed

The nested compositor now adapts XDG role events to `aurora-core` rather than deriving placement or focus from the order of Smithay's role list. `WindowId` survives unmap/remap. All registered roles count against `max_windows`; a rejected role gets a close request and never enters the scene. The single-output renderer and the pointer use the same front-to-back mapped stack.

| Event | Policy effect |
|---|---|
| `get_toplevel` | Register as Created, with an initial floating rectangle; no focus or buffer required. |
| Initial empty surface commit | Send initial size and remember the configure serial. |
| Acknowledge initial configure | Configured, still invisible. |
| Commit first buffer | Mapped; use actual logical root surface size. Raise, activate, focus. |
| Commit replacement buffer | Update size without stealing focus. |
| Click a mapped surface | Raise its toplevel. Update keyboard focus and activation; don't reconfigure unchanged focus. |
| Commit null buffer | Unmapped. Remove from scene and hit testing, focus the next visible window. A new empty commit/configure/ack cycle is required before remapping. |
| Destroy role or root surface, including disconnect | Remove the record, not just its contents. Subsequent registration gets a fresh ID. |

Pointer targeting uses Smithay 0.7.0's `desktop` surface-tree helpers (including subsurface offsets and committed input regions). Keyboard, motion, button and focus events use Smithay's shared serial counter. Ctrl+Q intercepts both halves of the key and requests close; the client still owns destruction. Rendering remains full-output damage, at most 60 frames/s. Frame callbacks for scene elements follow successful GLES submission, and events are flushed even if no new client request arrives.

## Reproduce the runtime checks

On Ubuntu 24.04 install stable Rust and the native packages in [CI](../.github/workflows/ci.yml), including `libxkbcommon-x11-0` (loaded dynamically), Mesa software EGL, `xvfb`, `xauth`, `xdotool`, `weston`, `wayland-protocols` and `python3-pil`. Run from a normal user account; no GPU, host session or Weston server required:

```sh
PYTHON=/usr/bin/python3 scripts/test-nested-compositor.sh
```

Xvfb is **Aurora's host**, not the client protocol. The script creates a private mode-0700 runtime directory, unsets the parent Wayland connection, starts Winit on a private X display and passes Aurora's discovered socket to native Wayland clients. The small C probe uses libwayland-client and protocol headers generated from the installed stable XDG XML. It paints asymmetric pink/green SHM bands and waits for a frame callback. The Python driver separately reads RGB pixels from the **host framebuffer**; a successful commit or frame callback alone does not prove a visible frame.

The scenario exercises a larger replacement buffer, null-buffer unmap, reconfigure/remap, two concurrent connections, loss of the top role, reconnection, clean protocol destruction, SIGINT, socket/lock removal and a fresh launch in the same directory. `weston-image` opens a generated PNG and `weston-simple-shm` continuously submits buffers. Host mouse and keyboard input is injected via X11; these clients talk only to Aurora. Timeouts fail the check. Logs are captured per process and failure tails are printed before temporary resources are removed.

### What a pass establishes

- **Protocol:** discover globals, create the role, acknowledge configure, attach and resize real SHM buffers, receive submitted-frame callbacks, respond to activation changes and close requests. The two-slot run proves a disconnected client's slot can be reused.
- **Pixels:** sample both bands to catch vertical inversion, sample the newly exposed width on resize, verify erasure on unmap/destruction, and verify overlapping content changes when a click raises the lower window. This checks final X11 host pixels, not a renderer mock.
- **Input:** the probe sees local `(13, 13)` at output `(45, 45)`, button press/release, keyboard enter, forwarded `A` press/release, and an XDG close without leaked `Q` events. Xvfb has no window manager, so the test explicitly focuses the host window before injecting input.
- **Teardown:** clean role destruction on a live connection, abrupt ordinary-client exits, compositor exit status, absence of both socket and lock **before** deleting the runtime directory, then another successful map/frame/shutdown in that same directory.

Relevant pinned upstream implementation: [XDG role/ack and unmap semantics](https://github.com/Smithay/smithay/blob/v0.7.0/src/wayland/shell/xdg/mod.rs), [surface-tree utilities](https://github.com/Smithay/smithay/blob/v0.7.0/src/desktop/wayland/utils.rs), [Winit minimal renderer and transform](https://github.com/Smithay/smithay/blob/v0.7.0/examples/minimal.rs).

## Limits

This is nested, single-output, scale-one testing of SHM clients on Mesa software rendering. Client-driven resize is tested, not an interactive edge-resize gesture. No desktop session, popup grabs, clipboard/DnD, hardware presentation timestamp, damage tracking, general HiDPI support, direct DRM/KMS, GPU matrix or 30-minute soak is claimed. `WindowManager` tracks the root content rectangle, not decorations or workspaces. M1 is not a release sign-off.

## Historical baseline: 0.0.1

The following report records the pre-hardening milestone and its validation gaps, not the current runtime design.

**Status date:** 2026-12-11

**Overall:** the first Rust workspace and Smithay nested-compositor implementation are in place. GitHub Actions run [48755385916](https://github.com/Hemansh2633B/Auorora/actions/runs/48755385916) passed formatting, Clippy, workspace check, unit tests, and documentation. This sandbox has no Rust toolchain or graphical host session, so those checks were not run locally and interactive compositor behavior remains unverified. The nested-compositor milestone is not considered runtime-validated.

## Implemented in the repository

- Cargo workspace with only `aurora-core` and `aurora-compositor`.
- Stable Rust toolchain policy, shared workspace lints, formatting conventions, and a GitHub Actions workflow.
- `aurora-core`: validated TOML configuration, floating placement, and a unit-testable window lifecycle/focus model.
- `aurora-compositor`: CLI, structured tracing, optional XDG config discovery, Smithay Wayland display, auto-selected runtime socket, `wl_compositor`, shared-memory buffers, XDG shell, `wl_output`, and `wl_seat` initialization.
- Smithay Winit nested backend with GLES rendering of XDG toplevel surface trees, frame callback completion, initial configure, cascading placement, keyboard/pointer focus, button forwarding, a Ctrl+Q close request, a 32-window default resource cap, resize handling, and redraws driven by input/client changes rather than an unconditional render loop.
- Calloop integration for the Wayland listener and display dispatch. Ctrl+C and the nested-window close path leave through normal Rust teardown, which drops the Wayland listening socket source.
- Tests for configuration parsing/validation, floating geometry, and pure map/focus/unmap/close transitions.

## Current architecture

```text
crates/
├── aurora-core/
│   └── src/{lib.rs,config.rs,desktop.rs}
└── aurora-compositor/
    └── src/{main.rs,cli.rs,state.rs,backend/{mod.rs,winit.rs}}
```

The compositor uses Smithay protocol state and handlers in `state.rs`; `backend/winit.rs` owns backend initialization, the calloop sources, surface-tree rendering, and frame callbacks. The compositor policy remains intentionally small. `aurora-core` contains pure types and tests; its general `WindowManager` model is not yet the compositor's complete authoritative state store.

## Dependency versions and features

- **Smithay 0.7.0** (`=0.7.0`), pinned to the published upstream release; that release's `Cargo.toml` declares Rust 1.80.1 minimum. The former research archive (removed in 0.1) was a separate upstream working-tree snapshot at commit `18f064c34da9d5d4aa32f0ba44408e5934f2475c`; its manifest reports Rust 1.88, so it is cited as reference material, not the compiled dependency.
- Selected Smithay features: `backend_winit`, `wayland_frontend`, `renderer_gl`; Smithay default features are disabled. This avoids the unneeded direct DRM/udev/libinput, Vulkan, XWayland, and multi-renderer paths.
- `calloop 0.14`, `clap 4.5`, `ctrlc 3.4`, `tracing 0.1`, `tracing-subscriber 0.3`, `serde 1.0`, `toml 0.8`, `thiserror 2.0`; resolved transitive versions are recorded in the committed `Cargo.lock`.
- No Tokio dependency.

Smithay references checked against the v0.7.0 release and the historical upstream snapshot (upstream commit `18f064c34da9d5d4aa32f0ba44408e5934f2475c`): `examples/minimal.rs`, `anvil/README.md`, `anvil/src/winit.rs`, `anvil/src/state.rs`, and Smithay's feature declarations. Winit was chosen over Smithay's X11-specific backend because it can nest under either Wayland or X11 hosts and uses the upstream rendering pathway; it is the only advertised Aurora backend in this milestone. The Anvil implementation was used as an API and architecture reference, not copied as a compositor policy.

## Native system dependencies

Expected Linux development/runtime libraries for the selected Winit + GLES path:

- `libwayland` and `libxkbcommon` development/runtime libraries.
- EGL and OpenGL/GLES implementation (Mesa EGL/GL is suitable on common development systems).
- Host window-system dependencies for Winit: X11/XCB and/or Wayland client libraries, as applicable to the target host session.
- C toolchain and `pkg-config` for native Rust crate build scripts.

The selected feature set does not enable Smithay's libinput/udev, libseat, GBM/DRM session, or XWayland paths. Distribution package names vary. The CI workflow installs the Ubuntu 24.04 build dependencies explicitly. This backend is unprivileged and does not acquire a physical DRM device.

## Build, tests, and run

Install stable Rust plus the native packages above, then:

```sh
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p aurora-compositor -- --backend winit
```

Aurora must run from a graphical host session with `XDG_RUNTIME_DIR` set. It creates a `wayland-N` socket in that runtime directory and logs the socket name. In another terminal, connect a Wayland client to the logged socket, for example:

```sh
WAYLAND_DISPLAY=wayland-1 weston-terminal
```

Replace `wayland-1` with the actual logged name. `--config PATH` loads an explicit TOML file; otherwise `$XDG_CONFIG_HOME/aurora/config.toml` (or `$HOME/.config/aurora/config.toml`) is used if present. The initial config keys are `window_width`, `window_height`, and `max_windows`.

The formatting, build, test, lint, and documentation checks were run by GitHub Actions on Ubuntu 24.04 using stable Rust; all passed in run [48755385916](https://github.com/Hemansh2633B/Auorora/actions/runs/48755385916). They could not be repeated locally in this sandbox because `rustc` and `cargo` are absent. The `cargo run` command above is a usage instruction, not a runtime verification result. The resolved `Cargo.lock` is committed. CI does not establish interactive operation inside a graphical host session.

## Source-level behavior and limits

Implemented paths: XDG toplevel creation/configure, client buffer commits using wl_shm, basic surface-tree rendering, multiple toplevel enumeration, client disconnect logging, keyboard event forwarding, simple pointer motion focus and button forwarding, window focus, and close requests. Surface placement uses a basic cascade. Frames are drawn when the prototype marks the scene dirty; the current renderer redraws the full nested output for each such frame.

Not implemented or not validated: popup rendering/grabs, `wl_data_device` clipboard and drag/drop, DMA-BUF, layer-shell, presentation feedback, viewporter/fractional scaling, output management, real physical input discovery, movement/resize gestures, tiling/workspaces, XWayland, direct DRM/KMS, multi-output, crash/recovery soak tests, and distribution packaging. The pointer hit test and focus policy are deliberately simplistic. No ordinary client has yet been launched against the compositor in this environment.

## Build/test/runtime verification

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed in GitHub Actions run [48755385916](https://github.com/Hemansh2633B/Auorora/actions/runs/48755385916) |
| `cargo check --workspace --all-targets` | Passed in the same CI run |
| `cargo test --workspace` | Passed in the same CI run |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed in the same CI run |
| `cargo doc --workspace --no-deps` | Passed in the same CI run |
| Wayland client connection and surface display | Not run: no graphical host session available |
| Local checks in this sandbox | Not run: `cargo` and `rustc` are not installed |
| Performance measurements | Not run; no claims made |

## Performance baseline

No Aurora process could be started, so compositor PSS, RSS, idle CPU, startup time, rendering backend at runtime, and connected-client count are **not measured**. No final desktop memory target is claimed.

Available sandbox context only: Linux x86_64, kernel `6.1.158`, two visible Intel Xeon virtual CPUs reported at 2.60 GHz, approximately 3.85 GiB RAM, no `DISPLAY`/`WAYLAND_DISPLAY`/`XDG_SESSION_TYPE`, and no GPU model/driver information returned by the available PCI query. Because there is no compositor process, `/proc/<PID>/smaps_rollup` and idle CPU measurements do not apply. Runtime backend intended by source: Smithay Winit with GLES/EGL; selected host renderer/GPU is unknown until launched.

## Next recommended milestone

Next, validate the Winit backend in a graphical host session with at least two real Wayland clients; exercise map/unmap, focus, Ctrl+Q, buffer lifetime, and socket teardown/restart. Then record actual memory/startup/CPU measurements under the documented methodology. Only then treat M1 as accepted and proceed toward more complete window policy.

### 0.4 evidence by tier

* **Unit / native build:** [eb63866 native checks](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807879). Includes no-overwrite tree copies, directory removal/replacement, stale PID rejection, local GIO enumeration and paginated reveal.
* **Interactive source integration:** [eb63866 nested run](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807711/job/152718180247). Real copy, real VTE shell, monitor process action and keyboard focus; [measurements](PERFORMANCE.md) are scoped to this fixture.
* **Document integration:** [da0edac VM](https://github.com/Hemansh2633B/Auorora/actions/runs/49592749551/job/152714564715) verified both the app-specific FUSE read and loss of that view after revocation.
* **Installed / physical:** The Fedora gate is independent of all the above. No live VT switch, physical input hotplug, logind handoff, suspend, GPU reset, real removable-drive removal or physical monitor rollback is claimed by nested CI.

The [30-minute application soak](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807711/job/152718181261) and [complete Fedora 44 package/installed gate](https://github.com/Hemansh2633B/Auorora/actions/runs/49598527219/job/152735075374) passed on the same production sources. [Unsigned 0.4 development RPMs](https://github.com/Hemansh2633B/Auorora/actions/runs/49598527219/artifacts/16909143555) include the three independent application packages. The higher visible Monitor CPU after simulated activity is an open performance finding, not a physical power measurement.

## 0.5 development

The 0.5 branch stages a GTK client alongside the fallback; it does not qualify the experimental login entry. [Shell contract](GTK4_SHELL.md), [rollback boundary](SESSION_RECOVERY.md), [operator evidence](SHELL_ACCESSIBILITY_TESTING.md).

`e78f8be`: [two rendered panels, explicit panel keyboard focus/traversal, launcher, chooser cancel to PTY and shell restart](https://github.com/Hemansh2633B/Auorora/actions/runs/49626838883/job/152836863434) passed under Xvfb. [Panel capture](evidence/0.5/gtk-panels-e78f8be.jpg) · [launcher](evidence/0.5/gtk-launcher-e78f8be.jpg). `c6a4194`: [native build/tests/docs](https://github.com/Hemansh2633B/Auorora/actions/runs/49627811392/job/152840363973) and [short app and shell suite](https://github.com/Hemansh2633B/Auorora/actions/runs/49627811403/job/152840365508) passed after factoring out shared shell resources. These results do not qualify physical output or manual screen-reader behavior.

On `d498cf4`, Fedora 44 [built the locked 0.5 RPMs, passed base-only install, actual 0.4→0.5 upgrade/removal, payload audit and the installed default-shell graphical session](https://github.com/Hemansh2633B/Auorora/actions/runs/49626273107/job/152834824470). The subsequent installed GTK run **failed** waiting for Terminal after GIO activation. The test exec domain now includes GLib's packaged `gio-launch-desktop` helper (not an interpreter or directory grant); installed GTK is a separate gate until a rerun passes.

Both d498cf4 qualification workloads passed teardown and app assertions ([matched legacy](https://github.com/Hemansh2633B/Auorora/actions/runs/49626273021/job/152834824641), [5/10/15 GTK](https://github.com/Hemansh2633B/Auorora/actions/runs/49626273021/job/152834825182)). The GTK workload still measured elevated post-activity Monitor CPU; see [distributions](PERFORMANCE.md). This is a performance finding even though the job passed.

The [two-head editor smoke step at 9105d16](https://github.com/Hemansh2633B/Auorora/actions/runs/49632387133/job/152856722900) passed: distinct named scale events, unconfirmed timeout, editor death and repeated Revert followed by persisted Keep. The [Fedora installed GTK test on c24a078](https://github.com/Hemansh2633B/Auorora/actions/runs/49630115310/job/152848581648) still failed, this time waiting for explicit panel keyboard focus. Do not treat the passed installed fallback, RPM upgrade or Ubuntu GTK contract as qualification for Fedora GTK. Focus activation and the observer have since changed and require an installed rerun.

[0.5 qualification ledger](QUALIFICATION_0.5.md) records exact test revisions, including failures and historical artifact replays. A built package or mapped layer is not installed desktop acceptance.

**0.11 login startup (development):** separate bounded config registry, one native supervisor worker, systemd coordination, persistent Startup Applications page and private test lab. See [supported behavior and exclusions](AUTOSTART.md); not a physical-login signoff.
