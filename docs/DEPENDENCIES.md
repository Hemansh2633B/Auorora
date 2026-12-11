# Aurora Dependencies and Technology Choices

## Status and policy

This is a dependency plan, not a Cargo manifest. Exact crate versions, feature flags, MSRV requirements, and system package names must be validated when implementation begins.

The upstream references were checked on 2026-12-11. They can change; use the latest compatible stable releases at implementation time, commit Cargo.lock for application/workspace builds, and document any version constraints.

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
