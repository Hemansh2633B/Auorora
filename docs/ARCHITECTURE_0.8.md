# 0.8 development architecture

**Historical baseline.** These results and design notes refer to the revisions discussed below. For current behavior and test evidence see [architecture](ARCHITECTURE.md) and [0.9 qualification](QUALIFICATION_0.9.md).

The baseline is the merge of 0.5 into main (`b4991fb`); see [separate post-merge jobs](QUALIFICATION_0.8.md). The new native path is experimental. It has not established physical driver, display, sleep, or assistive-technology compatibility.

| Boundary | Implementation | Consequence / test |
|---|---|---|
| Seat and device lifetime | `backend/drm/mod.rs`, `gpu.rs`, `sleep.rs`; one calloop thread, udev, libinput and libseat | A registration belongs to one acquired FD epoch. A new epoch cannot complete a previous one. Input admission waits for the new scene's completion. |
| Kernel scanout | `backend/drm/atomic.rs`, `aurora-core/src/card.rs` | Both ordinary composited frames and modesets use the same owner. There are no live Smithay per-head scanout queues. Legacy-only cards are rejected. |
| Scene and publication | `backend/drm/render.rs`, `state/outputs.rs`, `aurora-core/src/output.rs` | Common Wayland surface-tree rendering; geometry projected in fresh layout space; withdrawn globals are not reissued with the old instance ID. Compare a real Wayland client's enter/leave with panel geometry, not just connector names. |
| Editor | `state/display_settings.rs`, `aurora-display-editor` | Private fd, all rows and one deadline. Keep requires completed frames and matching geometry/timing. Saved records are backend-specific **preferences**, not startup modesetting authority. |
| Nested | `backend/winit.rs` | One host canvas with synthetic modes. Does not open the seat or use GBM scanout. |
| Shell and desktop | `aurora-gtk-shell`, `aurora-shell`, compositor control and layer policy | Separate restartable clients. Neither GTK nor the shell controls the card, focus or global lifetimes. SCTK remains independent. |
| Distribution | `packaging/fedora/aurora.spec`, `.github/workflows/fedora.yml` | Development NEVR, fixed predecessor, same-build installed tests. Test Python is outside the installed executable domain. No enabled DM entry. |

The ownership change replaces Smithay `GbmBufferedSurface` and `DrmSurface` submission, **not** Smithay's renderer, DRM event source, Wayland globals, session backend, input, or calloop. No second seat controller, runtime executor or shell UI in the compositor. Single selected card; no direct client scanout, VRR, HDR, or multi-GPU import. See [card lifetimes](KMS_CARD_OWNER_DESIGN.md), [preview](MULTI_OUTPUT_TRANSACTIONS.md), [fault boundaries](FAULT_INJECTION.md) and [operator validation](HARDWARE_VALIDATION.md).
