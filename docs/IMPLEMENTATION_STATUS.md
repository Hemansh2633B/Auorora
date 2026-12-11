# Implementation status: Aurora 0.0.1 prototype

**Status date:** 2026-12-11

**Overall:** first Rust workspace and a Smithay nested-compositor implementation have been added, but this sandbox has no Rust toolchain or graphical host session. Compilation, automated tests, and runtime behavior therefore remain unverified. This is source-level implementation status, not a claim that the definition of done has been validated.

## Implemented in the repository

- Cargo workspace with only `aurora-core` and `aurora-compositor`.
- Stable Rust toolchain policy, shared workspace lints, formatting conventions, and a GitHub Actions workflow.
- `aurora-core`: validated TOML configuration, floating placement, and a unit-testable window lifecycle/focus model.
- `aurora-compositor`: CLI, structured tracing, optional XDG config discovery, Smithay Wayland display, auto-selected runtime socket, `wl_compositor`, shared-memory buffers, XDG shell, `wl_output`, and `wl_seat` initialization.
- Smithay Winit nested backend with GLES rendering of XDG toplevel surface trees, frame callback completion, initial configure, cascading placement, keyboard/pointer focus, button forwarding, a Ctrl+Q close request, a 32-window default resource cap, resize handling, and redraws driven by input/client changes rather than an unconditional render loop.
- Calloop integration for the Wayland listener and display dispatch. Ctrl+C and the nested-window close path leave through normal Rust teardown, which drops the Wayland listening socket source.
- Tests for configuration parsing/validation, floating geometry, and pure map/focus/unmap/close transitions.

## Current architecture

```text
crates/
├── aurora-core/
│   └── src/{lib.rs,config.rs,desktop.rs}
└── aurora-compositor/
    └── src/{main.rs,cli.rs,state.rs,backend/{mod.rs,winit.rs}}
```

The compositor uses Smithay protocol state and handlers in `state.rs`; `backend/winit.rs` owns backend initialization, the calloop sources, surface-tree rendering, and frame callbacks. The compositor policy remains intentionally small. `aurora-core` contains pure types and tests; its general `WindowManager` model is not yet the compositor's complete authoritative state store.

## Dependency versions and features

- **Smithay 0.7.0** (`=0.7.0`), upstream stable release tag verified from the Smithay GitHub repository on 2026-12-11; upstream `Cargo.toml` declares Rust 1.80.1 minimum.
- Selected Smithay features: `backend_winit`, `wayland_frontend`, `renderer_gl`; Smithay default features are disabled. This avoids the unneeded direct DRM/udev/libinput, Vulkan, XWayland, and multi-renderer paths.
- `calloop 0.14`, `clap 4.5`, `ctrlc 3.4`, `tracing 0.1`, `tracing-subscriber 0.3`, `serde 1.0`, `toml 0.8`, `thiserror 2.0` (manifest version ranges; no resolved lockfile was generated in this environment).
- No Tokio dependency.

Smithay references checked against the tagged upstream source: `examples/minimal.rs`, `anvil/README.md`, `anvil/src/winit.rs`, `anvil/src/state.rs`, and the Smithay 0.7.0 feature declarations. Winit was chosen over Smithay's X11-specific backend because the Winit backend can nest under either Wayland or X11 hosts and uses the same upstream-rendering pathway; it is the only advertised Aurora backend in this milestone. The Anvil implementation was used as an API and architecture reference, not copied as a compositor policy.

## Native system dependencies

Expected Linux development/runtime libraries for the selected Winit + GLES path:

- `libwayland` and `libxkbcommon` development/runtime libraries.
- EGL and OpenGL/GLES implementation (Mesa EGL/GL is suitable on common development systems).
- Host window-system dependencies for Winit: X11/XCB and/or Wayland client libraries, as applicable to the target host session.
- C toolchain and `pkg-config` for native Rust crate build scripts.

The selected feature set does not enable Smithay's libinput/udev, libseat, GBM/DRM session, or XWayland paths. Distribution package names vary. The CI workflow installs the Ubuntu 24.04 build dependencies explicitly. This backend is unprivileged and does not acquire a physical DRM device.

## Build, tests, and run

Install stable Rust plus the native packages above, then:

```sh
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p aurora-compositor -- --backend winit
```

Aurora must run from a graphical host session with `XDG_RUNTIME_DIR` set. It creates a `wayland-N` socket in that runtime directory and logs the socket name. In another terminal, connect a Wayland client to the logged socket, for example:

```sh
WAYLAND_DISPLAY=wayland-1 weston-terminal
```

Replace `wayland-1` with the actual logged name. `--config PATH` loads an explicit TOML file; otherwise `$XDG_CONFIG_HOME/aurora/config.toml` (or `$HOME/.config/aurora/config.toml`) is used if present. The initial config keys are `window_width`, `window_height`, and `max_windows`.

The commands above are instructions, **not results**. In this sandbox they could not be run because `rustc`, `cargo`, and `pkg-config` are absent. No `Cargo.lock` could be resolved or committed here; generate and commit it after running Cargo in a Rust-enabled environment.

## Source-level behavior and limits

Implemented paths: XDG toplevel creation/configure, client buffer commits using wl_shm, basic surface-tree rendering, multiple toplevel enumeration, client disconnect logging, keyboard event forwarding, simple pointer motion focus and button forwarding, window focus, and close requests. Surface placement uses a basic cascade. Frames are drawn when the prototype marks the scene dirty; the current renderer redraws the full nested output for each such frame.

Not implemented or not validated: popup rendering/grabs, `wl_data_device` clipboard and drag/drop, DMA-BUF, layer-shell, presentation feedback, viewporter/fractional scaling, output management, real physical input discovery, movement/resize gestures, tiling/workspaces, XWayland, direct DRM/KMS, multi-output, crash/recovery soak tests, and distribution packaging. The pointer hit test and focus policy are deliberately simplistic. No ordinary client has yet been launched against the compositor in this environment.

## Build/test/runtime verification

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | Not run: `cargo` is not installed |
| `cargo check --workspace` | Not run: `cargo` is not installed |
| `cargo test --workspace` | Not run: `cargo` is not installed |
| `cargo clippy --workspace --all-targets -- -D warnings` | Not run: `cargo` is not installed |
| Wayland client connection and surface display | Not run: no compositor host session or Rust toolchain |
| CI workflow | Added, not executed from this sandbox |

## Performance baseline

No Aurora process could be started, so compositor PSS, RSS, idle CPU, startup time, rendering backend at runtime, and connected-client count are **not measured**. No final desktop memory target is claimed.

Available sandbox context only: Linux x86_64, kernel `6.1.158`, two visible Intel Xeon virtual CPUs reported at 2.60 GHz, approximately 3.85 GiB RAM, no `DISPLAY`/`WAYLAND_DISPLAY`/`XDG_SESSION_TYPE`, and no GPU model/driver information returned by the available PCI query. Because there is no compositor process, `/proc/<PID>/smaps_rollup` and idle CPU measurements do not apply. Runtime backend intended by source: Smithay Winit with GLES/EGL; selected host renderer/GPU is unknown until launched.

## Next recommended milestone

First install the supported Rust/native build dependencies, resolve and commit `Cargo.lock`, then run formatting/check/test/clippy/CI and fix every compile/API issue against Smithay 0.7.0. After that, validate the Winit backend in a graphical host session with at least two real Wayland clients; exercise map/unmap, focus, Ctrl+Q, buffer lifetime, socket teardown/restart, and record actual memory/startup/CPU measurements. Only then treat M1 as accepted and proceed toward more complete window policy.
