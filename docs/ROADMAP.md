# Aurora Development Roadmap

## 0.4 development

The [native application suite](APPLICATION_ARCHITECTURE.md) is implemented on the development branch. Packaging, installed end-to-end behavior, sustained workload measurements, accessibility and physical-device validation remain distinct milestones; see [acceptance](APPLICATION_TESTING.md).

## 0.3.1 qualification

The [reliability audit](RELIABILITY_AUDIT.md) records what changed from main; the [compatibility matrix](COMPATIBILITY_MATRIX.md) separates exercised toolkit and service paths from untested ones. Use the [release checklist](RELEASE_CHECKLIST.md) before promoting this development build. Winit remains the default; physical display recovery and sandbox document grants are not qualified.

## 0.3 release gates

Ship validated slices rather than equating D-Bus name ownership with compatibility. Current [desktop integration evidence](IMPLEMENTATION_STATUS.md) precedes wider app/hardware and denial-path testing. Screen capture remains unavailable pending an isolated compositor capability, protected-surface exclusions, trusted source selection and revocation tests. Do not advertise the login entry as stable.


## 0.2 beta gates

Experimental native implementation and staging packaging are distinct from a supported native release. The next release gate is executing and recording [physical validation](HARDWARE_VALIDATION.md) on Fedora, including real modesets, pause/resume, input loss, shell restart and hotplug. XWayland remains [disabled](XWAYLAND.md).

## Nested desktop preview · 0.1.0-alpha

The nested desktop alpha integrates virtual output ownership, layer-shell and a separately restartable shell. Physical outputs, DRM/KMS, session/login integration and general toolkit compatibility remain future milestones. Do not treat nested tests as hardware validation.


## Status

This roadmap is a proposed sequence, not a schedule commitment. Week counts are planning estimates for a focused developer or small team and will change with hardware coverage, contributor availability, and integration complexity.

The governing rule is **one stable vertical slice at a time**. Do not begin a broad shell feature set while the compositor cannot reliably manage ordinary application windows.

**Historical progress through 0.0.4:** M0 workspace/tooling/CI and the first M1 nested-compositor implementation are present. GitHub Actions has passed formatting, Clippy, workspace check, unit tests, and documentation. 0.0.2 added the nested-client runtime gate. 0.0.3 extends it to popup trees and grabs, interactive floating movement and resize, fullscreen/maximize and restore. 0.0.4 implements the nested M2 workspace and tiling foundation: nine numbered workspaces, master-stack and monocle, floating exceptions, keyboard navigation and real-client testing. It does not add the M3 shell. The hardware matrix and 30-minute soak remain outstanding; M1 is still in progress. See [Implementation status](IMPLEMENTATION_STATUS.md).

## Milestone overview

| Milestone | Indicative period | Outcome |
|---|---:|---|
| M0 — Foundation | Week 1 | Workspace, tooling, CI, architecture baseline |
| M1 — Nested compositor | Weeks 2–4 | Basic Wayland server and real client windows |
| M2 — Window management | Weeks 5–6 | Focus, floating, tiling, workspaces |
| M3 — Minimal shell | Weeks 7–9 | Background, panel, launcher, notifications |
| M4 — System integration | Weeks 10–12 | Audio, network, power, settings, portals |
| M5 — Native applications | Weeks 13–16 | Settings, file manager, terminal, monitor |
| M6 — Reliability and optimization | Weeks 17–20 | Packaging, recovery, compatibility, benchmarks |
| 0.1 | After M2 | Developer preview |
| 0.2 | After M3 | Usable graphical prototype |
| 0.5 | After M5 | Integrated preview |
| 1.0 | After release gates | Daily-use desktop release |

## M0 — Engineering foundation

**Deliverables**

- Establish Cargo workspace conventions.
- Add Rust toolchain policy and dependency update policy.
- Configure formatting, Clippy, unit tests, and CI.
- Add structured logging and error-handling conventions.
- Finalize the compositor/shell/service boundaries.
- Record architecture decisions.
- Define a reference development machine and benchmark protocol.

**Acceptance criteria**

- CI builds the documentation and any existing code.
- Formatting and lint checks are reproducible.
- No placeholder crate is represented as implemented functionality.
- Dependency licenses and system requirements are documented.

## M1 — Nested Wayland compositor

**Deliverables**

- Bootstrap Smithay using its documented APIs.
- Start in a nested development backend.
- Create and dispatch the Wayland display.
- Implement the XDG shell path needed by ordinary applications.
- Handle basic keyboard and pointer input.
- Create, map, focus, and close application windows.
- Render a stable scene and schedule frames.
- Add logging for client lifecycle and protocol errors.

**Acceptance criteria**

- Launch at least two ordinary Wayland clients.
- Move focus between clients.
- Close and reopen clients without terminating the compositor.
- Repeatedly start and stop the nested session without leaving stale sockets.
- Run a 30-minute smoke test without a crash or unbounded memory growth.
- Document unsupported protocols and known limitations.

**Do not start yet:** full desktop shell, complex animations, direct DRM/KMS login path, or a custom toolkit.

## M2 — Window management

**Deliverables**

- Floating-window placement, movement, and resize.
- Explicit focus policy.
- Fullscreen handling.
- Basic tiling layout.
- Workspace creation and switching.
- Window-to-workspace assignment.
- Keyboard bindings with conflict validation.
- Initial output abstraction.

**Acceptance criteria**

- Layout algorithms pass unit tests.
- Workspace switching does not lose window state.
- Configure/acknowledge handling is robust.
- Fullscreen and resize work with representative clients.
- All core actions are available without a mouse.

## M3 — Minimal desktop shell

**Deliverables**

- Shell client connects to Aurora compositor.
- Background surface.
- Compact panel with clock and workspace indicator.
- Launcher with application search.
- Keyboard navigation and activation.
- Notification presentation.
- Quick settings prototype.
- Shell reconnect behavior after a shell-only crash.

**Acceptance criteria**

- Shell runs as a process separate from compositor.
- Restarting the shell does not terminate application windows.
- Panel and launcher do not continuously repaint while static.
- Launcher is usable entirely by keyboard.
- Layer-shell protocol behavior and fallback limitations are documented.

## M4 — Linux system integration

**Deliverables**

- Audio controls through PipeWire.
- Network controls through NetworkManager.
- Bluetooth controls through BlueZ.
- Battery and power information through supported system services.
- Brightness control with correct permission handling.
- D-Bus notification compatibility.
- Polkit integration for privileged operations.
- Desktop portal compatibility plan and required backends.
- Settings service with schema versioning and atomic writes.

**Acceptance criteria**

- Missing services produce clear unavailable states rather than crashes.
- Permission denial is handled safely.
- No feature requires running the compositor as root.
- Standard desktop interfaces are used wherever available.
- Audio/network control changes are reflected without busy polling.

## M5 — Native applications

**Deliverables**

- Settings application.
- File manager with basic navigation, file operations, and MIME launching.
- Terminal application or a documented choice to use an existing terminal initially.
- System monitor with process and memory information.
- Application entry files and session integration.
- Accessibility and keyboard-navigation review.

**Acceptance criteria**

- Each application launches independently.
- Applications follow the shared theme and design tokens.
- Applications remain usable at HiDPI and with keyboard-only interaction.
- Closing an application releases its process resources.
- File operations provide clear error feedback and do not silently overwrite user data.

## M6 — Reliability, hardware, and performance

**Deliverables**

- Direct DRM/KMS backend.
- Seat/session integration through logind or a supported seat service.
- Multi-monitor support.
- Suspend/resume testing.
- HiDPI and fractional scaling evaluation.
- Session startup and crash recovery.
- Fedora packaging and session entry.
- Automated compatibility and performance test scripts.
- Security review of IPC, D-Bus, configuration, and client handling.

**Acceptance criteria**

- Nested and direct-session backends are tested separately.
- A session can start and shut down cleanly.
- Shell/service failure does not unnecessarily kill the compositor.
- Suspend/resume restores outputs and input.
- Performance results include hardware/software context and repeated measurements.
- No known critical security issue remains open for release.

## Release gates

### 0.1 — Developer preview

- Stable nested compositor.
- XDG toplevel clients.
- Basic floating and tiling layouts.
- Documented limitations.
- Reproducible build and smoke-test instructions.

### 0.2 — Desktop prototype

- Shell, panel, launcher, and workspaces.
- Separate compositor and shell processes.
- Basic theme and settings configuration.
- Demonstrated shell restart recovery.

### 0.5 — Integrated preview

- Audio/network/power integration.
- Settings UI.
- Notifications.
- Initial native utilities.
- Packaging for a defined test distribution.

### 1.0 — Daily-use release

- Direct session backend and installation documentation.
- Multi-monitor and HiDPI behavior suitable for supported hardware.
- Standard Wayland app compatibility.
- Portals, polkit, clipboard, and notifications integrated.
- Suspend/resume and session recovery tested.
- Accessibility and security reviews complete.
- Performance targets published with reproducible methodology.
- Upgrade and rollback guidance available.

## Scope control

Features deferred until the foundation is stable:

- Complex blur, glass, transparency, and spring animations.
- Plugin marketplaces.
- A proprietary application package format.
- Remote desktop server.
- Display-manager implementation.
- Window rules scripting language.
- Custom audio server or network manager.
- X11 session support.

These features may be reconsidered through an architecture decision, but they are not prerequisites for the first usable desktop.

## 0.5 development

0.5 work in progress: staged GTK shell and complete virtual topology previews. Release gates still include device-wide KMS ownership, manual Orca and physical recovery. See [transaction boundaries](MULTI_OUTPUT_TRANSACTIONS.md).

0.5 promotion tracks the [candidate qualification ledger](QUALIFICATION_0.5.md). A future card-scoped KMS owner is a [separate design](KMS_CARD_OWNER_DESIGN.md), not a deliverable implied by the nested editor.
