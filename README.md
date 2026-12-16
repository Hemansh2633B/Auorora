<p align="center">
  <img src="branding/aurora-wordmark.svg" alt="Aurora — Polar Light" width="760">
</p>

<p align="center"><strong>A pixel-world desktop environment.</strong><br>Rust-native · Wayland-first · Modular Linux desktop environment</p>

[Brand identity](docs/BRAND_IDENTITY.md) · [Application icons](icons/README.md)

## Native application icon family

<table>
  <tr>
    <td align="center"><img src="icons/hicolor/scalable/apps/org.aurora.Aurora.svg" width="72" alt="Aurora"><br><sub>Aurora</sub></td>
    <td align="center"><img src="icons/hicolor/scalable/apps/org.aurora.Files.svg" width="72" alt="Files"><br><sub>Files</sub></td>
    <td align="center"><img src="icons/hicolor/scalable/apps/org.aurora.Terminal.svg" width="72" alt="Terminal"><br><sub>Terminal</sub></td>
    <td align="center"><img src="icons/hicolor/scalable/apps/org.aurora.SystemMonitor.svg" width="72" alt="System Monitor"><br><sub>System Monitor</sub></td>
    <td align="center"><img src="icons/hicolor/scalable/apps/org.aurora.Settings.svg" width="72" alt="Settings"><br><sub>Settings</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="icons/hicolor/scalable/apps/org.aurora.Display.svg" width="72" alt="Display"><br><sub>Display</sub></td>
    <td align="center"><img src="icons/hicolor/scalable/apps/org.aurora.Clipboard.svg" width="72" alt="Clipboard"><br><sub>Clipboard</sub></td>
    <td align="center"><img src="icons/hicolor/scalable/apps/org.aurora.Notifications.svg" width="72" alt="Notifications"><br><sub>Notifications</sub></td>
    <td align="center"><img src="icons/hicolor/scalable/apps/org.aurora.Compositor.svg" width="72" alt="Compositor"><br><sub>Compositor</sub></td>
    <td align="center"><img src="icons/hicolor/scalable/apps/org.aurora.Portal.svg" width="72" alt="Portal"><br><sub>Portal</sub></td>
  </tr>
</table>

## Aurora visual identity

Aurora's native applications and session components share the **Pixel World** identity: dark RPG-style menus, crisp 8-bit silhouettes, violet and cyan highlights, and original pixel-art symbols. The repository includes the standalone mark, wordmark and hicolor SVG application icons. The native launcher renders the same app artwork when the system SVG loader is available.

## 0.9 development · everyday desktop (draft)

[User guide](docs/USER_GUIDE_0.9.md) · [usability audit](docs/USABILITY_AUDIT_0.9.md) · [Fedora session and recovery](docs/NATIVE_SESSION.md) · [qualification status](docs/QUALIFICATION_0.9.md). The suite adds an optional login, not a replacement for your working desktop. GTK remains opt-in. Historical sections below refer to their respective versions.

## 0.8 development (experimental)

[Architecture](docs/ARCHITECTURE_0.8.md) · [transactional display configuration](docs/MULTI_OUTPUT_TRANSACTIONS.md) · [qualification](docs/QUALIFICATION_0.8.md) · [known limitations](docs/KNOWN_LIMITATIONS.md). The native backend uses one atomic KMS card owner. It is not physically qualified. The Fedora login entry remains staged and GTK shell selection remains opt-in.

## 0.5 development

The [0.5 development preview](docs/GTK4_SHELL.md) stages a GTK4 interactive shell behind `AURORA_GTK_SHELL=1`. See the [virtual display transaction and native limitations](docs/MULTI_OUTPUT_TRANSACTIONS.md) before testing outputs.
See the [0.5.0 candidate qualification table](docs/QUALIFICATION_0.5.md) for installed Fedora, accessibility and physical hardware evidence.


## 0.4 application suite · development

[Aurora Files](docs/FILES.md), [Terminal](docs/TERMINAL.md), and [System Monitor](docs/SYSTEM_MONITOR.md) run as separate native GTK4 applications. Each has an optional Fedora package. Use Alt+Tab to cycle the active output’s workspace tasks and `aurora-session-info` for a passive login report. See the [application gates and current limits](docs/APPLICATION_TESTING.md). This is not a hardware-qualified release.

## 0.3.3 native desktop integration · development

The optional Fedora Settings package now launches a Rust GTK4 client. The compositor, shell, Settings1, display editor, clipboard history, notification center, file chooser, status reader and Xwayland supervisor remain separate native executables. No production UI helper needs the old Python `ui-common` package. This is an implementation change, **not release sign-off**: see the [qualification matrix](docs/MIGRATION_TEST_RESULTS.md), [package inventory](docs/RUST_MIGRATION_AUDIT.md) and [interpreter policy](docs/PYTHON_RUNTIME_POLICY.md).

## 0.3.1 reliability preview

The [reliability audit](docs/RELIABILITY_AUDIT.md) records what changed from main; the [compatibility matrix](docs/COMPATIBILITY_MATRIX.md) separates exercised toolkit and service paths from untested ones. Use the [release checklist](docs/RELEASE_CHECKLIST.md) before promoting this development build. Winit remains the default; physical display recovery and sandbox document grants are not qualified.

## 0.3 desktop integration · development, not a release

Aurora remains a Rust/Smithay compositor with a separate SCTK shell. Optional desktop clients add [authenticated X11](docs/XWAYLAND.md), [clipboard and drag-and-drop](docs/CLIPBOARD.md), a [notification center](docs/NOTIFICATIONS.md), [file chooser and appearance portals](docs/PORTALS.md), and [Settings](docs/SETTINGS.md). Settings talks to [PipeWire](docs/AUDIO.md), [NetworkManager](docs/NETWORK.md), [BlueZ](docs/BLUETOOTH.md), [UPower and logind](docs/POWER.md); none is reimplemented inside the compositor. See the [service architecture](docs/DBUS_ARCHITECTURE.md) and [tested scope](docs/IMPLEMENTATION_STATUS.md). **No screenshot or ScreenCast grant is implemented.**

Try the distribution-installed optional components on an isolated bus with `aurora-integrated-preview --config /usr/share/aurora/examples/desktop.toml`. The in-tree equivalent is `scripts/run-integrated-preview.sh`; both use a disposable XDG profile and session bus. This isolates application preferences, not access to the system bus or other user files. See [Fedora packages](docs/FEDORA_INSTALLATION.md). Normal Winit preview and native diagnostics remain available without the integration packages. Use **Super+Shift+D** for a session-only reversible display preview; the display manager entry remains staged.

## 0.2.0-beta development · experimental native backend

The default is still **Winit**. The optional direct backend uses one seat-managed DRM card, one GBM swapchain per physical output and libinput. It shares the existing Wayland desktop shell and window policy. **No physical GPU/display combination is release-qualified**; do not replace your working login session. Start with `cargo run --locked -p aurora-compositor -- --backend drm --diagnose` (read-only). See [native backend](docs/NATIVE_BACKEND.md), [Fedora build/install](docs/FEDORA_INSTALLATION.md) and [hardware validation](docs/HARDWARE_VALIDATION.md).

**A minimal, Rust-native Linux desktop environment built around Wayland.**

Aurora is a modular desktop environment for Linux, built around a purpose-built Wayland compositor, a lightweight desktop shell, system integration services, and native utilities.

## 0.1.0-alpha · nested desktop preview

Start Aurora **inside** an existing Linux graphical session as a normal user:

```sh
scripts/run-nested-session.sh --config examples/desktop.toml
```

This opens one Winit host window containing **two virtual Wayland outputs**, each with a background, panel and independent application layout. Click a workspace number or use **Super+1–9**. **Super+Space** cycles floating/master-stack/monocle. Click **Aurora** or press **Super+D**, type an application name and press Enter. **Super+O** moves the focused window between outputs. Ctrl+C in the starting terminal shuts down the preview. This preview never opens physical DRM or input devices.

[Setup and client environment](docs/SESSION_STARTUP.md) · [Output model](docs/OUTPUTS.md) · [Layer policy](docs/LAYER_SHELL.md) · [Shell and control](docs/DESKTOP_SHELL.md) · [Measurements](docs/PERFORMANCE.md)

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

## Project direction (not all implemented)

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

The workspace contains `aurora-core` (configuration and pure policy), `aurora-compositor` (Smithay/calloop Winit server) and `aurora-shell` (independent SCTK SHM client).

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
- [Historical upstream research revision](https://github.com/Smithay/smithay/commit/18f064c34da9d5d4aa32f0ba44408e5934f2475c) — not vendored or built.
- [Smithay Anvil at the archived snapshot](https://github.com/Smithay/smithay/tree/18f064c34da9d5d4aa32f0ba44408e5934f2475c/anvil) — upstream reference compositor consulted for backend and API patterns; Aurora’s window policy is its own.
- [Smithay Client Toolkit](https://github.com/Smithay/client-toolkit) — utilities for Wayland clients.
- [SCTK layer-shell documentation](https://docs.rs/smithay-client-toolkit/latest/smithay_client_toolkit/shell/index.html) — desktop surfaces such as panels and backgrounds.
- [Iced](https://github.com/iced-rs/iced) — candidate Rust GUI toolkit for conventional applications.
- [freedesktop.org specifications](https://specifications.freedesktop.org/) — desktop interoperability specifications.

## License

This repository already contains the GNU General Public License, version 3.0. Preserve it unless the project owner explicitly decides otherwise. Contributions are expected to be compatible with GPL-3.0.
