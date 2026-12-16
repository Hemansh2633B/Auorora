# Configure panels in Aurora

Open **Aurora Settings → Panels**, `aurora-settings Panels`, or **Desktop → Edit panels** in the GTK panel menu. The editor operates on a draft. Add or remove a panel, enter the compositor's connector name (or `*`), pick an edge and size, then arrange widgets with **Earlier**, **Later**, **Remove widget** and **Add …**. The widget type selector replaces a control in place: its ID and position stay the same, while settings specific to the old type are discarded. Only kinds not already on the panel are offered. A clock can be set to 12-hour display. Lock prevents accidental edits/removal in the editor; it is not a security boundary. Unlock before restoring defaults. Use **Save for next login** to commit, **Reload profile** to abandon the draft. The ordinary profile backup/restore controls remain available. Both shells apply panel layout changes after a successful default-profile transaction. Other login settings may still require restarting the session. If Settings1 disappears or returns an invalid profile, the shell keeps its last valid layout. A session launched with explicit `--config FILE` intentionally keeps that file's layout rather than following the default Settings1 profile.

**Editing a layout:** Use **Duplicate panel** to start from an existing layout with a new panel ID. **Move panel earlier/later** changes profile order without swapping through a locked neighbor. Search **Available widgets** by name or purpose. These changes use the same draft and Save/Reload flow as presets; duplicating a panel does not bypass the per-output limit on Save.

**Starting layouts:** **Add panel** creates a standard bottom bar. **Add empty panel** creates a real, reserved bar with no widgets; use the Add widget controls to populate it. **Add floating dock** creates a centered 320-pixel bottom overlay with a 12-pixel edge gap, launcher, tasks and clock. **Add quick-access panel** includes the launcher, Files, Terminal, System Monitor, Clipboard History, Trash, Battery and Minimize/Restore All. Each expands to normal editable profile data with a new ID; no script runs and none of these buttons writes until Save. Use **Remove panel** rather than removing all its widgets if the goal is to release the reserved space.

Try the [two-panel example](../examples/panels.toml) in an isolated nested session:

```sh
AURORA_GTK_SHELL=1 scripts/run-integrated-preview.sh --config "$PWD/examples/panels.toml"
# After closing that session, repeat with AURORA_GTK_SHELL=0.
```

The first virtual output gets a top launcher and right clock rail; the second has no panel. A missing connector remains configured, not silently reassigned to the primary. Use `aurora-session-info --compositor-only` from a terminal inside Aurora to inspect actual `work=`, committed layer rectangles, anchors and zones. Surface mapping is not evidence of visible hardware scanout.

| Profile field | Meaning and bounds |
|---|---|
| `schema_version = 2`, `[[shell.panels]]` | Ordered panel definitions. Up to 8 definitions, no more than 4 matching any one head. An explicit empty list is allowed; Super+D still opens the launcher. |
| `id`, `output` | Unique panel ID, 1–48 ASCII letters/digits/`-`/`_`. Connector name in the same alphabet, or wildcard `*`. Never persist a Wayland object ID. |
| `edge`, `thickness` | `top`, `bottom`, `left`, `right`; logical pixels 24–128. GTK requisitions may increase the surface's actual minimum. GTK reserves the **actual** thickness, not a nominal height. |
| `length`, `align` | 0 fills the edge; otherwise 64–4096 logical pixels. `center` by default. `start`/`end` require a fixed-length overlay: a corner anchor does not identify one exclusive edge in the supported protocol. |
| `inset` | Gap from anchored edges, 0–64 logical pixels (default 0). A full-width inset bar leaves gaps at both ends; a centered dock leaves a gap only at its attached edge. A reserved bar accounts for its gap in the usable area. |
| `visibility`, `style` | `reserve` subtracts the committed zone from usable space. `overlay` reserves zero space. `chrome` and `accent` use Aurora theme colors. Overlay is not intelligent hide. |
| `widgets`, `locked` | Ordered typed records (see [Widget API](WIDGET_API.md)). Lock is an editor convenience. |

### Migration and recovery

Reading a v1 or unversioned file does **not** rewrite it. Both shells project its existing `panel_edge` and `panel_height` to one full-width panel per output. SCTK keeps the classic painter on this path. A panel edit upgrades the saved document to v2 with explicit records; unrelated fields are retained. In v2, explicit records take precedence and the two legacy controls are disabled. `config.toml.bak` contains the previous bytes. Invalid proposals, stale revisions, unsupported widget kinds or invalid dimensions must not change the working file. Reload after another writer wins. Older binaries do not understand schema 2: restore the v1 backup before downgrading.

### Differences and open work

GTK uses actual GTK controls, a calendar, live profile reconciliation and a text SNI item menu if a watcher is available. SCTK draws configured widgets into its existing bounded SHM surfaces; pointer activation opens the launcher, task chooser or settings section. It has no AT-SPI widget tree, tray UI or equivalent calendar popup. Clock uses UTC on SCTK, local time on GTK. In GTK, **Super+F10** enters panel navigation on the active output. **F6** and **Shift+F6** cycle panels in profile order; **Tab** moves within a panel and **Escape** leaves navigation. Removing the selected panel falls back to the first remaining panel; removing the last one releases the request. No global F6 binding is installed. SCTK panel keyboard traversal, desktop widget placement, autohide, intelligent hide, opacity and independent profile switching are **not complete**. No DRM or device access is granted to a widget.
