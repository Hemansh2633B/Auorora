# Start an Aurora session

Choose the **integrated preview** to try the desktop and apps, the **nested session** to work on the compositor and shell, or the **native session** to evaluate a physical seat. Run all three as your normal user.

## Integrated preview: try the desktop

Follow the [preview instructions](../README.md#try-the-gtk-desktop-without-changing-your-login). The integrated preview starts a private session bus and uses temporary configuration, state, and data directories. With the GTK shell selected, you can try the file desktop, search for **Aurora Terminal** with **Super+D**, and edit your appearance in Settings. The preview does not isolate your filesystem: use a disposable desktop folder when experimenting with file operations.

## Nested session: run the shell in a host window

From a graphical session with the [build dependencies](FEDORA_INSTALLATION.md#build) installed, run from the checkout:

```sh
scripts/run-nested-session.sh --config examples/desktop.toml
```

The example provides two virtual outputs inside one host window. The supervisor creates a private directory under `XDG_RUNTIME_DIR`, starts the compositor on a new Wayland socket, and starts the selected shell. The checkout supervisor also builds Terminal and stages its launcher in that private directory. A Fedora **base-only** install uses installed desktop entries instead; install the [Terminal package](TERMINAL.md) if needed.

- **Connect another client:** copy both `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR` assignments printed by the supervisor. Setting only the display name is not sufficient.
- **Choose the configuration:** `--config FILE` pins the shell to that file. Without it, Aurora reads `$XDG_CONFIG_HOME/aurora/config.toml` (normally `~/.config/aurora/config.toml`), or uses defaults if the file is absent. Unlike the integrated preview, the plain nested session does not create a disposable profile.
- **Inspect or stop the session:** the supervisor prints the directory containing `compositor.log` and `shell.log`. Press **Ctrl+C** in the host terminal to stop the preview and remove its temporary runtime. Set `AURORA_PREVIEW_LOG_DIR` to a private directory before startup if you need to retain component logs.
- **Recover from a shell exit:** the supervisor retries the shell up to three times. An application can survive a shell restart; a compositor restart disconnects Wayland clients.

## Wallpaper and login applications

**Session artwork** picks one of three original landscapes at login. Every output uses that choice, including after a shell restart. Select a particular landscape, a personal photo, or **Solid color** in [Settings → Appearance](PERSONALIZATION.md) to override it. If the selected image cannot be loaded, Aurora uses the configured background color.

Nested previews do not run host login entries. For a native login, [Startup Applications](AUTOSTART.md) explains which XDG entries are eligible, how Aurora avoids launching them twice, and how to inspect the outcome.

## Native session: evaluate physical hardware

Read [native session and recovery](NATIVE_SESSION.md) and [hardware preconditions](HARDWARE_VALIDATION.md) first. `aurora-compositor --backend drm --diagnose` is read-only. Starting the DRM session is not: it acquires a seat and changes the display mode. Keep a working fallback login. For Fedora package ownership and chooser behavior, see [Fedora installation](FEDORA_INSTALLATION.md).

For unattended nested checks rather than an interactive session, use the [development guide](DEVELOPMENT.md) and the [Rust CI workflow](../.github/workflows/ci.yml).
