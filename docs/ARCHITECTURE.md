# Aurora Architecture

## Application boundary (0.4)

See [application architecture](APPLICATION_ARCHITECTURE.md) for the GTK application lifecycle, VTE decision, bounded workers, pidfd signaling and versioned task summaries. No new GUI dependency enters the compositor.

For the 0.3.2 process and activation boundaries, see [Rust service architecture](RUST_SERVICE_ARCHITECTURE.md).


## Two backend drivers, one Wayland server

`backend/server.rs` constructs the calloop/Wayland display, client limit, shutdown wakeup and v1 control endpoint. Winit and DRM build the same `AppState`; only DRM opens libseat/udev/input/GBM/EGL. `backend/drm/gpu.rs` owns graphics lifetimes, `render.rs` owns per-CRTC damage/flip state, and `input.rs` aggregates physical devices into the shared seat path. No hardware object enters `aurora-core` or `aurora-shell`. See [Native backend](NATIVE_BACKEND.md) and [seat lifecycles](SESSION_LIFECYCLE.md).

## Nested desktop preview · 0.1.0-alpha

```text
Winit host → calloop + Smithay → one composed GLES canvas
                   ↕ aurora-core (topology, workspaces, placement)
      native apps ← Wayland → aurora-shell (panel, background, launcher)
                                  ↕ private datagrams: requests / snapshots
                              authoritative compositor
```
See [outputs](OUTPUTS.md), [layer ordering](LAYER_SHELL.md) and [control](DESKTOP_SHELL.md). The broader architecture below includes future components.


## 1. Scope and status

Aurora is intended to be a complete Linux desktop environment written primarily in Rust. The design is Wayland-first and uses Smithay as a compositor building-block library.

This document describes Aurora's target architecture; most components remain planned. The server and policy crates are `aurora-compositor` and `aurora-core`; the server uses Smithay 0.7.0’s Winit nested backend and calloop. `aurora-shell` is a Wayland client, not a compositor dependency. `aurora-core::WindowManager` owns stable identities, lifecycle, root rectangles, stacking and focus. The compositor owns the `WindowId` → XDG role adapter, handshake serials, seat and renderer. CI exercises this boundary with native Wayland clients under Xvfb, independently checking the host framebuffer. See [Implementation status](IMPLEMENTATION_STATUS.md) for the exact verification and current limitations. Do not interpret the proposed component model or repository tree below as implemented.

### Implemented workspace policy (0.0.4)

The workspace manager owns stable membership, tile order, stacking and floating restore rectangles. `layout::cell` partitions logical pixels without allocating buffers; `bindings` compiles configuration before startup. `state/management.rs` bridges policy changes to seat focus and coalesced role goals. The scene filters on active workspace and monocle visibility before walking popup trees. GLES tile cropping and pointer clipping use the same slot; popups can extend beyond it. Winit is a calloop event source, so nine idle spaces do not need nine timers (or an idle frame ticker). See [Window management](WINDOW_MANAGEMENT.md) for lifecycle, late-commit handling and the tiny-output fallback.

### Implemented floating scene and input path (0.0.3)

`aurora-core` stores each window's logical XDG rectangle, mapping state, stack position and `Placement` (requested/committed fullscreen and maximized flags, plus one restore rectangle). Pure `DragSession` calculations propose rectangles from the **original** press snapshot. No Smithay resource enters core. The adapter retains configure serials and resize anchors so a client committing an old size cannot prematurely move the opposite edge. A move sends no configure: XDG has no global-position event.

For each mapped root, `AppState::scene` yields mapped popup surface trees, newest first, then the root tree. The origin of a popup tree is the managed window origin plus Smithay's accumulated popup offsets minus the popup's own XDG geometry offset. Root surfaces use the same geometry-origin correction. Both rendering and `under_from_surface_tree` consume these origins; drawing a popup is not a separate overlay pass across all applications. Frame callbacks are filtered by submitted element ID after GLES submission.

`state/popup.rs` uses [0.7.0 PopupManager](https://github.com/Smithay/smithay/tree/v0.7.0/src/desktop/wayland/popup) and `PositionerState::get_unconstrained_geometry` in parent-local coordinates. Reactive popups are reconsidered on parent geometry / output changes. A fresh delivered press serial (two-second policy) or the current nested chain authorizes an explicit grab on the correct seat. Keyboard focus waits for mapped content; an unfulfilled mapping cannot reserve input indefinitely. Escape, outside click and host blur dismiss grabs. New popups beyond the 64-role admission limit are dismissed.

`state/interaction.rs` implements a Smithay `PointerGrab`: clear pointer focus during the drag, use the initiating button for release, coalesce size proposals before rendering, and clear `Resizing` in a final configure. North/west anchors are retained through that configure's acknowledged commit. Host blur balances pressed input, cancels the gesture and removes seat focus; host refocus restores the logical selection. Toplevel creation still does not imply mapping or activation.

## 2. Architectural principles

- **Process isolation:** UI and system components should be separately restartable where the additional process boundary provides meaningful resilience.
- **Small trusted core:** keep the compositor's responsibilities narrow and avoid placing unrelated desktop features inside it.
- **Standard interfaces:** use Wayland protocols and freedesktop D-Bus interfaces for interoperability.
- **No duplicate infrastructure:** rely on Linux services for audio, networking, Bluetooth, authorization, and device/session access.
- **Explicit ownership:** every piece of state must have a clearly identified owner.
- **Observable behavior:** services expose logs, health state, and measurable startup/runtime behavior.
- **Progressive implementation:** ship a functioning nested compositor before adding direct DRM/KMS session support.

## 3. High-level component model

    Linux kernel and drivers
        DRM/KMS · input devices · udev · networking · audio
                         |
    Linux session infrastructure
        logind/seat · systemd user session · D-Bus
                         |
    Aurora platform
        compositor · session manager · settings service
                         |
    Aurora experience
        shell · launcher · notifications · settings UI
        file manager · terminal · system monitor

### 3.1 Compositor

Crate: `aurora-compositor`

The compositor is the central Wayland server. Smithay supplies protocol and backend building blocks, but Aurora must still define its window-management rules, scene organization, rendering policy, and user interaction model.

Responsibilities:

- Create and own the Wayland display and client event loop.
- Accept and manage Wayland clients.
- Implement the XDG shell role used by ordinary application windows.
- Track surfaces, popups, subsurfaces, and client lifecycle.
- Route keyboard, pointer, and touch input.
- Manage seats, focus, keymaps, and input bindings.
- Discover outputs and publish output information.
- Render and present frames through the selected backend.
- Manage floating, tiled, fullscreen, and minimized window states.
- Manage workspaces and output-to-workspace relationships.
- Handle clipboard and primary-selection behavior using supported protocols.
- Enforce client-facing protocol and resource limits.
- Expose a narrow, authenticated-by-session local control interface for shell operations.

The compositor must not own the settings window, file manager, notification UI, network stack, audio graph, or general application launcher implementation.

### 3.2 Backend strategy

Use two backend stages:

1. **Nested development backend:** run the compositor inside an existing graphical session. This makes iteration safer and keeps a failed development build from taking over the physical display.
2. **Direct session backend:** add DRM/KMS and udev-backed operation after the nested compositor is stable. Use the session/seat APIs supplied by Smithay and the Linux environment.

The nested backend is a development and test harness; it does not make Aurora an X11 desktop. The initial source implementation selects Smithay's Winit nested backend (hosted in either an X11 or Wayland session) and does not enable direct DRM/KMS. The X11 host path is runtime-tested with Xvfb; the Wayland host path is not covered by that test. Smithay's Anvil documentation is a useful reference for available development and direct-session backends.

Do not require root for normal compositor operation. Use logind or a correctly configured seat-management service.

### 3.3 Window manager

The window manager is a logical subsystem within the compositor, not necessarily a separate process.

Initial modes:

- Floating.
- Tiling.
- Fullscreen.
- Multi-workspace.
- Per-output workspace assignment.

Keep layout policy separate from Wayland protocol handlers and rendering code. Layout calculations should be pure and unit-testable. Define explicit state transitions for map, unmap, focus, minimize, maximize, move, resize, workspace switch, and output removal.

Start with a simple master/stack or configurable split layout. Avoid implementing a large collection of tiling algorithms before the basic model is stable.

### 3.4 Desktop shell

Crate: `aurora-shell`

The shell is a separate Wayland client. It is responsible for desktop presentation, not for managing application clients.

Planned components:

- Background and wallpaper surface.
- Panel with clock, workspace indicator, and system status.
- Application launcher with search and keyboard navigation.
- Quick-settings surface.
- Workspace/window overview.
- Notification presentation.
- Optional dock, disabled by default.

For shell surfaces, prototype the layer-shell protocol with SCTK. Layer-shell is a widely used extension for panels, backgrounds, docks, and launchers, but it is not a universal guarantee across every Wayland compositor. Aurora's own compositor must implement the protocol version it intends to support.

Use standard XDG shell for conventional application windows. Do not treat layer-shell as a replacement for XDG toplevel windows.

**Toolkit decision:** build a small layer-shell prototype directly with Wayland client APIs/SCTK first. Iced is the leading candidate for conventional desktop applications. Do not assume the stock Iced window shell can create all required layer-shell surfaces without custom integration. Benchmark and validate the toolkit before making it a hard dependency of the shell.

### 3.5 Session manager

Crate: `aurora-session`

Responsibilities:

- Start the shell and required user services after compositor readiness.
- Pass session environment variables to child processes.
- Track child process state and restart policy.
- Avoid restart loops through bounded retries and backoff.
- Coordinate graceful shutdown.
- Collect structured logs and startup timings.
- Avoid starting duplicate services already provided by the system.

The first implementation may use systemd user units and a small session bootstrapper. Do not build a new init system or display manager.

### 3.6 Settings service

Crate: `aurora-settingsd`

Responsibilities:

- Load and validate versioned user configuration.
- Provide defaults when optional configuration is missing.
- Reject invalid or unsupported values with actionable errors.
- Publish setting changes to interested components.
- Write configuration atomically.
- Preserve comments where feasible, or clearly document if serialization rewrites the file.
- Migrate older configuration versions through explicit migrations.

The settings UI is a client of this service. The compositor should consume a validated settings model rather than independently parsing arbitrary TOML.

### 3.7 System integration services

Prefer adapters to existing Linux services:

| Integration | Preferred system interface |
|---|---|
| Audio | PipeWire and its session manager |
| Network | NetworkManager D-Bus API |
| Bluetooth | BlueZ D-Bus API |
| Power/battery | UPower and kernel interfaces as appropriate |
| Brightness | Supported backlight interfaces, with permission handling |
| Authorization | polkit |
| Session/seat | logind or an appropriate seat service |
| Notifications | org.freedesktop.Notifications |
| App launching | desktop entry and MIME association standards |
| File access/screen capture | xdg-desktop-portal ecosystem |

Aurora should not reimplement these services. Integrations must handle missing services and permission denial gracefully.

### 3.8 Native applications

Initial applications:

- `aurora-settings`
- `aurora-file-manager`
- `aurora-terminal`
- `aurora-system-monitor`

Each application should be independently launchable and should not require private compositor APIs for ordinary operation.

Iced is the initial toolkit candidate for these conventional windows. A short technology spike must verify accessibility, HiDPI, keyboard navigation, Wayland behavior, startup cost, and maintenance fit before the decision is finalized.

## 4. IPC and event flow

Use two layers of communication:

### 4.1 D-Bus

Use D-Bus for integrations that already have standard interfaces and for user-session services that benefit from service activation and typed API boundaries.

Use `zbus` for Rust D-Bus integration. Prefer standard interfaces and well-defined object paths. Document any Aurora-specific D-Bus interface before publishing it.

### 4.2 Private local IPC

Use a Unix-domain socket or a private D-Bus interface for narrowly scoped compositor control operations such as:

- Switch workspace.
- Focus a window.
- Move a window.
- Query compositor capabilities.
- Request a shell-relevant state snapshot.

Requirements:

- Restrict socket access to the current user/session.
- Validate every request and bound message sizes.
- Version the protocol.
- Return structured errors.
- Never accept arbitrary shell commands.
- Do not expose internal pointers, file descriptors, or implementation details as public API.
- Make reconnect and compositor restart behavior explicit.

### 4.3 Event-loop policy

Smithay integrates with the calloop event-loop model. Keep compositor input, Wayland dispatch, output events, and frame scheduling on the compositor's event loop.

Use Tokio selectively in separate service processes where asynchronous I/O materially helps. Avoid running two competing event loops in the compositor without a clear integration design.

## 5. Configuration model

Proposed configuration locations:

- `$XDG_CONFIG_HOME/aurora/config.toml`
- `$XDG_CONFIG_HOME/aurora/keybindings.toml`
- `$XDG_CONFIG_HOME/aurora/monitors.toml`

Defaults should work without any user configuration.

Configuration requirements:

- Include a schema/version field.
- Validate values and document defaults.
- Support unknown optional keys where safe.
- Reject invalid security-sensitive values.
- Write to a temporary file and atomically rename.
- Keep user settings separate from system-wide defaults.
- Do not execute commands from configuration.

Example only; this is not an implemented configuration schema:

    schema_version = 1

    [appearance]
    theme = "dark"
    accent = "neutral"
    font_size = 13

    [layout]
    panel_height = 30
    window_gap = 8
    corner_radius = 8

    [effects]
    animations = false
    transparency = false

## 6. Repository layout

Proposed Cargo workspace:

    aurora/
    ├── Cargo.toml
    ├── Cargo.lock
    ├── rust-toolchain.toml
    ├── README.md
    ├── CONTRIBUTING.md
    ├── LICENSE
    ├── docs/
    │   ├── ARCHITECTURE.md
    │   ├── ROADMAP.md
    │   ├── DEPENDENCIES.md
    │   ├── PERFORMANCE.md
    │   ├── COMPATIBILITY.md
    │   ├── SECURITY.md
    │   ├── DEVELOPMENT.md
    │   └── DECISIONS.md
    ├── crates/
    │   ├── aurora-compositor/
    │   ├── aurora-shell/
    │   ├── aurora-core/
    │   ├── aurora-protocol/
    │   ├── aurora-settingsd/
    │   ├── aurora-session/
    │   ├── aurora-settings/
    │   ├── aurora-file-manager/
    │   ├── aurora-terminal/
    │   ├── aurora-system-monitor/
    │   ├── aurora-notifications/
    │   ├── aurora-audio/
    │   ├── aurora-network/
    │   ├── aurora-power/
    │   ├── aurora-design/
    │   └── aurora-cli/
    ├── protocols/
    │   └── custom/
    ├── config/
    │   └── defaults/
    ├── assets/
    │   ├── icons/
    │   ├── wallpapers/
    │   └── themes/
    ├── packaging/
    │   ├── wayland-sessions/
    │   ├── systemd/
    │   └── fedora/
    └── tests/
        ├── integration/
        ├── protocol/
        └── performance/

Only create a crate when a real responsibility or dependency boundary exists. Do not create empty crates solely to match this diagram. In particular, combine small related services until process isolation, security, or independent release cadence justifies splitting them.

## 7. Error handling and observability

- Use structured tracing spans for session startup, client lifecycle, frame scheduling, and service requests.
- Use typed errors in library crates.
- Attach context at process boundaries.
- Do not silently discard failed D-Bus or Wayland operations.
- Avoid logging clipboard contents, keystrokes, passwords, or private application data.
- Include a diagnostic command that reports versions, session backend, outputs, and service health without collecting sensitive user content.

## 8. Testing boundaries

- Unit-test layout algorithms and state machines without a compositor.
- Test configuration parsing and migration using fixtures.
- Test IPC serialization, validation, and authorization.
- Run client compatibility tests in a nested compositor.
- Keep direct DRM/KMS tests separate from ordinary CI where hardware is unavailable.
- Provide a reproducible smoke-test script for each milestone.

## 9. Key upstream references

- [Smithay project](https://github.com/Smithay/smithay)
- [Smithay API documentation](https://docs.rs/smithay/latest/smithay/)
- [Smithay Anvil reference compositor](https://github.com/Smithay/smithay/tree/master/anvil)
- [Smithay Client Toolkit](https://github.com/Smithay/client-toolkit)
- [SCTK shell abstractions](https://docs.rs/smithay-client-toolkit/latest/smithay_client_toolkit/shell/index.html)
- [Wayland protocols](https://wayland.app/protocols/)
- [freedesktop.org specifications](https://specifications.freedesktop.org/)

## 0.5 development

The [staged GTK shell](GTK4_SHELL.md) is a separate Wayland client, not a compositor dependency. [Display proposals](MULTI_OUTPUT_TRANSACTIONS.md) remain on the private editor fd; shell task commands do not confer modeset authority.

`aurora-shell-common` contains only bounded wallpaper decoding and the optional read-only status stream. Both the SCTK fallback and GTK client use it; it has no compositor control, seat access or window-management state. The compositor retains the private output/task IDs and handles validation. The display editor uses a different inherited socket and a pidfd watch, not the public shell subscriber path.
