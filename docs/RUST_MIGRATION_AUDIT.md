# 0.3.3 installed-path audit

**Historical baseline.** These results and design notes refer to the revisions discussed below. For current behavior and test evidence see [architecture](ARCHITECTURE.md) and [0.9 qualification](QUALIFICATION_0.9.md).

The base inspected for this change is merged `5e3ffcb`. This table follows RPM install sources, symlinks, D-Bus names and supervisor resolution; `.py` alone does not establish runtime use.

| Split | 0.3.3 execution paths | Change from 0.3.2 |
|---|---|---|
| base | `/usr/bin/aurora-{compositor,shell}`; Bash nested, integrated and native session launchers plus sourced libexec session services | Smithay/calloop and SCTK unchanged; source preview resolves native Settings too |
| config | `/usr/libexec/aurora-{configd,config-check}`; Settings1 activation starts configd | Unchanged, no interpreter or external validator in the daemon |
| settings | `/usr/bin/aurora-settings` → `/usr/libexec/aurora/aurora-settings`; sibling `display-editor`, `aurora-clipboard`, `aurora-status` | Settings now ELF. GTK3 entry, audio, provider, pairing, style, profile-client modules no longer installed |
| portal | `/usr/libexec/aurora-portal` via backend activation or private supervisor | Native GTK4/zbus backend; distribution frontend retains grants |
| notifications | `/usr/libexec/aurora-notifications` from supervisor; desktop entry calls `gdbus …Show` | Native GTK4 layer-shell service |
| xwayland | `/usr/libexec/aurora-xwayland` starts authenticated Xwayland/satellite and checks readiness via xdpyinfo | Native supervisor; optional external tools |
| ui-common | No new package | Old Python helpers removed on 0.3.2 upgrade |

The other desktop entries start Settings, clipboard, or the staged native session. There are no first-party systemd units. Twelve production workspace members: the executable crates above (config-check belongs to aurora-core), shared GTK `aurora-ui`, and GTK-independent `aurora-system-services` (also provides status). No GTK or Tokio runtime added to Smithay. Python below `services/` is reference code now. Tests, including `session-actions.py` and installed-preview/installed-payload drivers, and source-only `scripts/{native-report,sample-native-resources}.py` are not installed. The old entry points' imports are itemized below. Current limits and observed test levels are in [the migration matrix](MIGRATION_TEST_RESULTS.md).

## Historical 0.3.1 inventory

Baseline: `99de138` (merged 0.3.1). This is an inventory of the predecessor, not a claim that all rows have migrated. The four baseline Actions runs 48846736064, 48846735978, 48846735974 and 48846735114 passed. Classification uses file contents, launch paths and the Fedora `%install`/`%files` lists, not extensions. There are no first-party systemd units: Settings1 and the portal backend have D-Bus activation files. Notifications, panel status and the X adapter are session children. PyQt5 is a **test client only**.

## Production entry points and modules at baseline

| Source | Responsibility / boundary | Rust replacement and parity risk | Existing oracle |
|---|---|---|---|
| `settings/aurora-configd` | Session `org.aurora.Settings1`, 64 KiB TOML; calls sibling Rust validator, revision SHA-256, flock, fsync + rename, explicit backup recovery | Rust service linking aurora-core directly. High: preserve raw bytes/comments and hash, not just parsed values. | settings.py, profile-faults.py |
| `settings/aurora-settings` | GTK3 notebook and revision-aware TOML edits; delegates devices to provider modules; no KMS authority | GTK4 app with native accessible controls; avoid changing untouched values/comments. High. | settings-window.py, system-pages.py |
| `settings/display-editor` | GTK3 controls; inherited fd 0 Unix datagram, list/try/keep/revert + preview sequence; no public bus method | Rust GTK4 capability client. High: fd lifetime and editor death trigger rollback. | nested/display_settings.py |
| `settings/aurora-status` | NM, UPower proxies and compact audio snapshot; four bytes on inherited stream, sent on change | Native provider monitor. Medium: unknown state is not zero. | system-pages.py, nested desktop |
| `settings/clipboard_history.py` | Focused GTK4/GDK selection reads, explicit Keep, sensitive MIME filter, optional private JSON, count/byte/deadline bounds | Rust GTK4 ordinary client, never a global recorder. High: ownership change during async read. | history.py |
| `settings/audio.py` | Worker subscribes to pactl/PipeWire pulse endpoint, bounded JSON, validates object serials, volume/default/mute | Rust cancellable mixer outside GUI loop; not a new audio server. High: removal/reuse of index. | test-audio.sh |
| `settings/providers.py` | Unique system bus owners; NM, BlueZ, UPower and login1; generational snapshots, timeout/denial, inhibitor fd | Rust owner-scoped adapters; verify against disposable buses. High. | system-pages.py |
| `settings/pairing.py` | BlueZ Agent1 and confirmation dialog, no default agent, no automatic trust | Rust scoped Agent1. High: pending dialog and owner destruction. | system-pages.py |
| `settings/profile_client.py` | Watches Settings1 and Changed, reads TOML asynchronously; forgets old owner | Shared typed client, generation/cancellation. Medium. | live services + private Settings1 |
| `settings/style.py` | Reads design.toml, applies GTK3 CSS without replacing high contrast | Shared GTK4 UI tokens, no shell/compositor GTK dependency. Medium. | GTK window and AT-SPI tests |
| `notifications/aurora-notifications` | GTK3 layer-shell center/toast; `org.freedesktop.Notifications`, private center toggle, ordered bounded volatile history. Origin-scoped actions | Rust layer-shell GTK client; do not advertise actions without destination-scoped delivery. High. | notifications.py, soak.py |
| `portal/aurora-portal` | GTK3 FileChooser/appearance implementation behind real xdg-desktop-portal, frontend unique owner, imported parent, per-request Close, deadlines | Rust zbus + GTK4 with tested Wayland parent import. High: no sandbox grants or capture in backend. | portal-client.py, portal-restart.py |
| `x11/aurora-xwayland` | Cookie/authority, pathname and abstract sockets, listenfd, private DISPLAY, XWM process group, death/EOF/restart | Rust Linux supervisor (not an XWM rewrite). High: private fd inheritance, authentication and orphan cleanup. | nested/x11*.py |

### Observed imports (including deferred imports)

- `services/notifications/aurora-notifications`: collections (OrderedDict), datetime (datetime), gi, gi.repository (Gio, GLib, Gtk, GtkLayerShell), pathlib (Path), profile_client (Preferences), re, style (install_style), sys
- `services/portal/aurora-portal`: gi, gi.repository (GdkWayland), gi.repository (Gio, GLib, Gtk), os, pathlib (Path), profile_client (Preferences), style (install_style), sys
- `services/settings/audio.py`: asyncio, contextlib, gi.repository (GLib, Gtk), json, os, shutil, threading
- `services/settings/aurora-configd`: concurrent.futures (ThreadPoolExecutor), fcntl, gi.repository (Gio, GLib), hashlib, os, pathlib (Path), stat, subprocess, tomllib
- `services/settings/aurora-settings`: audio (Mixer), gi, gi.repository (Gio, GLib, Gtk, Gdk), platform, providers, style (install_style), tomlkit
- `services/settings/aurora-status`: audio (Mixer), gi, gi.repository (Gio, GLib), os, signal
- `services/settings/clipboard_history.py`: gi, gi.repository (Gdk, Gio, GLib, Gtk), json, os, pathlib (Path), profile_client (Preferences), stat, sys, tempfile
- `services/settings/display-editor`: gi, gi.repository (GLib, Gtk), socket
- `services/settings/pairing.py`: gi.repository (Gio, GLib, Gtk)
- `services/settings/profile_client.py`: gi.repository (Gio, GLib), tomllib
- `services/settings/providers.py`: gi.repository (Gio, GLib, Gtk), os, pairing (Pairing)
- `services/settings/style.py`: gi, gi.repository (Gtk), pathlib (Path), profile_client (Preferences), tomllib
- `services/x11/aurora-xwayland`: contextlib, os, pathlib (Path), secrets, select, shutil, signal, socket, stat, struct, subprocess, sys, time

## Not installed as services

- `tests/nested/desktop_session.py` — test harness.
- `tests/nested/display_settings.py` — test harness.
- `tests/nested/drag_scenario.py` — test harness.
- `tests/nested/gtk_drag.py` — test harness.
- `tests/nested/gtk_selection.py` — test harness.
- `tests/nested/interaction.py` — test harness.
- `tests/nested/qt_window.py` — test harness.
- `tests/nested/scenario.py` — test harness.
- `tests/nested/supervisor.py` — test harness.
- `tests/nested/workspaces.py` — test harness.
- `tests/nested/x11.py` — test harness.
- `tests/nested/x11_incr.py` — test harness.
- `tests/nested/x11_receive.py` — test harness.
- `tests/services/history.py` — test harness.
- `tests/services/notifications.py` — test harness.
- `tests/services/portal-client.py` — test harness.
- `tests/services/portal-restart.py` — test harness.
- `tests/services/profile-faults.py` — test harness.
- `tests/services/settings-window.py` — test harness.
- `tests/services/settings.py` — test harness.
- `tests/services/soak.py` — test harness.
- `tests/services/system-pages.py` — test harness.
- `scripts/native-report.py` — optional diagnostic tooling.
- `scripts/sample-native-resources.py` — optional diagnostic tooling.

Development tooling: Python one-liners in workflow failure-report formatting and shell test drivers, including the virtual mixer fixture. No standalone Python development tool outside the enumerated paths. `run-native-session.sh` invokes the sampler only when its optional source-tree diagnostic file and output directory are present. `run-nested-session.sh` **does** use Python in production: urllib percent-encoding of the private session bus path. Source preview copies configd plus validator, registers the portal backend, links Settings/history. The installed preview instead uses split-package paths. Debug compositor/shell helpers use source paths; release uses libexec. Changing only an RPM spec would leave a second runtime under test.

Baseline dependencies: config subpackage contains shared Python modules, settings needs Gtk3/Gtk4 + tomlkit, portal GTK3, notifications GTK3 + gtk-layer-shell, xwayland the interpreter; optional UI packages depend on config. No Python is linked into Smithay/SCTK. Removing Python from a single ELF does not make the whole installation Python-free. A pure-Rust daemon should shed interpreter/validator startup; GTK4/Rust or zbus may add shared pages and executor threads. Compare process PSS and round trips on the same host rather than projecting savings.

New comparison-only Python in 0.3.2: `tests/reference/aurora-configd-031.py` (reference daemon), `tests/services/history-runtime.py` (external selection owner/AT-SPI), `tests/services/settings-runtime.py` (external profile editor driver). None is installed. For the changing mapping of source to actual RPM payload see [runtime policy](PYTHON_RUNTIME_POLICY.md).

Additional uninstalled harnesses: `cross-login.py` (two activated owners sharing a profile), `status-runtime.py` (fixed packet/restart oracle), `gtk4-device-pages.py` (external accessible device confirmation), `installed-preview.py` and `installed-payload.py` (Fedora installed environment and execution targets), all under `tests/services/`. `scripts/compare-services.sh` uses Python only as an offline test-result reader.
