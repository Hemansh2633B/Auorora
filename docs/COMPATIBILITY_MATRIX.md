# Compatibility scope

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
