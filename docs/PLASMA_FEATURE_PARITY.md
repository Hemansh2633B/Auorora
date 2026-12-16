# Desktop capability inventory

Reference: Plasma 6.8 generation. The [desktop tour](https://kde.org/plasma-desktop/) describes the families; the [Settings module catalogue](https://docs.kde.org/trunk_kf6/en/systemsettings/systemsettings/general.html), [activity semantics](https://docs.kde.org/stable_kf6/en/plasma-desktop/plasma-desktop/activities-interface.html) and [keyboard handbook](https://docs.kde.org/stable_kf6/en/plasma-desktop/plasma-desktop/shortcuts.html) describe user operations. In particular a containment is not just a group of windows. [6.6](https://kde.org/announcements/plasma/6/6.6.0/) adds OSK, grayscale and Slow Keys on Wayland; [6.7](https://kde.org/announcements/plasma/6/6.7.0/) adds per-screen desktops, mic testing and background apps; [6.8](https://kde.org/announcements/plasma/6/6.8.0/) adds dwell clicking, CPU affinity, virtual-screen resolution and remote clipboard. Reference behavior, not upstream code or artwork, is the target.

For the pinned source-component and per-setting audit, see [Plasma Desktop source reference](PLASMA_DESKTOP_REFERENCE.md).

**Counting:** one ID per acceptance contract, not one per marketing bullet. Baseline `6811d7bc0740b614ebe910f905b463eac78b5e16` plus Foundation A work. EQUIVALENT is scoped to the stated contract, not a hardware certification. PARTIAL identifies an existing implementation with gaps. BLOCKED means a prerequisite security or hardware decision is absent. Dependencies are contracts, not proposed compositor dependencies. R = Rust equivalent, S = service integration, X = optional extension, N = deliberate exclusion.

## Panels and containment

| ID | Plasma capability | Aurora equivalent | Status | Owner | Dependencies | Acceptance criteria |
|---|---|---|---|---|---|---|
| P01 | Multiple panels and per-monitor profiles | R: named layouts | PARTIAL | core + shells | layer-shell, Settings1 | Two outputs keep distinct layouts through restart and reverse reconnect. |
| P02 | Four edge geometry and independent thickness | R: panel roles | PARTIAL | core + shells | layer-shell, Settings1 | Maximized client respects actual top, bottom, left and right reservations. |
| P03 | Length, alignment, dock and floating margins | R: anchored surface | PARTIAL | core + shells | layer-shell, Settings1 | Short panel moves to each alignment without leaving stale work area. |
| P04 | Visibility, autohide and intelligent hide | R: reserve/overlay first | PARTIAL | core + shells | layer-shell, Settings1 | Reveal using keyboard or pointer without obscuring a modal dialog. |
| P05 | Style, opacity and background | R: Pixel World chrome | PARTIAL | core + shells | layer-shell, Settings1 | Per-panel settings survive theme change with readable controls. |
| P06 | Edit, lock, reset and multiple configurations | R: profile transactions | PARTIAL | core + shells | layer-shell, Settings1 | Add/remove/move/configure using only keyboard, cancel without writing. |
| P07 | Widget registry and persistent ordered instances | R: typed built-ins | PARTIAL | core + shells | layer-shell, Settings1 | Reject invalid ID, bound instance count, preserve order after reload. |
| P08 | Desktop containment, placement, rotation, resize | R: desktop icons only | PARTIAL | core + shells | layer-shell, Settings1 | Two independent widget placements survive output change. |
| P09 | Extension manifest, lifecycle, permissions, resource limits | X: isolated process | BLOCKED | core + shells | layer-shell, Settings1 | Refuse direct device access, recover from hung/crashed guest and remove grants. |
| P10 | Community distribution, upgrade and removal | X: reviewed manifests | BLOCKED | core + shells | layer-shell, Settings1 | Reject incompatible version before installing and roll back failed update. |
| P11 | Add a standard panel, empty panel or layout preset | R: typed presets, inset dock | PARTIAL | core + Settings + shells | P01, P03, Settings1 | Add via keyboard, configure the empty panel, verify the dock gap and actual work area in both shells, then reload. |

## Widget catalogue (panel and desktop placements are distinct)

| ID | Plasma capability | Aurora equivalent | Status | Owner | Dependencies | Acceptance criteria |
|---|---|---|---|---|---|---|
| W01 | Application Launcher and Application Menu | R: desktop-entry launcher | PARTIAL | shell clients | registry + provider snapshots | Choose compact/category presentation and activate by keyboard. |
| W02 | Task Manager and grouped Task Manager | R: compositor tasks | PARTIAL | shell clients | registry + provider snapshots | Group two windows, restore one by stable identity. |
| W03 | Workspace pager and Activity switcher | R: workspace control with per-pager number/name display; discrete wheel navigation and optional wrap | PARTIAL | shell clients | registry + provider snapshots | Switch workspace without changing activity and vice versa. |
| W04 | Digital clock, calendar, multiple zones and alternate calendars | R: GTK calendar | PARTIAL | shell clients | registry + provider snapshots | Compare zones and choose Vietnamese lunar or Bikram Sambat calendar. |
| W05 | System tray and notifications | S: notification center and GTK activation-only SNI menu | PARTIAL | shell clients | registry + provider snapshots | Open real tray actions separately from history. |
| W06 | Battery/power and battery health | S: UPower summary | PARTIAL | shell clients | registry + provider snapshots | Missing health remains unknown, never zero. |
| W07 | Volume, microphone and push-to-talk | S: PipeWire-Pulse mixer | PARTIAL | shell clients | registry + provider snapshots | Adjust current sink/source, confirm after replacement. |
| W08 | Network, Bluetooth and removable devices | S: NM/BlueZ pages | PARTIAL | shell clients | registry + provider snapshots | Toggle known radio and safely eject a real volume from panel. |
| W09 | Clipboard, desktop search and quick settings | R: history and launcher | PARTIAL | shell clients | registry + provider snapshots | Operate from panel without exposing history to third parties. |
| W10 | Weather | X: opt-in forecast | MISSING | shell clients | registry + provider snapshots | Choose location without tracking and show stale timestamp offline. |
| W11 | Show Desktop | R: compositor peek, both shell buttons and launcher | PARTIAL | core + compositor + shells | scene/focus filter | Toggle `peek_desktop` (default Mod+Ctrl+D) across outputs; restore prior stacking and focus without changing minimized state. Upstream drag-hover and session qualification outstanding. |
| W12 | CPU, RAM, swap, storage and network throughput graphs | R: Monitor sampler | PARTIAL | shell clients | registry + provider snapshots | Widgets share one sampler and skip invalid deltas. |
| W13 | GPU, VRAM percentage and temperature | S: driver data | MISSING | shell clients | registry + provider snapshots | Unavailable readings never presented as zero. |
| W14 | System information, process activity and disk usage | R: Monitor data | PARTIAL | shell clients | registry + provider snapshots | Select a real process safely across PID reuse. |
| W15 | Calculator, stopwatch and timer | R: local built-ins | MISSING | shell clients | registry + provider snapshots | Bound expression cost and use monotonic elapsed time. |
| W16 | Notes and sticky notes | R: local document | MISSING | shell clients | registry + provider snapshots | Save and restore contents independently per instance. |
| W17 | Media controller and desktop now-playing | S: MPRIS hotkeys | PARTIAL | shell clients | registry + provider snapshots | Track player turnover without sending actions to previous owner. |
| W18 | Recent documents, favorites and file shortcuts | R: launcher/desktop | PARTIAL | shell clients | registry + provider snapshots | Forget history without deleting the original file. |
| W19 | Folder View and desktop launcher | R: GTK desktop folder | PARTIAL | shell clients | registry + provider snapshots | Multiple independently rooted views survive restart. |
| W20 | Command shortcuts and user-defined launchers | R: explicit desktop entries | PARTIAL | shell clients | registry + provider snapshots | Preview executable/argv, never evaluate typed search as shell. |
| W21 | Image frame and desktop information widgets | R: bounded image decoding | MISSING | shell clients | registry + provider snapshots | Remove widget and release all file monitors and textures. |
| W22 | Global menu panel and application menu bar | S: menu exporter and focused task | MISSING | shell + app integration | verified task/exporter identity | Change focus and invoke an item only on the current exporter; clear on disconnect. |
| W23 | Trash widget | S: GTK panel item count and bounded GIO trash view in Files | PARTIAL | shell + Files | trash URI support | GTK shares one count across panels (256+ cap); Files confirms emptying. Unavailable is not empty. Fallback panel count and drop-to-trash outstanding. |
| W24 | Minimize all and restore batch | R: per-workspace compositor batch | PARTIAL | compositor + shells | task identity, D07 | Preserve previously minimized windows and ignore retired IDs during restore. |

## Launcher and Runner

| ID | Plasma capability | Aurora equivalent | Status | Owner | Dependencies | Acceptance criteria |
|---|---|---|---|---|---|---|
| L01 | Search-as-you-type and keyboard navigation | R: existing launcher | PARTIAL | shell-common + launcher | desktop entries, optional providers | Select filtered app with arrows/Return, cancel restores focus. |
| L02 | Categories, compact menu, fullscreen dashboard, overlay | R: chooser overlay | PARTIAL | shell-common + launcher | desktop entries, optional providers | Switch styles without duplicating catalog or history. |
| L03 | Favorites, recent apps and drag pinning | R: favorites + optional history | PARTIAL | shell-common + launcher | desktop entries, optional providers | Reorder via pointer or keyboard and persist. |
| L04 | Recent files, places and search history | R: local index | MISSING | shell-common + launcher | desktop entries, optional providers | Respect privacy opt-out and clear without touching source files. |
| L05 | Desktop actions, context, uninstall and launch feedback | S: desktop files/package backend | PARTIAL | shell-common + launcher | desktop entries, optional providers | Distinguish spawned, mapped and failed, confirm removal. |
| L06 | Runner API, keywords, cancellation and deadlines | X: isolated providers | MISSING | shell-common + launcher | desktop entries, optional providers | Older query never replaces newer results and timeout releases resources. |
| L07 | File/folder and common-location runner | S: GTK XDG places (no index) | PARTIAL | shell-common + launcher | desktop entries, optional providers | Bound results and never crawl private volumes implicitly. |
| L08 | Calculator, units, math, date/time | R: arithmetic and compatible unit conversion | PARTIAL | shell-common + launcher | desktop entries, optional providers | Reject invalid units and bounded recursion, locale-correct result. |
| L09 | Window, process and Settings search | R: typed results | PARTIAL | shell-common + launcher | desktop entries, optional providers | Re-resolve identity at activation, stale targets disabled. |
| L10 | Media, clipboard and system action runners | S: explicit capabilities | MISSING | shell-common + launcher | desktop entries, optional providers | Require permission for clipboard and confirmation for dangerous actions. |
| L11 | Optional web search and custom commands | X: opt-in | MISSING | shell-common + launcher | desktop entries, optional providers | No network until consent, execute literal argv only. |
| L12 | Search and invoke named global shortcuts | R: four allowlisted workspace actions | PARTIAL | shell + shortcut policy | I01, L06 | Search action names by keyboard; reject stale or unauthorized actions without parsing shell commands. |

## Tasks, tray and notifications

| ID | Plasma capability | Aurora equivalent | Status | Owner | Dependencies | Acceptance criteria |
|---|---|---|---|---|---|---|
| T01 | Running, active and minimized indicators, restore/switch | R: task chooser | PARTIAL | shell + notifications | compositor task IDs, session bus | Keyboard restore must deliver input to the selected window. |
| T02 | Pinned apps, grouping, reorder, launch progress | R: task widget | MISSING | shell + notifications | compositor task IDs, session bus | Distinguish launching from running and keep user order. |
| T03 | Filter by workspace, output and activity | R: overview membership checks | PARTIAL | shell + notifications | compositor task IDs, session bus | Do not act on a window moved since snapshot. |
| T04 | Close/move/follow and application actions | R: context menu | PARTIAL | shell + notifications | compositor task IDs, session bus | Closing a stale row must not close its replacement. |
| T05 | Attention, per-app sound, hover controls | S: activation and audio | MISSING | shell + notifications | compositor task IDs, session bus | Scroll volume affects only the identified app. |
| T06 | SNI, DBusMenu, tooltips, icons and attention | S: GTK watcher inventory + activation; no DBusMenu | PARTIAL | shell + notifications | compositor task IDs, session bus | Unique-owner turnover retires menu items and stale callbacks. |
| T07 | Hidden items, overflow, background apps and device actions | S: tray host | MISSING | shell + notifications | compositor task IDs, session bus | Keyboard reaches hidden item and returns focus on dismissal. |
| T08 | History, clear all, grouping, expiry, urgency | R: notification center | PARTIAL | shell + notifications | compositor task IDs, session bus | Bound history, group separately and clear via keyboard. |
| T09 | DND, timed suppression, app rules, sounds | R: profile preferences | PARTIAL | shell + notifications | compositor task IDs, session bus | Suppress popup without falsely clearing delivered history. |
| T10 | Actions, inline replies and progress | S: notification protocol | PARTIAL | shell + notifications | compositor task IDs, session bus | Route only to requesting owner, scrub expired replies. |
| T11 | Output placement, accessible announcement and keyboard | R: layer surfaces | PARTIAL | shell + notifications | compositor task IDs, session bus | Verify placement and manual speech, not merely object roles. |

## Virtual desktops, activities and window policy

| ID | Plasma capability | Aurora equivalent | Status | Owner | Dependencies | Acceptance criteria |
|---|---|---|---|---|---|---|
| D01 | Named desktops, movement, shortcut switching | R: workspace model | PARTIAL | core + compositor | stable output/window IDs | Rename, move and restore valid focus after deletion. |
| D02 | Per-screen desktops and persistent layouts | R: independent output views | MISSING | core + compositor | stable output/window IDs | Switch left output while right remains unchanged. |
| D03 | Per-desktop wallpaper and filtering | R: workspace scope | PARTIAL | core + compositor | stable output/window IDs | Task and background change together on chosen head. |
| D04 | Activity IDs, lifecycle and deletion | R: independent context | MISSING | core + compositor | stable output/window IDs | Delete activity without deleting windows or aliasing workspace IDs. |
| D05 | Activity panels, widgets, favorites, wallpaper and window associations | R: persistent membership | MISSING | core + compositor | stable output/window IDs | Crash mid-switch restores one coherent context. |
| D06 | Floating, master/stack, monocle, gaps and tiling | R: layout policy | PARTIAL | core + compositor | stable output/window IDs | Reflow after client exit without stale geometry. |
| D07 | Half/quarter snap, maximize/minimize/fullscreen/restore | R: desktop geometry | PARTIAL | core + compositor | stable output/window IDs | Restore original rect on surviving output below panels. |
| D08 | Above/below, shading, decoration buttons and borders | R: decoration negotiation | MISSING | core + compositor | stable output/window IDs | Respect CSD, never inject into client buffers. |
| D09 | Task switching, Present Windows, grid and peek | R: metadata-only overview and desktop peek | PARTIAL | core + compositor | stable output/window IDs | Keyboard selects window on inactive workspace, no captured frames. |
| D10 | Focus-follows-mouse, prevention and attention | R: seat policy | PARTIAL | core + compositor | stable output/window IDs | Background client cannot silently steal focus. |
| D11 | Window rules by app/title/class, priority and conflicts | R: validated rules | MISSING | core + compositor | stable output/window IDs | Preview matching rules, treat client metadata as untrusted. |
| D12 | Placement, output, workspace/activity, size, state and opacity rules | R: initial-map policy | MISSING | core + compositor | stable output/window IDs | Missing output falls back without moving an unrelated task. |
| D13 | Effects: overview/grid, transitions, open/close/minimize, dim/highlight and slide | R: bounded scene effects | MISSING | core + compositor | stable output/window IDs | Reduced motion bypasses animation and no idle redraws. |
| D14 | Screen edges and configurable gestures | R: seat state | MISSING | core + compositor | stable output/window IDs | Cancel on seat loss, never fire both gesture and click. |
| D15 | Full X11 desktop session | N: Wayland with opt-in rootless XWayland | NOT_APPLICABLE | core + compositor | stable output/window IDs | X11 apps remain isolated from native input stream. |

## Appearance and modular Settings

| ID | Plasma capability | Aurora equivalent | Status | Owner | Dependencies | Acceptance criteria |
|---|---|---|---|---|---|---|
| A01 | Global theme, application and widget style | R: shared Pixel World tokens | PARTIAL | settings + ui | Settings1 revision check | Apply across GTK and SCTK, retain high contrast. |
| A02 | Theme creation/import/export and scheduled light/dark | R: validated asset manifest | MISSING | settings + ui | Settings1 revision check | No scripts, path traversal or unbounded assets. |
| A03 | Color schemes, accents, font family and scaling | R: staged palettes and individual color fields | PARTIAL | settings + ui | Settings1 revision check | Changes retain contrast and focus visibility. |
| A04 | Icon/cursor themes and decoration preferences | R: theme negotiation | PARTIAL | settings + ui | Settings1 revision check | Missing asset falls back to a named accessible control. |
| A05 | Per-output/activity/desktop wallpaper, scaling and slideshow | R: session-wide solid color, landscapes or bounded local photo in both shells | PARTIAL | settings + ui | Settings1 revision check | Preserve independent images and release old textures. |
| A06 | Sound themes, splash and login appearance | S: optional greeter integration | MISSING | settings + ui | Settings1 revision check | No system-wide greeter change without authorization. |
| A07 | Module search, categories, descriptions and deep links | R: Settings pages | PARTIAL | settings + ui | Settings1 revision check | Search keywords and navigate to the exact control without a mouse. |
| A08 | Apply, revert, restore/default and errors | S: Settings1 | PARTIAL | settings + ui | Settings1 revision check | Stale revision rejected, prior profile recoverable. |
| A09 | Language, formats, dates, spell check and time zones | S: locale/timedated | MISSING | settings + ui | Settings1 revision check | Preview without system write, authorized time change confirmed. |
| A10 | Users, setup and online accounts | S: AccountsService | MISSING | settings + ui | Settings1 revision check | No account creation or password handling in compositor. |
| A11 | Credential wallet and app defaults/file associations | S: Secret Service and GIO | MISSING | settings + ui | Settings1 revision check | Revoke access, respect existing handlers. |
| A12 | Locations, launch feedback and privacy settings | R: local preferences | PARTIAL | settings + ui | Settings1 revision check | Change folder safely, revoke history independently. |
| A13 | Proxy, TLS/cache/cookies, browser ID and shares | S: desktop proxy/GVfs | MISSING | settings + ui | Settings1 revision check | Distinguish app-specific browser prefs from system settings. |
| A14 | Startup apps, session restore and background services | S: XDG/systemd user | PARTIAL | settings + ui | Settings1 revision check | Report owner and failure without replacing user manager. |
| A15 | Security status, user feedback and system information | R: bounded diagnostics | PARTIAL | settings + ui | Settings1 revision check | Local-only by default, no identity-bearing telemetry. |

## Input and accessibility

| ID | Plasma capability | Aurora equivalent | Status | Owner | Dependencies | Acceptance criteria |
|---|---|---|---|---|---|---|
| I01 | Custom/global chords, conflict detection and recorder | R: keybinding table | PARTIAL | core + compositor + settings | libinput, XKB, AT-SPI | Consumed chord has balanced releases, conflicts visible. |
| I02 | Shortcut sequences/import/export | R: versioned bindings | MISSING | core + compositor + settings | libinput, XKB, AT-SPI | Timeout cancels sequence and never replays privileged action. |
| I03 | Layouts, repeat, F-row and per-device configuration | R: input policy | PARTIAL | core + compositor + settings | libinput, XKB, AT-SPI | Test two keyboards, replug while modifier held. |
| I04 | Input methods, virtual keyboard and touch layouts | S: Wayland IME | MISSING | core + compositor + settings | libinput, XKB, AT-SPI | Secure fields protected, long-press alternates including Amharic. |
| I05 | Pointer speed, left-handed, acceleration, middle click | R: native config | PARTIAL | core + compositor + settings | libinput, XKB, AT-SPI | Per-device readback after reconnect. |
| I06 | Touchpad tap/drag lock, natural/edge/two-finger scroll | R: capability filtering | PARTIAL | core + compositor + settings | libinput, XKB, AT-SPI | Reject unsupported mode rather than report success. |
| I07 | Three/four finger gestures, touch mapping and tablet mode | R: seat policy | PARTIAL | core + compositor + settings | libinput, XKB, AT-SPI | Other-device removal does not steal active gesture. |
| I08 | Game controllers and graphic tablets, stylus/pointer sync | S: input adapters | MISSING | core + compositor + settings | libinput, XKB, AT-SPI | Calibrate on known output, teardown on unplug. |
| I09 | High contrast, large text, keyboard-only operation | R: GTK accessibility | PARTIAL | core + compositor + settings | libinput, XKB, AT-SPI | Accessible actions and announcements at enlarged scale. |
| I10 | Magnifier and pointer tracking/trails/locate | R: effects | MISSING | core + compositor + settings | libinput, XKB, AT-SPI | Centered tracking remains usable on rotated screen. |
| I11 | Color-vision correction and grayscale | R: rendering | MISSING | core + compositor + settings | libinput, XKB, AT-SPI | Color test card changes without modifying client pixels. |
| I12 | Reduced motion | R: shell/compositor preference | MISSING | core + compositor + settings | libinput, XKB, AT-SPI | Turning on cancels in-flight animation without hiding focus. |
| I13 | Slow, sticky, bounce keys and mouse keys | R: event filtering | MISSING | core + compositor + settings | libinput, XKB, AT-SPI | Balance modifier/key pairs on cancel and seat loss. |
| I14 | Dwell click | R: input timer | MISSING | core + compositor + settings | libinput, XKB, AT-SPI | Motion cancels pending click and emits exactly one activation. |
| I15 | Screen reader and accessible notifications | S: AT-SPI/Orca | PARTIAL | core + compositor + settings | libinput, XKB, AT-SPI | Manual spoken walkthrough plus automated keyboard and role checks. |

## Device integration, energy and displays

| ID | Plasma capability | Aurora equivalent | Status | Owner | Dependencies | Acceptance criteria |
|---|---|---|---|---|---|---|
| S01 | Event-driven capability states and permissions | S: owner watches | PARTIAL | system-services + settings | authorized Linux providers | Distinguish writable/read-only/denied/disconnected/unsupported/unavailable/unknown. |
| S02 | Wi-Fi, wired, scan, reconnect, VPN, proxy and duplication | S: NetworkManager | PARTIAL | system-services + settings | authorized Linux providers | No password logging, real connection status after owner loss. |
| S03 | QR-code Wi-Fi onboarding | S: approved camera access | BLOCKED | system-services + settings | authorized Linux providers | Consent before camera use, never display credentials in logs. |
| S04 | Bluetooth discovery, pairing and device notifications | S: BlueZ | PARTIAL | system-services + settings | authorized Linux providers | Confirm identity and release agent on disconnect. |
| S05 | Output/input volume, streams, defaults, mute and mic test | S: PipeWire/WirePlumber | PARTIAL | system-services + settings | authorized Linux providers | No microphone recording without explicit opt-in. |
| S06 | Power profiles, battery, idle inhibition and adaptive brightness | S: UPower/logind | PARTIAL | system-services + settings | authorized Linux providers | Report actual level and absent sensor distinctly. |
| S07 | Keyboard backlight and action keys | S: UPower, native key worker | PARTIAL | system-services + settings | authorized Linux providers | Real light and readback agree before/after one key press. |
| S08 | Display configuration, scaling, night color, ICC, gamma and HDR | S: KMS + color services | PARTIAL | system-services + settings | authorized Linux providers | Keep/revert survives unplug, never claim unsupported HDR. |
| S09 | Removable storage, device actions, USB/Thunderbolt authorization | S: UDisks/bolt/portals | MISSING | system-services + settings | authorized Linux providers | Eject with busy volume reported, no blanket access. |
| S10 | Printer discovery, queues and badges | S: CUPS | MISSING | system-services + settings | authorized Linux providers | Cancel only authorized job, handle offline printer. |
| S11 | Session lock, sleep, power and user switch | S: locker/logind/polkit | PARTIAL | system-services + settings | authorized Linux providers | Verify real lock before reporting secure, no fake lock overlay. |
| S12 | Wayland portals and document grants | S: public frontend | PARTIAL | system-services + settings | authorized Linux providers | Separate concurrent Open/Save handles, cancel on installed Wayland. |
| S13 | Service startup, recovery and teardown | R: existing supervisors | PARTIAL | system-services + settings | authorized Linux providers | Owned descendants reaped, unrelated clients survive restart. |

## Application suite and discovery

| ID | Plasma capability | Aurora equivalent | Status | Owner | Dependencies | Acceptance criteria |
|---|---|---|---|---|---|---|
| U01 | Files, trash, transfers and desktop folder | R: Files | PARTIAL | applications + packaging | GTK4, Fedora splits | Verify permissions/conflict/cancel and independent install. |
| U02 | Terminal emulator | R: Terminal/VTE | PARTIAL | applications + packaging | GTK4, Fedora splits | Keyboard reaches selected PTY and child termination is observable. |
| U03 | Process control, priority, affinity, resource graphs and VRAM | R: System Monitor | PARTIAL | applications + packaging | GTK4, Fedora splits | Check process start identity before any mutation. |
| U04 | Settings, Welcome and system information | R: existing apps | PARTIAL | applications + packaging | GTK4, Fedora splits | Deep links accessible, standalone install has no session side effects. |
| U05 | Notification Center and Clipboard History | R: existing apps | PARTIAL | applications + packaging | GTK4, Fedora splits | Clear without exposing private content, keyboard cleanup. |
| U06 | Display Editor and color management utility | R: existing display editor | PARTIAL | applications + packaging | GTK4, Fedora splits | Interactive rollback on prior owner, missing ICC shown unavailable. |
| U07 | Software Center: installed/catalog search, details, icons and sources | S: AppStream/PackageKit/Flatpak | MISSING | applications + packaging | GTK4, Fedora splits | Show backend identity and actual installed state. |
| U08 | Install/remove/update, fonts, permissions and optional components | S: authorized transactions | MISSING | applications + packaging | GTK4, Fedora splits | Surface cancel/errors and don't bypass polkit. |
| U09 | Disk overview and backup/restore | S: UDisks and backup provider | MISSING | applications + packaging | GTK4, Fedora splits | Verify restore before claiming backup success. |
| U10 | Emoji and character selectors | S: GTK launcher emoji chooser | PARTIAL | applications + packaging | GTK4, Fedora splits | Select by name, skin tone, keyboard and accessible label. |
| U11 | Printer/Bluetooth/network management UIs | S: Settings modules | PARTIAL | applications + packaging | GTK4, Fedora splits | Avoid extra daemons, reflect device disappearance during action. |
| U12 | KDE-specific engines and unrelated Gear apps | N: independent Rust/Pixel World design | NOT_APPLICABLE | applications + packaging | GTK4, Fedora splits | No Qt/KDE runtime, no Breeze assets. |

## Remote, capture and companion

| ID | Plasma capability | Aurora equivalent | Status | Owner | Dependencies | Acceptance criteria |
|---|---|---|---|---|---|---|
| R01 | Screenshot, OCR and source selection | S: authorized portal only | BLOCKED | portal + compositor security review | consent and revocable sessions | No arbitrary screenshot endpoint, exclude protected surfaces. |
| R02 | Screencast and recording with system/mic audio | S: PipeWire sessions | BLOCKED | portal + compositor security review | consent and revocable sessions | Separate grants, visible indicator, immediate revocation on owner loss. |
| R03 | Remote sessions, virtual resolution and exclusive mode | X: remote backend | BLOCKED | portal + compositor security review | consent and revocable sessions | Authenticate, bind virtual output, lock local display before remote input. |
| R04 | Latency adaptation and bidirectional clipboard | X: negotiated channels | BLOCKED | portal + compositor security review | consent and revocable sessions | Disable clipboard independently, no post-revocation packets. |
| R05 | Companion discovery/pairing/encrypted transfer | X: paired devices | BLOCKED | portal + compositor security review | consent and revocable sessions | Authenticate peers, explicit destination, secure unpair erases grants. |
| R06 | Device notifications, clipboard, media and presentation control | X: per-peer grants | BLOCKED | portal + compositor security review | consent and revocable sessions | Approve each capability, revoke without enabling arbitrary input. |

**Inventory totals:** BLOCKED 9, MISSING 41, NOT_APPLICABLE 2, PARTIAL 82 (134 contracts).
