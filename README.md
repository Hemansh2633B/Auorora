# Aurora

![Aurora — Polar Light wordmark](branding/aurora-wordmark.svg)

**A Rust-native, Wayland-first Linux desktop environment.**

Aurora is a modular Linux desktop project built around a Rust/Smithay compositor, independent shell clients and standalone desktop applications. It is designed to work with existing Linux services and protocols rather than replacing the system's authorization, session or device-management infrastructure.

> **Development status:** the workspace declares `1.0.0-rc.1`. This is a development snapshot, not a stable 1.0.1 release. The [1.0.1 release-preparation guide](docs/RELEASE_1.0.1.md) records the remaining release decisions and evidence requirements. Do not treat a feature description, nested preview or CI build as proof of hardware qualification.

## Project at a glance

| Area | Components | Responsibility |
|---|---|---|
| Compositor | `aurora-core`, `aurora-compositor` | Wayland protocol handling, focus, window policy, workspaces, seat input and outputs. |
| Shell | `aurora-shell`, `aurora-gtk-shell` | Separate Wayland clients for panels, launcher, desktop and shell controls. |
| Applications | Files, Terminal, System Monitor, Settings and Welcome | Independent GTK applications for everyday desktop tasks. |
| Integration | Portals, profiles and session services | Connects to existing Linux services and exposes bounded user-session interfaces. |

Aurora has two distinct ways to run:

- **Nested preview:** Winit hosts Aurora in a window inside an existing graphical session. This is the recommended way to explore the project without changing your login.
- **Experimental native session:** the compositor uses a local seat and DRM/KMS backend. This requires suitable hardware and a recovery path. Installing a session descriptor does not make Aurora the default login.

The compositor owns window policy, focus and seat decisions. Shells and applications are separate clients; GTK is not embedded in the compositor. See [Architecture](docs/ARCHITECTURE.md) for the process boundaries.

## Try the GTK desktop without changing your login

Start from an existing Linux graphical session. Install the [build prerequisites](docs/FEDORA_INSTALLATION.md#build), then run the preview as your normal user from the repository checkout:

```bash
preview_files=$(mktemp -d -- "$HOME/aurora-preview-files.XXXXXXXX")
AURORA_DESKTOP_DIR="$preview_files" AURORA_GTK_SHELL=1 \
  scripts/run-integrated-preview.sh --config examples/desktop.toml
```

The preview opens one host window with two virtual outputs. Press **Super+D**, type **Aurora Terminal**, then press **Enter**. Right-click an empty area of the GTK desktop to open its context menu. Files created during the preview are stored in `$preview_files`.

Stop the preview with **Ctrl+C** in the terminal that launched it. The temporary runtime and profile are disposable; files in the preview directory are not. This preview is not a filesystem sandbox and does not isolate applications from the logged-in user.

For live wallpaper and panel changes, omit `--config examples/desktop.toml`; the explicit file pins the shell configuration. See the [first-session guide](docs/USER_GUIDE.md), [personalization guide](docs/PERSONALIZATION.md), and [Terminal troubleshooting](docs/TERMINAL.md#if-terminal-is-missing-from-superd).

Set `AURORA_GTK_SHELL=0` to try the SCTK shell instead.

## Installation

Aurora's Fedora packaging is experimental. It is not an official Fedora package, a supported Fedora spin or a replacement display manager. Keep a known-working desktop session available.

The [Fedora installation guide](docs/FEDORA_INSTALLATION.md) explains the package split, candidate verification, installation, upgrade and removal. Use RPMs built from the same commit; do not mix packages from different candidate builds. Installing standalone applications does not require selecting the Aurora login session.

## Build and verify

Use a current stable Rust toolchain, the committed lockfile and the native system dependencies described in the [development guide](docs/DEVELOPMENT.md) and [Fedora build instructions](docs/FEDORA_INSTALLATION.md#build).

```bash
# Winit-only compositor build
cargo build --locked --no-default-features -p aurora-compositor

# Full workspace build
cargo build --locked --workspace

# Documentation link validation
python3 scripts/check-doc-links.py
```

Run the relevant tests and CI workflows for the exact commit being reviewed. A successful build does not establish a working native login, readable physical scanout, suspend recovery, device support or screen-reader usability. See [testing and qualification](docs/README.md#release-preparation-and-qualification).

## Documentation

- [Documentation index](docs/README.md) — user, developer, architecture and release material.
- [First-session guide](docs/USER_GUIDE.md) — open an application, personalize the desktop, and return to your previous session.
- [Application catalogue](docs/APPLICATIONS.md) — installed applications and their boundaries.
- [Compatibility matrix](docs/COMPATIBILITY_MATRIX.md) — tested interfaces and known gaps.
- [Known limitations](docs/KNOWN_LIMITATIONS.md) — implementation, provider and validation boundaries.
- [Accessibility scope](docs/ACCESSIBILITY.md) — automated checks and the separate manual qualification work.
- [Security model](docs/SECURITY.md) — privilege, IPC, portal and session boundaries.
- [Contributing](CONTRIBUTING.md) — development expectations and review requirements.

## Release track

The current development version and release history are recorded in [the 1.0.1 preparation guide](docs/RELEASE_1.0.1.md). Release readiness is evidence-based: hardware, accessibility, packaging, security and recovery checks must be completed on the exact candidate. A version number or completed documentation pass is not a release sign-off.

## Current limitations

Aurora is still under development. Among the documented limits are experimental native DRM/KMS support, no published stable hardware support matrix, incomplete physical laptop-input validation, unavailable haptic actuation, limited portal coverage and incomplete manual assistive-technology qualification. These are not implied to be solved by the nested preview. Review the [limitations register](docs/KNOWN_LIMITATIONS.md) and [Road to 1.0](docs/ROAD_TO_1.0.md) before testing or installing the native session.

## License

Copyright © 2026 Himanshu Kant Chourasiya. Aurora is distributed under the **GNU General Public License v3.0 only**. See [LICENSE](LICENSE) for the license text and project copyright notice.
