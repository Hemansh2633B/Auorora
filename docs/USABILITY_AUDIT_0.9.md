# Everyday desktop audit — merged 0.8 baseline

Starting tree: `6969acfcecacda7d02797108e8586a21c7fd38d0` on main (PR #13 head `8f42b67`). Source inspection; not a new physical login observation. “Usable” below denotes an existing user-facing path, not endorsement of every driver or accessibility scenario.

| Journey | Classification at baseline | Evidence, user impact and next change |
|---|---|---|
| Select Aurora at login | Implemented, not exposed | `packaging/fedora/aurora.spec` installs the session descriptor under `aurora/staging`, invisible to GDM. Add a separately removable session package; never edit login defaults. |
| First login | Missing | `scripts/run-native-session.sh` waits for compositor readiness then starts a shell; no Welcome client, shell chosen via environment. Add a skippable setup and profile choice. |
| Wallpaper and desktop files | Partial | `aurora-gtk-shell/src/main.rs::head` creates a layer window with a Picture, no desktop directory, monitor or icon view. Attach GIO-backed UI to the background, outside compositor. |
| Find and launch apps | Partial | GTK chooser uses GIO; `aurora-shell/src/apps.rs` has separate discovery; split RPMs mean a launcher button can point at an absent app. Add suite dependency closure and installed checks. |
| Icons and running apps | Partial | `chooser.rs` and shell state expose tasks; no persistent pinned app strip. Desktop entries rely on generic theme names. Ship per-package hicolor assets. |
| Switch/manage windows | Partial | `aurora-core/src/{desktop,floating,layout,workspace}.rs`, compositor `state/management.rs`, `tests/nested/{interaction,workspaces}.py`. Focus, geometry and layout already have an owner. Extend validated operations, not a second manager. |
| Secondary clicks | Partial | `state.rs` routes normal input to clients. `aurora-files/src/main.rs` exposes toolbar operations; background has no menu. Add client widgets and keyboard invocation, not a global pointer shortcut. |
| Mouse and touchpad | Partial | `backend/drm/input.rs` applies supported libinput settings on add; `state/interaction.rs` owns grabs. No complete gesture lifecycle. Never synthesize gestures from pointer motion. |
| Keyboard configuration | Partial | `aurora-settings/src/fields.rs`, `aurora-core/src/native.rs`: XKB and repeat preferences; no keyboard backlight service UI. Discover actual LED/UPower capability first. |
| Physical input turnover/haptics | Hardware-dependent | Device hold and seat tests in `aurora-core/src/native.rs` are policy tests. No haptic output mechanism in dispatcher. No hardware PASS from simulation. |
| Manage files/volumes | Partial | `aurora-files/src/{manager,listing,transfer,clipboard}.rs` and `tests/apps/session.py`: async directory snapshots, paging, safe local operations; desktop has none of these affordances. Reuse Files for complex operations. |
| Personalization | Partial | `aurora-ui`, Settings Appearance and `session-services.sh` provide theme/profile and wallpaper selection; no coordinated first-run flow. |
| Workspaces/displays | Partial | Existing layout manager, private display editor and `backend/drm/atomic.rs`; `tests/nested/display_settings.py`. Do not replace card owner. Missing user-managed persistent workspace names. |
| Notifications/clipboard | Implemented and usable | `aurora-notifications`, `aurora-clipboard`, `tests/services/{notifications,history-runtime}.py`; bounded histories, optional services. Expose entry points without logging private content. |
| Device services | Hardware-dependent | `aurora-system-services/src/{audio,network,bluetooth,power}.rs`, Settings devices and `tests/services/system-pages.py`. Service availability and authorization matter. |
| Session actions | Partial | `tests/services/session-actions.py` exercises login1 on a fake bus. Don't implement lock as a shell overlay; distinguish actual sleep from policy tests. |
| Failure and recovery | Partial | Supervisors bound shell restarts; `tests/nested/supervisor.py`, installed preview tests. A compositor failure disconnects Wayland clients. Keep a separate recovery login. |
| Keyboard-only desktop | Partial | `aurora-core/src/bindings.rs`, GTK panel keyboard focus, launcher and chooser. Desktop icons/context actions and workspace management not keyboard workflows today. |
| Accessibility | Partial | `tests/apps/shell_review.py`, `tests/services/installed-gtk-shell.py`, `docs/SHELL_ACCESSIBILITY_TESTING.md`: both output rectangles and focus observed under Xvfb. Manual Orca separate. |
| Installation and upgrade | Partial | `fedora.yml`, `installed-payload.py`, `aurora-config-service/src/store.rs`; split apps, locked RPMs and preserved user config. Provide one suite, retain base-only install and verify upgrade from merged 0.8. |

## Integration order and evidence

1. Install/remove suite and session independently on Fedora; verify actual Exec/TryExec targets, no GDM configuration edits, unchanged interpreter restrictions. Test both shells after readiness.
2. Resolve the desktop directory safely, render bounded monitored file metadata, and exercise private synthetic directories. Desktop data is user-owned; never trust arbitrary desktop files as registered launchers.
3. Extend task and workspace operations in compositor/core first, then expose in clients. Respect client-side decorations. Run nested interaction, output and focus scenarios.
4. Add capability-gated peripherals, Welcome and Settings; test absent services, permissions and turnover. Do not enable unsupported switches.
5. Compare exact-head installed pixels, accessibility, object/resource counts and matched long workloads against 0.8, not current main by name. Real GDM, physical input/display, haptics, backlight, and Orca have not been exercised in this environment.
