# Aurora Dependencies and Technology Choices

## Optional 0.4 applications

Files and System Monitor share the gtk4 0.9/GLib 0.20 stack; their Linux file operations and pidfds use existing rustix 1.x. Terminal alone adds vte4/vte4-sys 0.8, `pkgconfig(vte-2.91-gtk4)` on Fedora and `libvte-2.91-gtk4-dev` on Ubuntu. The shell uses the distribution `gio launch` utility for validated desktop entries, not a command shell.

0.3.3 builds GTK4 clients with gtk-rs 0.9, GIO/GLib 0.20 and service IPC with zbus 4.4; the optional portal also needs the GTK4 Wayland backend and the notification center builds against `gtk4-layer-shell-0` (1.x). These are workspace build dependencies, not new compositor link dependencies. See [runtime interpreter policy](PYTHON_RUNTIME_POLICY.md).


## Optional 0.3 integration

Smithay remains exactly 0.7.0. Optional runtime tools: GTK4/GIO (Settings), GTK4 layer shell (notification center), fontconfig for optional family lookup, xdg-desktop-portal, xwayland-satellite/Xwayland/xdpyinfo and pactl. None requires a compositor async runtime. Python/GI, GTK3, tomlkit, GTK and libnotify probes, dbusmock, AT-SPI, WirePlumber and a virtual sink are test dependencies, not requirements to run the base compositor.


## Native feature graph and environment audit

Smithay stays `=0.7.0`, default features off. Aurora's `native` Cargo feature (on by default) adds `backend_drm`, `backend_gbm`, `backend_udev`, `backend_libinput`, `backend_session_libseat`, plus `xcursor` for theme parsing. Existing GLES/EGL and Wayland support are reused; no `renderer_multi`, Vulkan, XWayland or Smithay X11 backend. `--no-default-features` builds Winit without native device libraries. Upstream source inspected at tag v0.7.0 (`a166cf4c`), especially Anvil `udev.rs`, libseat, libinput and the GBM buffered surface. The research archive is not a dependency.

In the development sandbox `pkg-config` reported no development metadata for libdrm/gbm/egl/libudev/libinput/libseat/wayland-server/xkbcommon; no local Cargo or DRM/input nodes. Compilation and native library inventory use hosted CI. Ubuntu 24.04 native job observed libdrm 2.4.125, GBM 25.2.8, EGL 1.5, libudev 255, libinput 1.25.0, libseat 0.8.0, wayland-server 1.22.0, xkbcommon 1.6.0. Fedora uses [RPM capabilities](FEDORA_INSTALLATION.md); the installed native binary requires a matching renderer and seat authorization, not just the development headers.

## Nested desktop preview · 0.1.0-alpha

The compositor stays on published Smithay =0.7.0. The new client pins SCTK =0.19.2, uses wayland-client 0.31, `ab_glyph` for bounded system-font rasterization, `font8x8` for fallback and `ctrlc` for shutdown. It reuses SCTK’s calloop integration and SHM pool; no additional UI framework or async runtime. See [manifest](../crates/aurora-shell/Cargo.toml) and [lockfile](../Cargo.lock).


## Status and policy

This document records both the initial implementation's selected dependencies and future candidates. The workspace manifests are the source of truth for the prototype's direct dependencies, and the committed `Cargo.lock` records the resolved workspace graph. The selected Smithay API was checked against upstream tag `v0.7.0` on 2026-12-11.

## Core Rust stack

| Area | Candidate | Role | Policy |
|---|---|---|---|
| Wayland compositor | Smithay | Compositor protocol/backend building blocks | Core dependency |
| Compositor event loop | calloop | Event dispatch integrated with Smithay | Keep in compositor |
| Wayland shell client | smithay-client-toolkit (SCTK) | Wayland client helpers, XDG shell, layer shell | Core shell dependency |
| D-Bus | zbus | User-session and system-service APIs | Use for D-Bus integration |
| Serialization | serde | Typed data serialization | Shared |
| Configuration | toml | Human-readable config | Shared |
| Logging | tracing | Structured diagnostics | Shared |
| Error handling | thiserror, anyhow | Typed library errors and process-boundary context | Shared, use appropriately |
| CLI | clap | Diagnostic and control CLI | Optional |
| Async services | tokio | Async I/O in independent services | Do not add to compositor by default |
| GUI applications | Iced | Conventional native application UI candidate | Validate before standardizing |
| File watching | notify | Configuration/resource watching | Only if event-driven reload is needed |
| Property testing | proptest | Layout/state-machine testing | Development dependency |

## Selected for the first workspace (manifest constraints)

- `smithay = 0.7.0` with `default-features = false` and `backend_winit`, `wayland_frontend`, `renderer_gl` enabled.
- `calloop 0.14`, directly used to register the listening socket and Wayland display source.
- `clap 4.5` (derive), `ctrlc 3.4`, `tracing 0.1`, `tracing-subscriber 0.3` (env-filter).
- `serde 1.0`, `toml 0.8`, and `thiserror 2.0` in `aurora-core`.
- No Tokio, libinput/udev, libseat, DRM/GBM, Vulkan, XWayland, or client-toolkit dependencies in this milestone.

Smithay 0.7.0 upstream declares Rust 1.80.1 as its minimum. The workspace records that version as its MSRV floor and uses the stable channel. `backend_winit` provides the nested backend; `wayland_frontend` enables the compositor protocols; `renderer_gl` enables the GLES rendering path. The committed `Cargo.lock` pins the resolved transitive versions; CI validates the dependency graph and workspace build.

## Compositor-specific considerations

Smithay provides building blocks, not a complete desktop environment. Aurora still owns the policy for window management, scene composition, input bindings, and user experience.

Likely system-level integration requirements include:

- Wayland client/server libraries.
- libxkbcommon for keyboard keymap handling.
- libinput for input device access.
- libudev for device discovery where used.
- DRM/KMS and GBM components for direct display backend.
- EGL/OpenGL ES support through the selected renderer/backend.
- libseat or logind integration for seat/session access.

These are system-library and distribution-package requirements, not all Rust crate dependencies. Their package names differ across distributions.

Use Smithay's documented renderer/backend path first. Do not add wgpu to the compositor merely because it is a modern GPU API. Add a second rendering abstraction only after a measured requirement and integration spike.

## Shell and application UI

### Shell

Start with a dedicated Wayland client using SCTK and the required Wayland protocols. Prototype:

- A background surface.
- A panel anchored to an output edge.
- A launcher/overlay surface.
- HiDPI scaling.
- Input focus and keyboard navigation.

Layer-shell is an extension, not a universal Wayland core guarantee. The Aurora compositor must implement the extension itself, and the shell should detect protocol availability.

### Conventional application windows

Iced is the current leading candidate for Settings and other standard applications because it offers a Rust UI model and renderer choices. Before adopting it across the project, test:

- Wayland-native startup and window behavior.
- HiDPI scaling and multi-monitor behavior.
- Keyboard navigation and accessibility.
- Text input and IME behavior.
- Startup memory and idle CPU.
- Renderer fallback behavior.
- Long-term API and maintenance suitability.

Do not assume a standard Iced application can create layer-shell surfaces without a custom integration path. Keep the shell client independent until that capability has been proven.

## Linux service integrations

| Feature | Preferred integration |
|---|---|
| Audio | PipeWire APIs and the installed session manager |
| Network | NetworkManager D-Bus |
| Bluetooth | BlueZ D-Bus |
| Notifications | freedesktop Notifications D-Bus interface |
| Power | UPower where available; kernel interfaces only where appropriate |
| Authorization | polkit |
| Session and seat | logind or supported seat-management service |
| Portals | xdg-desktop-portal and suitable backend |
| Application discovery | XDG desktop-entry conventions |
| MIME handling | shared-mime-info and XDG MIME associations |

Prefer maintained Rust bindings where suitable. If a binding is immature or does not expose a required API, isolate the integration behind a small adapter crate.

## Dependency rules

1. Every production dependency needs a named responsibility.
2. Prefer maintained upstream projects and stable APIs.
3. Avoid duplicate frameworks doing the same job.
4. Keep optional features disabled unless required.
5. Audit native system-library requirements and distribution packaging impact.
6. Record the reason for adding a heavy dependency.
7. Review transitive dependency licenses and vulnerability advisories.
8. Keep Cargo.lock committed for reproducible application builds.
9. Update dependencies deliberately and run the full test suite.
10. Do not add an async runtime to the compositor without an explicit design decision.

## Upstream references

- [Smithay](https://github.com/Smithay/smithay)
- [Smithay API documentation](https://docs.rs/smithay/latest/smithay/)
- [Smithay backend documentation](https://docs.rs/smithay/latest/smithay/backend/)
- [SCTK](https://github.com/Smithay/client-toolkit)
- [SCTK shell module](https://docs.rs/smithay-client-toolkit/latest/smithay_client_toolkit/shell/index.html)
- [Iced](https://github.com/iced-rs/iced)
- [zbus](https://github.com/dbus2/zbus)
- [calloop](https://github.com/Smithay/calloop)
- [PipeWire](https://pipewire.org/)
- [NetworkManager](https://networkmanager.dev/)
- [BlueZ](http://www.bluez.org/)
- [freedesktop.org specifications](https://specifications.freedesktop.org/)

The [eb63866 Fedora package build](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807824/job/152718181602) resolved **vte291-gtk4-devel-0.84.1-1.fc44.x86_64**, VTE 0.84.1 and GTK 4.22.5. The package transaction built and installed it; that particular run later failed in a test observer during portal dialog destruction, not VTE resolution. VTE availability on other distributions or releases is not implied.
