# What is in the Plasma Desktop reference checkout?

Reference: [`KDE/plasma-desktop` v6.8.4, `01c1dbab35ac4c89d0235ef0420924f2c8b0f6ad`](https://github.com/KDE/plasma-desktop/tree/01c1dbab35ac4c89d0235ef0420924f2c8b0f6ad). This is a source-to-contract index, **not** a list of shipped Aurora features. Read the linked [parity inventory](PLASMA_FEATURE_PARITY.md) for status and acceptance criteria and the [roadmap](PLASMA_PARITY_ROADMAP.md) for sequencing. One component can contribute to several contracts. In particular an activity is not a workspace, a list of windows is not a task grouping engine, and minimizing all windows is not peeking at the desktop.

## Applets and containments

| Reference directory | Contracts | Behavior to preserve or design independently |
|---|---|---|
| `applets/activitypager` | W03 D04 D05 | Switch persistent activity contexts, not just workspace numbers. |
| `applets/dwellclicker` | I14 | Choose a dwell action and cancel pending clicks with motion; needs a reviewed seat policy. |
| `applets/icontasks` | W02 T01 T02 | Compact icon-only presentation of the same task model. Retain accessible names. |
| `applets/keyboardlayout` | I03 | Display and select the active keyboard layout; confirm compositor readback. |
| `applets/kicker` | W01 L02 L03 L04 | Cascading menu/dashboard, category sorting, favorites, history and opt-in search sources. |
| `applets/kickoff` | W01 L01 L03 L05 | Keyboard-first application and places views; persist ordering, support pinned/open state. |
| `applets/kimpanel` | I04 | Candidate lists and input-method status; never send password input to an unrelated widget. |
| `applets/minimizeall` | W24 | Minimize a batch, remembering which windows this action actually changed. |
| `applets/pager` | W03 D01 D02 | Name/number display, layout orientation, wrapping and optional current-screen window previews. |
| `applets/showActivityManager` | D04 D05 | A distinct entry point to create, switch, stop and remove activities. |
| `applets/showdesktop` | W11 D09 | Reveal the desktop temporarily; restore focus and stacking. |
| `applets/taskmanager` | W02 T01 T02 T03 T04 T05 | Group, filter, order and pin tasks; attention, audio and hover actions must target stable IDs. |
| `applets/trash` | W23 U01 | Open the real trash, report its state, and confirm emptying; no separate trash database. |
| `applets/window-list` | T01 T03 T04 | Menu of actual windows with configurable order, scope and minimized state. |
| `containments/desktop` | P08 W18 W19 | Canvas placement and folder-backed icons; preserve selection, positions, sort, previews and filtering. |
| `containments/folder` | W19 U01 | Folder view is usable as a containment, not just a Files launch button. |
| `containments/panel` | P01 P02 P03 P04 P05 P06 P07 | Stable widget order independent of their processes; panel sizing, visibility and anchored layout. |
| `toolboxes/paneltoolbox` | P06 | Explicit edit mode, keyboard access and a recoverable way out. |
| `layout-templates/org.kde.plasma.desktop.defaultPanel` | P11 | Offer a usable starting set; Aurora expands it to typed built-in widgets. |
| `layout-templates/org.kde.plasma.desktop.emptyPanel` | P11 | A panel can have zero widgets without ceasing to be a panel. |
| `layout-templates/org.kde.plasma.desktop.appmenubar` | W22 | Global menu requires a supported exporter and focused-app identity. A dock preset is **not** a global menu. |

## Desktop shell and tools

| Reference directory | Contracts | Behavior to preserve or design independently |
|---|---|---|
| `desktoppackage/contents/activitymanager` | D04 D05 | Manage activity lifecycle separately from window placement. |
| `desktoppackage/contents/applet` | P07 P09 | Loading, configuration-required, compact/expanded and failure states. |
| `desktoppackage/contents/configuration` | P03 P06 A02 A08 | Panel ruler, layout controls, wallpaper, containment actions, widget settings and shortcuts. |
| `desktoppackage/contents/explorer` | P07 P09 P10 | Search widget catalogue, inspect instances, replace an alternative in place and uninstall safely. |
| `desktoppackage/contents/views` | P01 P06 P08 | Per-screen desktop and panel views; distinguish preview/edit from normal input. |
| `desktoppackage/contents/updates` | P06 A08 | Version migrations that preserve existing layouts; Aurora uses validated Rust transactions, not update scripts. |
| `desktoppackage/contents/lockscreen` | S11 A06 | Clock/media visibility is a privacy decision. A fullscreen shell window is not a secure locker. |
| `desktoppackage/contents/logout` | S11 A14 | Confirm and cancel logout/power transitions using the session authority. |
| `imports/activitymanager` | D04 D05 | Reusable context model shared by multiple views. No QML import ABI in Aurora. |
| `emojier` | U10 | Search categories and names; skin tones, recents, zoom, copy and keyboard invocation. |
| `runners/keys` | L12 I01 | Search registered global actions by name and invoke a known action, not an executable string. |
| `runners/kwin` | L09 U04 | Offer bounded compositor diagnostics. Do not expose the KWin scripting console or an equivalent eval endpoint. |
| `runners/plasma-desktop` | L09 U04 | Discover shell diagnostics without offering arbitrary code execution. |
| `attica-kde` | P09 P10 | Discover optional content only after publisher identity, compatibility and permissions can be enforced. |
| `kaccess` | I09 I13 I14 I15 | Modifier notifications, keyboard filters, bell alternatives and accessible control of input. |
| `kded/screenreader` | I15 S13 | Start/stop an external screen reader without duplicate instances; manual spoken tests required. |
| `knetattach` | S02 U01 | Create a remote folder connection using a maintained filesystem provider and credential store. |
| `solid-device-automounter/kcm` | S09 | Configure per-device attach/login policies; distinguish known and unknown media. |
| `solid-device-automounter/kded` | S09 S13 | React to actual device events and provider turnover; mounting remains authorized by the system. |
| `solid-device-automounter/lib` | S01 S09 | One device identity/policy model shared by preferences and service. |
| `sddm-theme` | A06 U12 | Login appearance is display-manager-specific. Preserve Pixel World; don't install a greeter theme or change GDM as a side effect. |
| `kconf_update` | A08 | Migrate old settings once and preserve unrelated data, backups and rollback. |

## Settings source modules

| Reference directory | Contracts | Behavior to preserve or design independently |
|---|---|---|
| `kcms/access` | I09 I10 I11 I13 I14 I15 | Visible/audible bell, color correction, invert, dwell, sticky/slow/bounce keys, mouse keys, shake cursor and zoom. |
| `kcms/activities` | D04 D05 | Context-specific settings and lifecycle. |
| `kcms/baloo` | L07 A12 | Scope and exclude indexed folders; no mandatory Baloo service. |
| `kcms/dateandtime` | A09 W04 | Timezone, clock and time synchronization; privileged changes go through the service. |
| `kcms/desktoppaths` | A12 W19 | Display and edit user directories without losing files or assuming English path names. |
| `kcms/gamecontroller` | I08 | Test devices and opt into input emulation; do not invent axes or buttons. |
| `kcms/kded` | A14 S13 | Distinguish available, enabled and running background services. |
| `kcms/keyboard` | I03 | Layout list/variants, model/options, repeat/delay, NumLock, layout visualization and per-context switching. |
| `kcms/keys` | I01 I02 | Action discovery, shortcut conflicts, assignment and import/export. |
| `kcms/ksmserver` | A14 S11 | Login restoration, exclusions and logout confirmation. |
| `kcms/ksplash` | A06 | Preview splash appearance without running third-party startup code. |
| `kcms/landingpage` | A07 A02 I12 | Common settings, theme/schedule and motion preferences with deep links. |
| `kcms/libkwindevices` | I05 I06 I07 I08 | Shared device capability model, not an Aurora dependency on KWin. |
| `kcms/mouse` | I05 | Handedness, acceleration and supported pointer behavior. |
| `kcms/qtquicksettings` | U12 | Qt Quick engine selection is deliberately inapplicable. Diagnose the actual Aurora renderer instead. |
| `kcms/recentFiles` | L04 A12 | Retention duration, per-application allow/deny and clearing history without deleting documents. |
| `kcms/runners/krunner` | L01 L06 | Placement, prior-query retention and history behavior. |
| `kcms/runners/plasmasearch` | L06 L07 | Enable and configure search providers independently. |
| `kcms/solid_actions` | S09 | Associate authorized actions with real removable devices; no command evaluation in the compositor. |
| `kcms/spellchecking` | A09 | Language and dictionary availability, including explicit missing-provider state. |
| `kcms/tablet` | I08 | Stylus buttons, calibration and association with a display. |
| `kcms/touchpad` | I06 I07 | Tap, drag, scroll, disable/re-enable and provider capabilities. |
| `kcms/touchscreen` | I07 | Map a physical touch device to the correct output. |
| `kcms/workspaceoptions` | A12 I05 I07 I12 | Click/drag behavior, selection clipboard, tablet mode and on-screen feedback. |

## Audit and scope

Reproduce with a **separate** checkout; no upstream source is needed to build Aurora:

```sh
git clone --depth 1 --branch v6.8.4 https://github.com/KDE/plasma-desktop.git /tmp/plasma-desktop-reference
python3 scripts/audit-plasma-reference.py /tmp/plasma-desktop-reference
# For the per-setting worklist (source path, upstream setting name, contract IDs):
python3 scripts/audit-plasma-reference.py /tmp/plasma-desktop-reference --settings
```

At this pin the audit reports **67 mapped component directories, 38 schemas and 248 named configuration entries**. The first Aurora slice implements data-only panel presets, empty bars, real edge gaps and in-place built-in widget replacement. The app menu bar, downloadable templates and untrusted runtime widgets are not shipped.

The checker reads tracked Git objects at the pinned revision. It checks component coverage and contract references, then enumerates named KConfig entries from XML, including the lockscreen and device policy files. A key is a research lead, not an instruction to reproduce KDE's schema. Behaviors implemented solely in QML/C++ or external services cannot be counted by counting keys.

`appiumtests/` contributes test ideas (real panel focus, task labels, folder operations, launcher and logout); `doc/` and `po/` cover handbooks and localization. `design/` includes historical proposals, not a release contract. CMake, license/reuse metadata, MIME defaults, shell metainfo and branding are integration material, not widgets. The compositor, most search providers, Discover, the full tray, notifications, capture and remote access **do not live entirely in this checkout**; their acceptance gates remain in the broader inventory. No KDE source, scripts, translations, themes or art ship with these changes.
