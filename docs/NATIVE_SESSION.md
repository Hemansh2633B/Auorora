# Experimental login on Fedora

The base RPM still works without registering a login. From a matching Aurora RPM repository the full install is **`sudo dnf install aurora-desktop-suite`**. This is not a Fedora distribution package. For a local build see [Fedora installation](FEDORA_INSTALLATION.md). Only `aurora-desktop-session` owns `/usr/share/wayland-sessions/aurora-experimental.desktop`. It installs neither a display manager nor a system default.

Sign out, select **Aurora (experimental DRM session)** in the login chooser and sign in as your ordinary user. Do not run the native session inside another desktop, over SSH or with sudo. The supervisor requires an owned 0700 login runtime, a local active session or local VT, and libseat access. It waits for its own compositor's first KMS readiness message and checks the Wayland and control sockets before starting dependents. D-Bus and audio remain session services. GTK is opt-in; `AURORA_GTK_SHELL=0` forces basic SCTK, `1` forces GTK. Neither setting changes the login manager.

A failed shell is retried without restarting the compositor or app processes. A compositor exit disconnects Wayland clients; unsaved work is **not** recovered. From a working VT or other desktop, repair your profile via Settings/Restore backup or change `[shell] client = "sctk"` in a valid profile. Select your previous desktop when logging back in. Review DNF's proposed removals before `sudo dnf remove aurora-desktop-session`; removing the suite metapackage alone need not remove its dependencies. Real GDM launch, suspend and multi-output scanout: NOT RUN.

Before trying the chooser, check ownership with `rpm -qf /usr/share/wayland-sessions/aurora-experimental.desktop` and confirm another login is available. If startup fails, select that login again rather than changing `/dev/dri` or `/dev/input` permissions. Use [Fedora installation](FEDORA_INSTALLATION.md#verify-the-session-and-helper-paths) to distinguish a missing package from a seat authorization failure.

## Missing controls in a login started from the checkout

Start `scripts/run-native-session.sh` from an active local VT, as the login user; starting `aurora-compositor` alone does not start the desktop. The source supervisor builds Settings, configd, the status reader and the hotkey worker. It exposes **Aurora Settings** in the launcher for that session only and reuses any existing Settings1 owner on the login bus. It does not install desktop entries under your home, replace system services, or grant device permissions. Restart the session after updating the checkout.

Press **Super+D**, search for **Aurora Settings**, then use **Audio**, **Network**, or **Keyboard**. If the page is present but the device is not, distinguish the missing provider from a missing app:

| Control | Non-mutating check from a terminal inside the native session |
|---|---|
| Speaker volume | `pactl info` should reach the login user's PipeWire-Pulse server. A source build does not install `pactl` (Fedora: `pulseaudio-utils`). |
| Wi-Fi | `nmcli radio wifi` checks NetworkManager’s radio state; a hardware block is not cleared by software. The Wi-Fi key is unbound by default. |
| Keyboard illumination | In Settings → Keyboard use **Check laptop controls**. A UPower keyboard-backlight level is required; display brightness and RGB lighting are different interfaces. |
| Function row | `aurora-session-info --input` should report `Native service worker: true`. Use **Test a physical function key…** in Settings → Keyboard to distinguish an ordinary F-key from an XF86 media key or no reported key; close the recorder before testing the action. |

For a failure report, include only the affected page's status, the worker true/false line, and the recognized function key (if any). No raw key trace, SSID, system log dump or root access is needed.
