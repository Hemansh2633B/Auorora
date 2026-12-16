# ADR: where panel and widget state lives

**Decision:** use the existing process and crate boundaries. Compare capabilities to Plasma 6.8; do not adopt its runtime or copy Breeze assets. The baseline is [merged 0.10](https://github.com/Hemansh2633B/Auorora/commit/6811d7bc0740b614ebe910f905b463eac78b5e16).

| Owner | Input → output | Not its job |
|---|---|---|
| `aurora-core` | Parsed profile → validated IDs, typed widget registry, resolved panel list, edge anchors/zone and logical size | No GTK, IO in panel policy, output handles, clocks or bus clients |
| `aurora-config-service` | revision + validated proposal → atomically replaced profile with recovery backup | Never realizes a surface or writes protected settings |
| `aurora-profile-client` | Settings1 owner, revision and valid bounded profile → owner-checked GIO subscription shared by GTK/SCTK | No GTK types, Wayland handles or writes. SCTK wakes calloop for the latest pending layout rather than polling. |
| `aurora-settings` / `aurora-ui` | Accessible panel draft; versioned transaction; watched valid profile snapshot | No unilateral file rewrite or compositor privileges |
| `aurora-shell-common` | Desktop metadata and shared read-only status transport | No second task authority |
| `aurora-gtk-shell` / `aurora-shell` | Output identity + layout → actual layer roles, controls and event handlers | No change to workspace policy, no extra compositor |
| `aurora-compositor` | Committed layer anchors/margins/zone → work area; mapped client → task ID | Does not parse widget actions, run commands or style GTK apps |
| `aurora-system-services` | Unique provider owners → bounded snapshots and verified user actions | No hardware data invented by widgets |
| Portal, notification, clipboard and display-editor services | Explicit user gestures and existing authority channels | A panel button is not a new grant |
| First-party apps, rootless XWayland, native/nested supervisors | Existing app identities, process and session lifecycle | No service moved in-process to save an IPC message |

**Reasoning.** A panel per `wl_output` is not a wallpaper per panel: output-owned backgrounds remain separate. Persist connector names, not ephemeral IDs. Let the compositor arrange *all* committed exclusive surfaces so maximization, tiling and popups use the same usable area. A corner-anchored short panel cannot promise a unique reserved edge here: reject that combination, rather than painting a pretend work area. Keep Settings1 atomic writes and caller revision checks even for the first migration. Full output loss does not delete intent. Restart should recreate one role per resolved instance and never duplicate app/window state.

**Costs and alternatives.** A GTK-only config file would strand the default SCTK shell. Embedding GTK or a plugin runtime in the compositor increases the failure and authority boundary. An out-of-process extension protocol needs permission enforcement, version compatibility, cancellation, supervision and resource measurements; a WASM engine also has JIT/AOT, memory and packaging costs. Neither belongs in this first host. `aurora-widgets`, `aurora-extension-api`, `aurora-search` and `aurora-session` remain proposed boundaries, not empty crates. Split only when independent consumers and tests justify it.

**Security review scope.** All new panel configuration is data. Settings uses fixed GTK application actions; explicit section names are allowlisted. The tray accepts registered names/object paths, not executable strings. Its D-Bus calls do not request interactive authorization. Tray icon pixmaps, downloaded themes and arbitrary executable extensions are not decoded/loaded. A same-user desktop entry or bus owner is not authenticated as a privileged app. No capture, remote input, new endpoint for screenshots, Tokio compositor runtime or mandatory KDE service is introduced.
