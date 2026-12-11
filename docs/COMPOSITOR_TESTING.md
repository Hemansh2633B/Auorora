# Testing the nested compositor (0.0.4)

## Reproduce CI

Use a normal Linux user, current stable Rust with Cargo, rustfmt and Clippy, and an Ubuntu 24.04 environment. The package list in [CI](../.github/workflows/ci.yml) is authoritative. On a fresh machine:

```sh
sudo apt-get update
sudo apt-get install --no-install-recommends build-essential pkg-config \
  libwayland-dev libxkbcommon-dev libxkbcommon-x11-0 libegl-dev libgl-dev \
  libx11-dev libx11-xcb-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libxcb-xinput-dev libxcb-randr0-dev libxcb-xkb-dev \
  libegl-mesa0 libgl1-mesa-dri xvfb xauth x11-utils xdotool weston wayland-protocols python3-pil
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check --workspace --all-targets
cargo test --workspace
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
PYTHON=/usr/bin/python3 scripts/test-nested-compositor.sh
```

No existing `DISPLAY`, physical GPU, login session, or Weston **server** is required. `xvfb-run` supplies a private 1280×800 X server with X authority; Winit opens its host window there. The script builds with `Cargo.lock`, generates stable XDG C bindings with `wayland-scanner`, creates a mode-0700 temporary runtime directory and unsets the parent Wayland connection. All application processes connect to the socket found in that directory, **not to X11**. `PYTHON` selects a Python with Pillow's X11 capture support. CI runs two complete rounds (`AURORA_SMOKE_ROUNDS=2`); locally the default is one. Each floating/popup round includes a restart. A separate workspace scenario then uses a fresh compositor with up to ten distinct SHM clients. A failure aborts rather than being retried. The probe uses Linux `memfd_create`.

## What the test observes

| Scenario | Evidence required |
|---|---|
| 0.0.2 regressions | No configure at role creation. Empty commit, configure/ack, first SHM frame. Two different bands at expected host pixels, larger replacement buffer, disappearance on null commit, and a fresh successful remap. |
| Clients and input | `weston-image` loads a generated PNG and `weston-simple-shm` animates. Click an exposed strip of the probe: verify overlap pixels, local pointer coordinates, activation, keyboard enter, button delivery, forwarded A press/release, and Ctrl+Q close without leaked Q events. An initially maximized `weston-terminal --shell=/bin/cat` gets a frame and closes via the same shortcut. |
| Popup tree | A real v3 `xdg_positioner` places a blue popup over a two-band parent and an amber popup over blue. Verify local-to-global coordinates, including an inset `set_window_geometry`, and popup frame callbacks. Check a reposition token **and** the pixels of the moved subtree. |
| Grabs | A button serial authorizes a grab on the parent. A nested grab extends the chain. Clicking outside dismisses both before the client destroys its resources. A request with no valid input serial is dismissed without configuration. Destroying a parent role with a grabbed popup still alive dismisses it. |
| Positioner adjustments | On a fullscreen parent, place a popup near the bottom-right edge. Check a horizontal flip and vertical slide, then a resize-only adjustment to the remaining 2×5 area. |
| Move / resize | Inject Super+left drag and Super+right drag into Winit. Check absolute pixels, the popup following its moved parent, and the actual larger client buffer. The probe also issues `xdg_toplevel.move` and northwest `resize` from a real button handler; the opposite corner must stay put. Core tests cover all eight edges, min/max, output bounds and cancellation. |
| Modes and cancellation | Maximize → fullscreen over maximized → leave fullscreen → unmaximize. Inspect client configure state arrays and output corners; check the original floating rectangle on restore. Move keyboard focus to the X root during a drag to test rollback. Disconnect another client with its move grab still active. |
| Quiescence and teardown | Compare submitted-frame log counts across a quiet interval. Verify normal role destruction, abrupt disconnect, reuse of window slots, SIGINT exit status, removal of socket **and lock before deleting the directory**, and a fresh launch on the same runtime directory. |

The driver waits on protocol output and sampled RGB values rather than treating a delay or the presence of a socket as success. Timeouts identify the missing condition. X input is injected only into the isolated host. The probe and server are supervised with bounded waits; subprocess groups, X authority and temporary files are cleaned on exit. Performance samples are diagnostics, not pass/fail budgets; see [Performance](PERFORMANCE.md).

## Workspace scenario

`tests/nested/workspaces.py` checks tile and gap pixels, monocle visibility, floating restore, reordering a popup parent and switching with an active grab or drag. It moves a distinct client through the numbered destinations, verifies inactive commits do not redraw the active scene, and destroys/disconnects inactive clients before returning. A delayed acknowledgment, a delayed content commit and an oversized client minimum exercise geometry negotiation separately. The `workspace metrics` notice reports `/proc` samples, frame submission times for one/five/ten clients, and aggregate configure rates. See [Window management](WINDOW_MANAGEMENT.md) for the exact bindings.

## Manual exercise and debugging

From a graphical X11 or Wayland host with `XDG_RUNTIME_DIR` set:

```sh
RUST_LOG=info,aurora_compositor=debug cargo run --locked -p aurora-compositor
# In another terminal, substitute the socket printed by Aurora:
WAYLAND_DISPLAY=wayland-N WAYLAND_DEBUG=client weston-terminal
```

Hold **Super+left** to move and **Super+right** to resize. Edge/corner thirds select resize directions; the center uses southeast. Release the initiating button to finish; Escape or losing host focus cancels an active drag. Moving changes the compositor origin, not a Wayland client's global coordinates. For resize, look for `xdg_toplevel.configure`, `xdg_surface.configure`, `ack_configure` and the following content commit. For popups, inspect `get_popup`, `grab`, `repositioned`, configure/ack and `popup_done`. Ctrl+C in the compositor terminal should remove its socket. Do not run it as a login session.

To retain per-process logs without leaving the socket, server or Xvfb running:

```sh
logs=$(mktemp -d)
AURORA_TEST_LOG_DIR="$logs" PYTHON=/usr/bin/python3 scripts/test-nested-compositor.sh
ls "$logs"
```

Prefer a new empty directory per invocation; filenames are numbered by process in the test run. If the host fails before creating a socket, check Mesa EGL, `libxkbcommon-x11-0` (loaded dynamically), `xvfb-run` and `xauth`. If a protocol test stalls, compare the process-specific logs printed on failure with the phase above. A frame callback confirms Wayland progress; **only the host pixels independently check the displayed output**. `render_us` measures software frame building through submission, not presentation latency.

**Scope:** one nested scale-one output and SHM clients. No claims for physical input, touch-initiated grabs, GPU drivers, subsurface-only shell roles, GTK/Qt application suites, multi-output policy, shell panels or direct-session behavior. XDG popup parents are XDG role surfaces, not bare `wl_subsurface` objects; their surface trees can include subsurfaces.
