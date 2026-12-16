# Native backend (experimental)

For the current optional login and build paths see [native session](NATIVE_SESSION.md) and [architecture](ARCHITECTURE.md). Earlier backend records follow.

**0.8 development:** for the current scanout owner and editor see [architecture](ARCHITECTURE_0.8.md) and [card lifetimes](KMS_CARD_OWNER_DESIGN.md). Descriptions below of `GbmBufferedSurface`, per-head queues, greedy routing or native batch rejection describe the earlier backend, not 0.8.


**Validation boundary:** the native binary is built in CI. The nested client/pixel suite is not a KMS test. There are no validated physical configurations yet. Use [the hardware checklist](HARDWARE_VALIDATION.md) before enabling a login-manager session.

| Boundary | Winit | DRM |
|---|---|---|
| Scene and input policy | `AppState`, `aurora-core` | Same state and policy |
| Wayland server, seat globals, shell control, connection limits | `backend/server.rs` | Same server, native seat name and XKB settings |
| Monitors | Slices in one host window | Connected, enabled connectors on **one** selected card |
| Frame target | Host EGL framebuffer | GBM scanout buffers, EGL/GLES, one damage tracker and flip gate per CRTC |
| Timing | Nested frame cap | DRM completion events; no recurring refresh timer |
| Input authority | Host window focus | Active libseat session and libinput |

## Build and select

```sh
cargo run --locked --no-default-features -p aurora-compositor -- --backend winit
cargo build --locked --workspace                  # includes the native feature
cargo run --locked -p aurora-compositor -- --backend drm --diagnose
# On an active local VT, not from inside your existing desktop:
scripts/run-native-session.sh --config examples/native.toml
# Server only, for debugging on that VT:
cargo run --locked -p aurora-compositor -- --backend drm --config examples/native.toml
```

Omitting `--backend` always selects Winit. A nested-only build rejects `--backend drm`; it never silently substitutes a Winit window. `--diagnose` does not initialize libseat, libinput, EGL or KMS. It reports the build, effective UID, runtime checks, session hints, loaded library families and visible sysfs cards/connectors/modes/input devices. A sysfs entry or a loaded library does not prove permission, format support or a working display.

## From connector to frame

1. Open libseat as the login user. Enumerate Smithay `UdevBackend::device_list()` for that seat, **then** subscribe to events. Prefer `primary_gpu(seat)`; in automatic mode try remaining snapshot cards if a candidate has no usable head. An explicit `/dev/dri/cardN` must match the seat inventory; it does not fall back to another card.
2. Open the selected card **through the session**, retaining the broker's original fd for `Session::close`. Clone a close-on-exec fd for `DrmDeviceFd`. GBM, EGL, GLES, KMS surfaces and event source all use that single card. No descriptor is passed to the shell. Neither `renderer_multi` nor a client DMA-BUF global is required for composited SHM clients.
3. Enumerate resources and connected connector modes. `native.outputs` overrides match kernel connector names. Match explicit dimensions and exact refresh (mHz); otherwise favor preferred modes, then area and refresh. If no match exists, log and skip rather than use an unrelated mode. Route via a compatible encoder/available CRTC, preferring its existing CRTC. No cloning/mirroring; constrained routing can leave a connector disabled.
4. Intersect renderer formats with KMS/GBM via `GbmBufferedSurface`, trying several common RGB(A) formats. Build an output-local scene from the shared canvas coordinates. Apply integer scale and output transform, crop app/layer elements, composite the cursor, render into the GBM DMA-BUF with `OutputDamageTracker`, then `queue_buffer` with the synchronization point. This path **always composites**; it does not attempt direct client scanout. No working combination means a diagnostic, not a fabricated output.
5. A dirty output can have **one** queued flip. A change during scanout leaves its dirty bit set. `DrmEvent::VBlank` → `frame_submitted` → frame callbacks for submitted surface trees. The first completed flip gates supervisor readiness. A pending flip has a watchdog; a presentation failure gets bounded resource recreation. An idle healthy output has no periodic rendering timeout. Page-flip dispatch intervals include idle gaps; they are not glass-to-glass latency.
6. Udev changes rescan connectors; removal withdraws the Wayland global, closes local layer roles and uses core's migration/parking policy. Names survive reconnect; a newly advertised connector instance gets a new `OutputId`. Resume recreates GBM/EGL and damage history rather than trusting old buffers. [Session lifecycle](SESSION_LIFECYCLE.md) describes revocation and failure paths.

## Limits

No multi-GPU import, direct scanout, HDR/color management, adaptive sync, hardware cursor plane, touchscreen gestures or X11 window manager. The software cursor honors client cursor surfaces/hotspots or a theme's default pointer (static image with built-in fallback; not a complete animated cursor theme). The pointer and keyboards form one logical seat. Mode changes are driven by device events/config at startup, not a settings daemon. No blanket claim for proprietary drivers, hybrid graphics, VT switching or suspend/resume without physical evidence.

Sources reviewed: [Smithay 0.7.0 Anvil udev](https://github.com/Smithay/smithay/blob/v0.7.0/anvil/src/udev.rs), [libseat session](https://github.com/Smithay/smithay/blob/v0.7.0/src/backend/session/libseat.rs), [GBM swapchain](https://github.com/Smithay/smithay/blob/v0.7.0/src/backend/drm/surface/gbm.rs). This is not a copy of Anvil's multi-GPU compositor.

## 0.5 development

[Card retirement and rollback verification](SESSION_RECOVERY.md) and [pinned KMS API decision](MULTI_OUTPUT_TRANSACTIONS.md). Driver support for ATOMIC alone does not make independent swapchain queues atomic.
