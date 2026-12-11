# Aurora

**A minimal, Rust-native Linux desktop environment built around Wayland.**

Aurora is a planned, modular desktop environment for Linux. The project aims to combine a purpose-built Wayland compositor, a lightweight desktop shell, system integration services, and a small set of native utilities.

> **Project status: architecture and planning**
>
> This repository currently contains project documentation and the existing GPL-3.0 license. The architecture, dependency choices, directory layout, milestones, and performance figures in these documents are proposals and targets. They are not evidence that the corresponding software has already been implemented or benchmarked.

## Vision

Aurora should feel quiet, predictable, responsive, and efficient. Its visual language is intentionally minimal: a restrained panel, uncluttered desktop, keyboard-first launcher, clear settings, and subtle optional effects.

The project is not intended to replace the Linux kernel, graphics drivers, or established Linux service infrastructure. It will integrate with those components rather than reimplement them.

## At a glance

| Area | Direction |
|---|---|
| Language | Rust |
| Platform | Linux |
| Display protocol | Wayland-first |
| Compositor foundation | Smithay |
| Event loop | calloop in the compositor |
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
| [Architecture decisions](docs/DECISIONS.md) | Recorded decisions and trade-offs |
| [Contributing](CONTRIBUTING.md) | Contribution expectations |

## Proposed workspace

The intended Cargo workspace is modular. See [Architecture — Repository layout](docs/ARCHITECTURE.md#repository-layout) for the proposed tree. The directories and crates are not all present yet.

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

- [Smithay](https://github.com/Smithay/smithay) — Rust building blocks for Wayland compositors.
- [Smithay documentation](https://docs.rs/smithay/latest/smithay/) — compositor APIs.
- [Smithay Anvil](https://github.com/Smithay/smithay/tree/master/anvil) — feature-rich reference compositor.
- [Smithay Client Toolkit](https://github.com/Smithay/client-toolkit) — utilities for Wayland clients.
- [SCTK layer-shell documentation](https://docs.rs/smithay-client-toolkit/latest/smithay_client_toolkit/shell/index.html) — desktop surfaces such as panels and backgrounds.
- [Iced](https://github.com/iced-rs/iced) — candidate Rust GUI toolkit for conventional applications.
- [freedesktop.org specifications](https://specifications.freedesktop.org/) — desktop interoperability specifications.

## License

This repository already contains the GNU General Public License, version 3.0. Preserve it unless the project owner explicitly decides otherwise. Contributions are expected to be compatible with GPL-3.0.
