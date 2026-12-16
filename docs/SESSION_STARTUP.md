# Start a nested desktop

For the current Fedora chooser entry, first-run behavior and fallback login, see [native session](NATIVE_SESSION.md) and [Welcome](FIRST_RUN.md). Earlier startup contracts follow.

## 0.4 lifecycle

The notifications supervisor waits for the exact child PID to own its bus name, logs attempts/exits, retains an existing owner, and caps attempts at four. TERM stops the worker and child. Set `AURORA_PREVIEW_LOG_DIR` to opt into retaining component logs outside the disposable runtime. User applications are not restarted on close. `aurora-session-info` probes the live compositor and bus without starting optional services.

## Session wallpaper

Starting a nested preview or native session picks one JPEG or PNG at random from the bundled `wallpapers/` collection (`/usr/share/aurora/wallpapers` in the Fedora base RPM). All outputs show that image, scaled to fill and cropped at the center without stretching. Resizing, changing workspace, or restarting the shell keeps the same choice. Starting a new session draws again; consecutive sessions can pick the same image. If no usable image is available, the shell paints the configured `shell.background` color.

## Experimental native startup

`aurora-compositor --backend drm --diagnose` is read-only. For an actual modeset, leave the existing graphical desktop alone and start from an active local Linux VT using `scripts/run-native-session.sh --config examples/native.toml`. This is a different supervisor from Winit: it preserves the login runtime, acquires a seat, waits for its child's first completed scanout before starting the shell and does not set a host display. See [Fedora installation](FEDORA_INSTALLATION.md), [session lifecycle](SESSION_LIFECYCLE.md) and [hardware preconditions](HARDWARE_VALIDATION.md).

In a normal graphical Linux user session, install the native dependencies listed in [Development](DEVELOPMENT.md) and run:

```sh
scripts/run-nested-session.sh --config examples/desktop.toml
```

The supervisor builds the locked workspace binaries, creates a **new private subdirectory** under your existing `XDG_RUNTIME_DIR`, resolves the host Wayland socket before changing directories (or uses X11), then starts the compositor and a separate shell on the new display. It prints a command for connecting `weston-terminal` plus the nested runtime/log directory. Copy both environment assignments into the terminal where you launch a test client; changing `WAYLAND_DISPLAY` alone targets the wrong directory. Inspect `compositor.log` and `shell.log` there while the preview is running. If the shell process exits the supervisor retries it up to three times, then leaves the compositor and its application clients running. Ctrl+C stops both owned children and deletes only the temporary directory. Without `--config`, both executables read `$XDG_CONFIG_HOME/aurora/config.toml` (default `~/.config/aurora/config.toml`); an absent file uses built-in defaults. The bare compositor still works without the shell. Do not run as root or install this as a display-manager session.

For unattended checks on Ubuntu use the packages from [CI](../.github/workflows/ci.yml), including `xvfb`, `weston`, `xdotool`, `wayland-protocols`, Python Pillow and Mesa software EGL:

```sh
PYTHON=/usr/bin/python3 AURORA_IDLE_SECONDS=125 scripts/test-nested-compositor.sh
PYTHON=/usr/bin/python3 scripts/soak-nested-session.sh   # 1800s idle; max 3600
```

Set `AURORA_EVIDENCE_DIR` to keep host framebuffer PNGs and `AURORA_TEST_LOG_DIR` for logs. Temporary clients, display sockets and the Xvfb instance are not global services. A compositor restart disconnects ordinary Wayland clients; shell reconnect does not restore those applications.

## 0.11 native login applications

[Startup Applications](AUTOSTART.md) documents the post-shell worker, the systemd ownership decision, exact XDG and KDE rules, bounds and debugging. Session identity is `Aurora:X-Aurora` / `Aurora` / `wayland`; the descriptor still advertises `DesktopNames=Aurora;X-Aurora;`. The login's runtime, bus, XDG search roots and PATH remain authoritative. Nested previews never start host login entries.
