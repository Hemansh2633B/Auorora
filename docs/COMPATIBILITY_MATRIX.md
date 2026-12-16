# Compatibility scope

## 0.11 interoperability inventory (current development branch)

Historical rows below are revision-scoped. Priorities A–J identify the workstream, with A/B/C (registry, execution/identity, icons/MIME) the release foundation. `SUPPORTED` requires runtime evidence for the stated contract; `MISSING` means no implementation and `NOT_APPLICABLE` an explicit non-goal. Here `PARTIAL` means implemented **with the stated limitation**, `NOT_VERIFIED` means the candidate has no qualifying end-to-end evidence. Neither an installed library nor D-Bus ownership is a PASS.

| Specification / purpose | Status | Implementation → required work and known limits | Priority | Security boundary | Test method |
|---|---|---|---|---|---|
| XDG base dirs, Desktop Entry, KService-style registry | PARTIAL | Both launchers use ID/precedence/locale lists/metadata/export links and watched snapshots and refresh open launcher rows → qualify repeat install/remove and actual distro exports | A | Registered roots only; first hidden ID suppresses lower copies | Synthetic HOME incl. nested ID, hidden and relocated symlink; install/remove while session lives |
| Desktop Menu + AppStream search | PARTIAL | Category filter, aliases and adjacent ID-matched metainfo → menu XML rules, catalog collections, full localized search ranking | A | No AppStream action execution or URL fetch | Search by keyword/alternate name; malformed XML, duplicate identity |
| Exec, terminal and D-Bus activation | PARTIAL | Installed GDesktopAppInfo and async launch; working dir, file/URI arguments, validated action groups, Exec or ActivateAction → broader terminal/runtime suite; explicitly excluded interpreter wrappers | B | Literal argv; no shell or speculative second launch | Private-bus argv recorder and real GApplication Open; missing executable/terminal |
| Tested subset: direct desktop Exec, Open and desktop actions | SUPPORTED | Private-bus native registrations dispatch exact argv, direct actions and GApplication Open/ActivateAction; not a guarantee for every runtime or desktop entry | A/B | Explicit registrations; no duplicate Exec fallback | [Real client and revision](COMPATIBILITY_TESTING.md#evidence-boundary) |
| Startup notification / application identity | PARTIAL | ID then unique StartupWMClass; seat-scoped single-use xdg-activation for mapped windows and exact pre-map target; SCTK keyboard-launch grant and authenticated satellite startup sequence implemented → qualify on current nested and installed sessions; don't guess by PID/title | B | Spoofable window metadata is display-only | Launch/race two windows with colliding class; verify no incorrect icon or focus |
| Icon Theme | PARTIAL | GTK theme engine; SCTK index.theme, inheritance/scale/size, hicolor, pixmaps → theme replacement while visible and multi-DPI qualification | C | No downloaded themes or executable icon names | Inheritance cycle, preferred size, symbolic/absolute fixtures and screenshots |
| Shared MIME / MIME Apps / scheme defaults | PARTIAL | GIO content types, including association-only NoDisplay handlers, optional explicit default; bounded file drops → external sandbox chooser/provider coverage | C | Never infer execution permission from suffix; preserve user defaults | Open PDF/image/text with controlled handler, switch default, URI case |
| XDG Autostart / KDE phases | PARTIAL | [Native login registry, Settings and execution owners](AUTOSTART.md); masks, filtering, GIO Activate, 0–2, same-phase after, simple KConfig booleans | D | No KDE impersonation, arbitrary scripts, remote/symlinked roots, full KConfig or concurrent user-bus desktops | Private application + manager lab, installed CLI, physical login still required |
| Desktop notifications / KNotifications clients | PARTIAL | Rust Notifications service, history/replacement → independent KDE runtime and unsupported hints | D | Sender ownership; no arbitrary markup/code | Private Notify, Replacement and owner loss; real libnotify client |
| MPRIS Player | PARTIAL | Discover players and check CanControl/CanPlay/etc before hotkey dispatch and on-demand GTK controls → verify packaged VLC transitions and stale-row rejection | D | Bound enumeration, unique owners, no repeated mutation | Replace playing owner during action |
| StatusNotifierItem / AppIndicator / DBusMenu | PARTIAL | Session watcher and GTK host: registration, attention state, activation and bounded DBusMenu interaction tested with independent bus peers → packaged app indicator qualification | E | Reject bad path/pixel arrays; target unique owner | Independent registering item, menu action and abrupt exit |
| XEmbed legacy tray | MISSING | XWayland is not an XEmbed tray bridge | E | No foreign-window embedding into shell without mediation | X11 tray probe separate from native SNI |
| KGlobalAccel / portal GlobalShortcuts | MISSING | Internal shortcuts only → registration, conflict handling, revoke on session end | D/F | No ambient keylogger or arbitrary key injection | Two clients requesting same chord; close one |
| Secret Service / KWallet | NOT_VERIFIED | Existing application/provider communicate directly; owner observation only → locked/unavailable provider client qualification | D | No Aurora vault or secret logging | Isolated disposable collection; cancel unlock |
| Portal FileChooser / Settings | PARTIAL | Public frontend plus Aurora backend: native OpenFile/SaveFile, scheme/accent; not all options/parent handles → packaged real sandbox acceptance | F | Per-handle cancellation, owner validation; grant belongs to frontend | [Portal gates](PORTALS.md); concurrent close, chooser Escape, caller exit, FUSE |
| Portal OpenURI / Background / Inhibit | NOT_VERIFIED | OpenURI: Aurora AppChooser selects an installed handler from the frontend offer; public consent/cancel fixture pending qualification. No Aurora Background/Inhibit backend | F | Explicit user policy for background/inhibition and handlers | Probe versions then call public frontend from sandbox |
| Portal Screenshot / ScreenCast / RemoteDesktop / Clipboard | MISSING | No Aurora authorized capture/remote-input/clipboard session → implement consent, revocation and PipeWire lifetime first | F | Never offer unrestricted buffers, keystrokes or clipboard | Deny, cancel, revoke and disconnect independent sandbox clients |
| GIO/GVfs resources vs KIO | PARTIAL | Native files, mapped volumes, dedicated GIO trash. Read-only GIO resource listing with real loopback WebDAV coverage → SMB/SFTP provider and removable-media qualification; not a KIO implementation | G | No URI credentials in logs; no remote→local mutation fallback | Read-only/removal/auth failure fixtures per operation |
| Native Wayland / GTK / Qt / KDE | PARTIAL | Real GTK and Qt5 nested fixtures → Qt6/KF app coverage, IME/fractional-scale and multi-output qualification | H | Client-scoped input/selection | PyQt/QtWayland, GTK copy/drop, real KF app, rendered frames |
| XWayland / WM_CLASS | PARTIAL | Optional authenticated rootless satellite → independent X11 apps, class and startup identity matching | H | No host DISPLAY or permissive xhost | Cookie rejection, X→Wayland INCR clipboard, child restart |
| NetworkManager / BlueZ / UPower | PARTIAL | Owner-aware service adapters → hotplug and real radio/battery/pairing evidence | I | System policies and user confirmation; don't retrieve passwords | Private services then operator on machine |
| PipeWire, UDisks2, logind, polkit | PARTIAL | Pulse-compatible mixer, GVolumeMonitor and session power controls; not a capture server/credential agent → real device tests | I | No blanket device access or polkit bypass | Denial, unplug while busy, suspend/resume on a seat |
| GTK/Qt appearance, XSettings, KConfig | PARTIAL | GTK settings/portal scheme/accent, icon/cursor configuration → Qt platform-theme readback and XSettings; no kdeglobals rewrite | J | No desktop impersonation | Toggle appearance in mixed GTK/Qt session |
| RPM / Flatpak / Snap / AppImage runtimes | NOT_VERIFIED | Registered entries distinct from working runtime; exported files supported, installers and sandbox grants not reproduced here | A/H | Don't unpack/execute during discovery | Independent installed versions and sandbox public-portal run |
| Qt ABI, KIO worker protocol, Plasma QML/KPackage plugin host | NOT_APPLICABLE | Runtime belongs to app/KF; no Aurora binary ABI promise | — | Never dlopen untrusted plugins | Verify no compositor dependency on Qt/KF |

## 0.10 validation targets

| Class | Current representative fixture | Exclusion |
|---|---|---|
| GTK4 and GTK3 Wayland | Files/Terminal/Monitor and a GTK3 selection source, GTK4 receiver, transient/chooser and focus workflows | Not all GTK versions, IMEs or drag targets |
| Qt Wayland | PyQt5/QtWayland client with focus, key delivery and close | Not Qt6 certification |
| X11 opt-in | Authenticated rootless satellite, transients, selection conversion | Not a full X11 session or general legacy-app guarantee |
| Layer shell | GTK panels, launchers, workspace overview and notifications; SCTK fallback | SCTK has no GTK accessible tree |
| Terminal programs | Real VTE PTY input/output, tab/child exit and resize | No guarantee of restoring unsaved jobs |
| Portal clients | Public OpenFile/SaveFile and cancellation, separate FUSE document-grant test | No screen capture or remote desktop |

The [0.10 ledger](QUALIFICATION_0.10.md) identifies which candidate was exercised. Do not relabel historical results as candidate PASS.

## Historical 0.3.1 development matrix

**Historical baseline.** These results and design notes refer to the revisions discussed below. For current behavior and test evidence see [architecture](ARCHITECTURE.md) and [0.9 qualification](QUALIFICATION_0.9.md).

## Application suite

VTE is GTK4, not the GTK3 VTE widget. Linux pidfds are required for monitor signals; no unsafe fallback on unsupported kernels. Kernel FUSE support is required for **document grants**, not portal appearance. [Evidence tiers and commands](APPLICATION_TESTING.md).

For 0.3.3 production executable mapping, exact source/installed test scope and unresolved gates see the [Rust migration matrix](MIGRATION_TEST_RESULTS.md). Older rows below retain their original revision scope.

For Rust vs predecessor results (not just toolkit compatibility), see [migration test results](MIGRATION_TEST_RESULTS.md).


PASS means the named fixture passed, **not** that all applications using the protocol work. PARTIAL means narrower evidence than the feature name. NOT TESTED means no qualifying run. No physical combination is release-qualified.

Environment **N**: [e08d788 nested suite](https://github.com/Hemansh2633B/Auorora/actions/runs/48824463672/job/150121794946), Ubuntu 24.04 x86_64, Xvfb hosting Winit/llvmpipe, Smithay 0.7.0, optional satellite `6f6b617`. Exact distribution revisions in `nested-framebuffer/packages.txt` (short-lived CI artifact). **S**: [private services](https://github.com/Hemansh2633B/Auorora/actions/runs/48825196361), Ubuntu 24.04, Xvfb, disposable session/system buses and virtual audio. **D**: [native backend](https://github.com/Hemansh2633B/Auorora/actions/runs/48825196371), no GPU/input seat. The tests in these rows are automated unless marked manual.

| Client / path | Result | Evidence and limits |
|---|---|---|
| GTK 3 owner → GTK 4 reader | PASS N | Real focused windows, repeated UTF-8 clipboard and primary pastes larger than a pipe buffer. Not arbitrary binary formats. |
| Qt 5 / QtWayland | PASS N | Small PyQt5 window launch, focus, key, close. Not Qt 6, IME or a Qt application suite. |
| Weston XDG clients, layer-shell | PASS N | Map, configure, input, popup, stacking, panel and launcher pixels, shell restart; not protocol conformance certification. |
| GTK X11 / XWayland | PARTIAL N | Cookie rejection, transient parent and dismissal, fullscreen/workspaces, restart while Wayland client remains. Generic modal policy and legacy applications not qualified. |
| X11 selections | PARTIAL N | Small two-way clipboard/primary, forced 1 MiB X→Wayland INCR. No lifetime or throughput guarantee for a stalled bridge. See [adapter details](XWAYLAND_COMPATIBILITY.md). |
| Wayland drag and drop | PARTIAL N | Pointer drop and Escape cancel. Target/source loss during delivery and non-GTK targets need evidence. |
| Multiple outputs / HiDPI | PARTIAL N/D | Virtual pair and scale preview, timed rollback, killed editor; no panels at distinct physical DPIs or real GPU recreation tested. |
| Keyboard layouts / accessibility | PARTIAL N/S | Launcher keys, named GTK field, chooser AT-SPI traversal. Full layout switching, screen-reader session and large-text walkthrough: NOT TESTED (manual). |
| Public FileChooser / Settings portal | PARTIAL S | Real frontend and backend on private bus, Open/Save/Close, request limits, peer exit. Not a sandbox document-grant or imported-parent qualification. Screen capture unsupported. |
| Notifications / Settings | PASS N/S | Notify burst and capabilities, bounded history, profile validation, revision conflict; not all specification hints or third-party clients. |
| NM / BlueZ / UPower / logind / policy | PARTIAL S | Synthetic providers, name transitions, timeout and denied calls. Real radio, pairing, battery and privileged prompt: NOT TESTED (manual). |
| PipeWire + WirePlumber | PARTIAL S | Virtual sink and mixer; no hardware audio path or session handoff validation. |
| DRM/GBM, libinput | PARTIAL D | Build, policy tests, no-seat refusal and inventory. Live modeset, GPU reset, VT switch and device loss: NOT TESTED (manual). |

To reproduce, use the dependency steps from `.github/workflows/{ci,services,native}.yml`; [fault oracles](FAULT_INJECTION.md) and [release gates](RELEASE_CHECKLIST.md) distinguish simulated and physical checks. Keep results tied to a revision, not just a toolkit name.

N reported GTK 3.24.41 (`-4ubuntu1.3`), GTK 4.14.5 (`+ds-0ubuntu0.10`), Qt 5.15.13 (`+dfsg-1ubuntu1`), xkbcommon 1.6.0, python-xlib 0.33 and Xwayland `2:23.2.6-1ubuntu0.8`. See [measured performance](PERFORMANCE.md) for renderer/runner and separate phase results.

| 0.4 verification tier | Observed result | Not implied |
|---|---|---|
| Source GTK4 suite on nested Winit | [PASS, eb63866](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807711): graphical file operation, resized PTYs, owned process action, task focus and sustained run | Physical GPU/seat, every third-party app or screen reader |
| Fedora 44 installed | [PASS, f789f38](https://github.com/Hemansh2633B/Auorora/actions/runs/49597562571): independent app RPMs, restricted activation/client hierarchy, public portal/notification/chooser/X11, restart and teardown | Stable graphical login, real suspend or hardware hotplug |
| Document access | [PASS, FUSE VM](https://github.com/Hemansh2633B/Auorora/actions/runs/49598527169/job/152735075642): exported app view readable only during grant | A no-FUSE activation is not a grant; no full sandbox certification |
| Filesystem removal | Pinned-directory replacement and failed-tree cleanup unit tests, GIO mount observer implementation | Real physical removable media and every GVfs provider unqualified |
