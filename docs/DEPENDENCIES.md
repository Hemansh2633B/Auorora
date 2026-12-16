# Dependencies and provider availability

Build with **current stable Rust**. The workspace declares edition 2021 and `rust-version = "1.80.1"`; that declaration is not a successful minimum-toolchain build of the lockfile. Use [the manifests](../Cargo.toml), [lockfile](../Cargo.lock) and [Fedora build dependency script](../.github/scripts/fedora-build-deps.sh), not a historical package list. Winit-only builds omit native DRM/libseat/libinput linkage; a full workspace still includes GTK4, gtk4-layer-shell, GIO and VTE. The compositor itself does not link GTK.

| Interface | Needed for | Missing, denied or disconnected |
|---|---|---|
| Existing graphical host, EGL/GL, XKB | Winit preview and keyboard translation | No host window without a reachable display. Use a graphical login; Xvfb/software EGL in tests isn't scanout. |
| libseat (logind or authorized seatd), udev, DRM/GBM, libinput | Native acquisition, connector inventory, output and input | No authorized active seat means no native desktop. Removal/pause invalidates hardware state; don't change node permissions. |
| User D-Bus and Settings1 | Shared preferences and bounded profile transactions | GUI can report unavailable/stale profile; an activation file isn't proof of a running owner. |
| login1 and polkit | Local session checks, authorized panel brightness and power operations | Denial is a failed operation, not a successful zero/off. Use the distribution's authorization agent. |
| UPower | Battery data and keyboard illumination | No usable keyboard-light object/range: no level slider. Multiple keyboards are not independently addressable through this control. |
| PipeWire-Pulse and `pactl` | Mixer/default endpoints, volume and mic mute | A missing/stale endpoint isn't muted or silent by inference. Select a valid endpoint and recheck. |
| MPRIS | Media transport | No capable player: no transport success. Deterministic selection prefers a capable playing player. |
| NetworkManager / BlueZ | Network and Bluetooth pages/actions | Show current provider capabilities; loss invalidates device actions. Wi-Fi software enable cannot undo hardware rfkill. |
| Desktop portal frontend + optional Aurora backend | Public file chooser and settings interface | Do not substitute a direct backend call for user approval. No Aurora screencast or remote-desktop portal. |
| Existing screen locker | Optional lock binding | No provider means no real lock; Aurora does not draw a substitute. |
| XWayland and xwayland-satellite | Optional rootless X11 path | Native Wayland clients do not require it; unsupported X11 behavior is not a Wayland failure. |

See [audio](AUDIO.md), [network](NETWORK.md), [Bluetooth](BLUETOOTH.md), [power](POWER.md) and [XWayland compatibility](XWAYLAND_COMPATIBILITY.md) for tested operations. The shipped `.service` files are **D-Bus activation descriptors**, not systemd user units. The supervisors start the compositor/shell; installing a portal descriptor neither replaces another login's services nor selects a default desktop.
