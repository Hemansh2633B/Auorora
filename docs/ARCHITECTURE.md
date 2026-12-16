# Aurora architecture

This document describes the current development architecture. Verify version-specific details against the source tree before treating it as a release contract.

Aurora is a Wayland server, two alternative shell clients, and a set of user processes. A launcher can **request** that a task be activated; only the compositor can decide whether that task still exists on that output and change seat focus. GTK is not embedded in the compositor.

```mermaid
flowchart LR
  Supervisor --> Compositor
  Supervisor --> Shell[GTK or SCTK shell]
  Shell -->|layer surfaces and input| Compositor
  Shell -->|bounded requests in private runtime| Policy[WindowManager]
  Compositor --> Policy
  Apps[Wayland clients] -->|surfaces and commits| Compositor
  Compositor -->|nested frame| Host[Winit host window]
  Compositor -->|native scene| Card[Atomic KMS card owner]
  Settings -->|revisioned proposal| Config[Settings1 profile service]
  Compositor -->|inherited channel| Worker[Native hotkey worker]
  Worker --> Providers[Session and system services]
```

## From login to first frame

The [nested supervisor](../scripts/run-nested-session.sh) starts a Winit host on an existing display. The [integrated preview](../scripts/run-integrated-preview.sh) establishes disposable XDG directories and a private session bus before optional services start. Two virtual outputs share **one host window**. No native input inventory, DRM lease or panel backlight is required to render it. The temporary profile does not isolate the user's filesystem.

The Fedora base RPM can run nested without adding a selectable login. The optional `aurora-desktop-session` descriptor executes `/usr/bin/aurora-native-session` as the login user. The [native supervisor](../scripts/run-native-session.sh) validates the runtime and local seat, starts the DRM backend and waits for its child's readiness record and sockets before launching dependents. The suite adds applications and services, not a display manager. Shell replacement is bounded: restarting a shell leaves app clients alive; losing the Wayland server does not.

## Server and policy

[`aurora-compositor`](../crates/aurora-compositor/src) uses Smithay 0.7.0. Its calloop drives protocol dispatch, input, backend events, redraw/damage and deadlines. [`aurora-core`](../crates/aurora-core/src) owns testable policy: window IDs and lifecycle, stacking, workspaces, layout, topology, binding compilation and configuration validation. Smithay state connects those decisions to real roles, configure/ack, commits, hit testing and seat focus. Mapping needs client content; sending a configure is not presentation.

Tiled and floating windows use the output work area remaining after layer reservations. Minimize hides a mapped window without destroying it. Task activation can restore it. Half/quarter snapping and workspace transfers revalidate target placement. Transients stack with their parent. Popup grabs require a compatible seat, focus, parent chain and input serial; teardown balances focus and releases. A clicked on-demand background relinquishes keyboard focus on activation of a toplevel. See [window controls](WINDOW_MANAGER_0.9.md) and [layers](LAYER_SHELL.md).

## Native display ownership

The [DRM backend](../crates/aurora-compositor/src/backend/drm) acquires one card through libseat; udev inventory is not permission to use it. GBM allocates buffers and GLES composes scenes. A single card owner stages connector/encoder/CRTC/primary-plane assignments and buffer generations for the complete layout. It tests the atomic request before applying it. Flip completion across participating CRTCs, not just a successful ioctl, governs retirement and logical publication. A separate completed scene frame is needed for readiness. There is no sequential fallback or cross-GPU transaction.

The [display editor](../crates/aurora-display-editor/src) gets an inherited capability from a compositor action; it cannot acquire a card. Preview, Keep and Revert are sequenced against current inventory. Seat loss, editor loss, timeout or connector changes invalidate outstanding work. A missing connector cannot be restored. See [transactions](MULTI_OUTPUT_TRANSACTIONS.md), [card ownership](KMS_CARD_OWNER_DESIGN.md) and [seat recovery](SESSION_RECOVERY.md).

## Shells and applications

| Process | Owns | Does not own |
|---|---|---|
| `aurora-shell` (SCTK, default) | Per-output SHM panel/background, launcher and keyboard navigation | GTK file desktop, application windows, KMS |
| `aurora-gtk-shell` (opt-in) | Layer windows, task chooser, clock/calendar, workspace controls, one GIO file desktop on the lowest live output ID | Window policy or global key decisions |
| Files, Terminal, System Monitor | Local file operations, VTE PTYs, process samples respectively; each has its own event loop | The login session or another app's lifecycle |
| Settings and Welcome | Profile editor, provider-backed controls, first-run guidance | Authorization policy or a global input listener |

Both shells use Wayland for graphics/input and a bounded local datagram protocol for workspace/task snapshots and requests. IDs are checked at dispatch; the endpoint accepts no shell scripts. `aurora-shell-common` supplies desktop-entry discovery. `aurora-ui` shares GTK controls and file-transfer routines, not compositor state. Desktop icon order is per folder/connector; local drops copy real files and do not set arbitrary pixel positions. See [directory policy](DESKTOP_MANAGER.md), [icon order](DESKTOP_ICONS.md) and the [application catalogue](APPLICATIONS.md).

## Seat, shortcuts and services

```text
physical row + firmware mode
  ├─ firmware-only change: no key for Aurora to remap
  └─ kernel/ACPI → evdev → libinput → Smithay seat + XKB
                                         ↑
                     Winit host key ──────┘ (nested alternative)
                             compiled binding decision
                               ├─ unbound → focused wl_keyboard client
                               ├─ compositor action → window/output/device policy
                               └─ system action → worker → provider → readback / OSD
```

Firmware selects a scan code (or acts without emitting one). The native path runs through kernel/ACPI, evdev, libinput, Smithay seat and XKB. The compositor aggregates held keys/buttons across devices and handles removal. It matches the compiled chord once, pairs intercepted press/release, or forwards the event to the focused Wayland client. Winit supplies synthetic host events to the same seat policy. Unassigned ordinary F-keys are not media keys. The Settings recorder inhibits shortcuts only in its focused dialog; the passive diagnostic reports capabilities, not a typing trace.

Native system actions go through a bounded private channel to `aurora-hotkeys`; blocking bus calls do not run on calloop. Touchpad send-events mode belongs to the compositor's libinput device. Brightness, volume and keyboard lighting report provider readback; a requested value isn't a measurement. [Laptop keys](LAPTOP_FUNCTION_KEYS.md) documents unavailable providers, firmware controls and the physical worksheet. [Dependencies](DEPENDENCIES.md) maps each provider to its failure behavior.

## Configuration, authority and failure

`org.aurora.Settings1` is a session-bus service for a fixed user profile. Settings reads the revision, edits a proposal, and applies it against that revision. Invalid or stale writes are rejected. Replacement is atomic and backed up; a desktop editor never supplies an arbitrary output filename. Theme updates and live service controls are distinct from next-login shell/input preferences. Display previews are **not** Settings1 transactions. See [Settings](SETTINGS.md).

The Rust portal backend serves the public desktop portal frontend, not arbitrary direct file-grant requests. Notifications and optional history are separate processes. Missing D-Bus owners, permission denial or device loss should disable controls or report unavailability; neither polkit nor an existing screen locker is replaced. Optional XWayland uses a separate rootless adapter. Private runtime paths are not a sandbox against arbitrary programs of the same UID. [Security](SECURITY.md) and [portal authority](PORTAL_SECURITY.md) describe those boundaries. Future work is listed separately in the [roadmap](ROADMAP.md); older architecture evidence is retained in the [0.8 record](ARCHITECTURE_0.8.md).
