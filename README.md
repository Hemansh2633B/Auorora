# Aurora

**A minimal, Rust-native Linux desktop environment built around Wayland.**

Aurora is a modular desktop environment for Linux, built around a purpose-built Wayland compositor, a lightweight desktop shell, system integration services, and native utilities.

> **Project status: early implementation (0.0.4 nested prototype)**
>
> The repository contains a two-crate Rust workspace and a Smithay-based nested compositor. It supports floating, master-stack and monocle layouts on nine persistent workspaces, plus XDG popup trees and interactive move/resize. Press **Super+Space** to change layout and **Super+1–9** to switch workspaces. See [Window management](docs/WINDOW_MANAGEMENT.md) for bindings and a tiling configuration. [Compositor testing](docs/COMPOSITOR_TESTING.md) describes the native-client checks and their framebuffer evidence. This remains an early prototype, not a desktop login session. See [Implementation status](docs/IMPLEMENTATION_STATUS.md) for verification details and limitations.

## Build and run the prototype

On Linux, install stable Rust and the native dependencies documented in [Implementation status](docs/IMPLEMENTATION_STATUS.md). Then run:

```sh
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p aurora-compositor -- --backend winit
```

Run Aurora inside an existing X11 or Wayland graphical session. It logs an auto-selected Wayland socket name; set `WAYLAND_DISPLAY` to that name in a second terminal to connect a test client. For repeatable headless validation run `scripts/test-nested-compositor.sh`. This prototype does not include a desktop shell, direct DRM/KMS support, or broad application compatibility. Do not use it as a login session yet.

## Vision

Aurora should feel quiet, predictable, responsive, and efficient. Its visual language is intentionally minimal: a restrained panel, uncluttered desktop, keyboard-first launcher, clear settings, and subtle optional effects.

The project is not intended to replace the Linux kernel, graphics drivers, or established Linux service infrastructure. It will integrate with those components rather than reimplement them.

## At a glance

| Area | Direction |
|---|---|
| Language | Rust |
| Platform | Linux |
| Display protocol | Wayland-first |
| Compositor foundation | Smithay 0.7.0 (selected Winit nested backend) |
| Event loop | calloop for Wayland socket/client dispatch |
| Desktop shell | Separate Wayland client |
| Native application toolkit | Iced is the leading candidate; validate before committing |
| System integration | D-Bus, PipeWire, NetworkManager, systemd/logind |
| Configuration | Versioned TOML files and typed runtime settings |
| Visual direction | Minimal, compact, keyboard-first |
| Repository license | GPL-3.0 (preserve the existing LICENSE) |

## Main components

- **Compositor:** owns the Wayland display, client surfaces, input routing, output management, rendering, focus, and window-management policy.
- **Desktop shell:** provides the background, panel, launcher, overview, quick settings, and notification presentation as separate Wayland client processes.
- **Session manager:** starts the session components, monitors their health, and coordinates orderly shutdown.
- **Settings service:** validates, stores, and publishes user settings.
- **System integrations:** connect to existing Linux services for audio, networking, Bluetooth, power, and authorization.
- **Native utilities:** settings, file manager, terminal, and system monitor, developed as independent applications.

## Documentation

| Document | Purpose |
|---|---|
| [Architecture](docs/ARCHITECTURE.md) | Component boundaries, runtime model, IPC, and data flow |
| [Roadmap](docs/ROADMAP.md) | Phases, deliverables, and acceptance criteria |
| [Dependencies](docs/DEPENDENCIES.md) | Rust crates, system libraries, and dependency policy |
| [Performance](docs/PERFORMANCE.md) | Measurement methodology and proposed budgets |
| [Compatibility](docs/COMPATIBILITY.md) | Wayland protocols, Linux integration, and hardware scope |
| [Security](docs/SECURITY.md) | Threat model and security requirements |
| [Development](docs/DEVELOPMENT.md) | Local workflow, testing, and contribution process |
| [Implementation status](docs/IMPLEMENTATION_STATUS.md) | Implemented source, dependencies, validation gaps, and next steps |
| [Architecture decisions](docs/DECISIONS.md) | Recorded decisions and trade-offs |
| [Contributing](CONTRIBUTING.md) | Contribution expectations |

## Current workspace

The workspace currently contains only `crates/aurora-core` (configuration and pure window-policy types) and `crates/aurora-compositor` (the nested Wayland compositor executable). Future crates remain proposals; see [Architecture — Repository layout](docs/ARCHITECTURE.md#repository-layout).

## Development principles

1. **Stability before polish.** A reliable compositor and session take priority over effects and visual refinement.
2. **Use existing Linux services.** Integrate with PipeWire, NetworkManager, BlueZ, polkit, logind, and desktop portals where appropriate.
3. **Keep failure domains small.** The shell, settings, notifications, and utilities should be restartable without restarting the compositor.
4. **Prefer standard protocols.** Implement established Wayland and freedesktop interfaces before creating project-specific protocols.
5. **Measure before optimizing.** All memory and latency claims must be backed by repeatable benchmarks.
6. **Do not run the compositor as root.** Use logind or an appropriate seat-management implementation.
7. **Keep the compositor event loop lean.** Smithay/calloop handles compositor events; async runtimes belong primarily in independent services.

## Initial performance ambition

The initial target is an idle session with a combined persistent-process proportional set size (PSS) of at most **220 MiB** on a defined reference machine. This is an engineering target, not a measurement or guarantee. The benchmark conditions and exclusions are specified in [Performance](docs/PERFORMANCE.md).

## Current non-goals

- Replacing the Linux kernel, DRM drivers, Mesa, PipeWire, NetworkManager, BlueZ, or systemd.
- Shipping a new Linux distribution.
- Implementing an X11 desktop session.
- Building a web browser or a full office suite.
- Adding complex animations before frame pacing and power behavior are reliable.
- Promising compatibility with every GPU and device before a hardware test matrix exists.

## Upstream references

- [Smithay v0.7.0 source](https://github.com/Smithay/smithay/tree/v0.7.0) — published upstream release pinned in `crates/aurora-compositor/Cargo.toml`.
- [Smithay v0.7.0 API documentation](https://docs.rs/smithay/0.7.0/smithay/) — version-matched compositor APIs.
- [Smithay source archive in this repository](https://github.com/Hemansh2633B/Auorora/blob/main/smithay-master.zip) — the supplied source snapshot identifies upstream commit [`18f064c`](https://github.com/Smithay/smithay/commit/18f064c34da9d5d4aa32f0ba44408e5934f2475c) (2026-12-09). It was opened and consulted as source/reference material; Aurora continues to build against the published v0.7.0 crate, not a vendored copy of this moving-branch snapshot.
- [Smithay Anvil at the archived snapshot](https://github.com/Smithay/smithay/tree/18f064c34da9d5d4aa32f0ba44408e5934f2475c/anvil) — upstream reference compositor consulted for backend and API patterns; Aurora’s window policy is its own.
- [Smithay Client Toolkit](https://github.com/Smithay/client-toolkit) — utilities for Wayland clients.
- [SCTK layer-shell documentation](https://docs.rs/smithay-client-toolkit/latest/smithay_client_toolkit/shell/index.html) — desktop surfaces such as panels and backgrounds.
- [Iced](https://github.com/iced-rs/iced) — candidate Rust GUI toolkit for conventional applications.
- [freedesktop.org specifications](https://specifications.freedesktop.org/) — desktop interoperability specifications.

## License

This repository already contains the GNU General Public License, version 3.0. Preserve it unless the project owner explicitly decides otherwise. Contributions are expected to be compatible with GPL-3.0.
