<p align="center">
  <img src="branding/aurora-wordmark.svg" alt="Aurora — Polar Light" width="760">
</p>

<p align="center"><strong>A pixel-world desktop environment.</strong><br>Rust-native · Wayland-first · Modular Linux desktop environment</p>

# Aurora 1.0.0 release candidate

Aurora is an experimental Wayland desktop for Linux. It combines a Rust/Smithay compositor, a replaceable shell, and small graphical applications. You can try the file desktop in a window without switching logins, or install only Files, Terminal or System Monitor on Fedora.

**Candidate status:** `1.0.0-rc.1` focuses on the everyday desktop: [choose your wallpaper and colors](docs/PERSONALIZATION.md), arrange [panels and widgets](docs/PANEL_SYSTEM.md), and save changes to your own profile. It is **not yet a stable release**. See [the release gates](docs/ROAD_TO_1.0.md) and [capability matrix](docs/PLASMA_FEATURE_PARITY.md).

| Choose | What runs | What this demonstrates |
|---|---|---|
| Nested preview (start here) | Winit hosts the compositor inside your current desktop. SCTK is the default shell; choose GTK for file icons, a calendar, task menus and graphical workspace controls. | Real Wayland app workflows, not DRM scanout or physical laptop-key delivery. |
| Experimental native session | The same compositor uses libseat, libinput and single-card atomic DRM/KMS on a local seat. The shell and apps remain separate clients. | Requires suitable hardware and authorization. Keep a fallback login; installing the descriptor does not select it by default. |

The compositor owns focus, tiling, snap/restore, outputs and shortcut dispatch. GTK is **not** embedded in it. Settings requests profile changes and service operations; it does not own the seat. See [architecture](docs/ARCHITECTURE.md) for the boundaries and [keyboard diagnostics](docs/INPUT_DIAGNOSTICS.md) for the difference between an F-key, a firmware action and a service shortcut.

## Try the GTK desktop without changing your login

From a Linux graphical session with the [build dependencies](docs/FEDORA_INSTALLATION.md#build) installed, run this **as your normal user** from the checkout:

```bash
# Keep preview files separate from your real desktop folder.
preview_files=$(mktemp -d -- "$HOME/aurora-preview-files.XXXXXXXX")
AURORA_DESKTOP_DIR="$preview_files" AURORA_GTK_SHELL=1 \
  scripts/run-integrated-preview.sh --config examples/desktop.toml
```

The preview opens **one host window with two virtual outputs**. Press **Super+D**, type `Aurora Files`, then press **Enter**. Right-click empty space on the GTK desktop and choose **New Folder**; the resulting folder is in `$preview_files`. Stop the supervisor with **Ctrl+C** in the starting terminal. The preview’s private runtime and profile are disposable; the files you created are not. This is not a filesystem sandbox. Set `AURORA_GTK_SHELL=0` to try SCTK instead.

## Install on Fedora

If you have a repository containing matching Aurora candidate RPMs, `sudo dnf install aurora-desktop-suite` installs the experimental login and apps. If you have local RPMs instead, use the [local installation command](docs/FEDORA_INSTALLATION.md#install-the-suite). Installing only Files, Terminal or System Monitor does **not** require installing a login session. The `aurora-desktop-session` split, not the base package, adds the login chooser entry. Keep your current desktop available for [recovery](docs/NATIVE_SESSION.md).

## Everyday components

| Component | Responsibility |
|---|---|
| `aurora-core` and `aurora-compositor` | One window manager and Smithay/calloop event loop for focus, layout, seat input and output configuration. GTK is not in the compositor. |
| `aurora-shell` and `aurora-gtk-shell` | Separate Wayland clients for the panel, background and launcher. The GTK shell handles file icons and desktop menus. |
| Welcome, Settings, Files, Terminal and System Monitor | Rust/GTK applications. Settings edits a validated per-user profile. Terminal uses VTE. |
| Session services | Integrate with existing Linux services for audio, networking, Bluetooth and power. An unavailable provider is not a working device control. |

See the [usability audit](docs/USABILITY_AUDIT_0.9.md) for the starting point and the [0.9 qualification matrix](docs/QUALIFICATION_0.9.md) for evidence. A nested screenshot does not qualify physical outputs, and AT-SPI checks do not replace manual Orca testing.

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

The [Pixel World identity guide](docs/BRAND_IDENTITY.md) describes the palette and artwork, including the [Welcome icon](icons/hicolor/scalable/apps/org.aurora.Welcome.svg). See the [hicolor naming and installation contract](icons/README.md) when adding an application.

## Development

From the checkout, after installing the [build prerequisites](docs/FEDORA_INSTALLATION.md#build), run as your normal user:

```sh
cargo build --locked --no-default-features -p aurora-compositor  # Winit only
cargo build --locked --workspace                                # full native-enabled workspace
python3 scripts/check-doc-links.py
```

[User guide](docs/USER_GUIDE_0.9.md) · [Application catalogue](docs/APPLICATIONS.md) · [Documentation index](docs/README.md) · [Development and tests](docs/DEVELOPMENT.md) · [Contributing](CONTRIBUTING.md)

**Limits:** no general multi-GPU, universal Fn-lock, haptic control or Aurora screen locker. A green nested test does not establish suspend recovery, physical output quality or screen-reader usability. See the [limitations register](docs/KNOWN_LIMITATIONS.md) before relying on the native login.

Licensed under [GPL-3.0-only](LICENSE).

**Qualification:** the [0.10 ledger](docs/QUALIFICATION_0.10.md) records historical revisions only. See [Road to 1.0](docs/ROAD_TO_1.0.md) for the sixteen acceptance gates for this candidate. Hardware and manual Orca results require operators; a green nested run does not qualify a laptop.
