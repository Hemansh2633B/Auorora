# Managing windows in Aurora

For current controls, use [0.9 window placement and recovery](WINDOW_MANAGER_0.9.md). The earlier layout milestones below explain how the policy developed.

## Nested desktop preview · 0.1.0-alpha

Nine global workspaces remain the default. Reflow now partitions by owner output and uses its [exclusive work area](LAYER_SHELL.md). Super+O transfers the focused window without moving its workspace; Super+Shift+O toggles the second virtual connector. Super+D toggles the shell launcher. Binding names: `move_output`, `virtual_hotplug`, `launcher`. See [example](../examples/desktop.toml).


Without an explicit profile Aurora starts with nine numbered workspaces on one nested output. Existing configurations start in **floating** mode: open two native Wayland clients, press **Super+Space** to tile them, and press **Super+2** to switch to an empty workspace. **Super+1** brings both clients back. To start tiled, run `cargo run -p aurora-compositor -- --config examples/tiling.toml`.

## Keys

`Mod` means Super unless changed in the configuration. Navigation follows layout order, not the most recently raised window.

| Default chord | Action name | Effect |
|---|---|---|
| Mod+1…9 | `switch_1` … `switch_9` | Select numbered workspace and restore its focus |
| Mod+Shift+1…9 | `move_1` … `move_9` | Send the focused window; stay here |
| Mod+Alt+1…9 | `follow_1` … `follow_9` | Send it and focus it there |
| Mod+Space | `layout` | Floating → master-stack → monocle → floating |
| Mod+J / Mod+K | `next` / `previous` | Focus the next / previous mapped member, wrapping |
| Mod+Tab | `cycle` | Alternate next-window binding |
| Mod+Shift+J / Mod+Shift+K | `down` / `up` | Exchange the focused member with its next / previous neighbor |
| Mod+Shift+Space | `float` | Toggle this member's floating exception in tiled layouts |
| Mod+F / Mod+M | `fullscreen` / `maximize` | Toggle independent XDG modes |
| Ctrl+Q | `close` | Request that the client close its focused toplevel |
| Escape | `cancel` | Cancel a drag or popup grab; otherwise pass Escape through |
| Unbound | `back` / `populated` | Return to the previous workspace / cycle populated workspaces |

Super+left/right mouse drag moves/resizes a floating window. Tile-managed roots reject interactive move/resize; toggle the floating exception first. Mouse gestures use Super independently of the configurable keyboard modifier.

## Configuration

See the [complete example](../examples/tiling.toml). Put TOML in `$XDG_CONFIG_HOME/aurora/config.toml` (normally `~/.config/aurora/config.toml`) or pass `--config PATH`. Settings load **at startup**, not on every keypress. Missing sections inherit defaults. `default_layout` accepts `floating`, `master_stack`, or `monocle`. The master ratio is in [0.05, 0.95], master count in [1, 256], workspace count in [1, 9]. Gaps are nonnegative logical pixels (`u16`). `max_windows` (1–256, default 32) is a **global** role limit, including hidden and unmapped roles, not a per-workspace quota.

`[keybindings.bindings]` overrides individual action names from the table. Use `mod`, `super`, `ctrl`, `alt`, `shift` joined by `+`, then a letter, digit, `space`, `tab`, `escape`, `return` or an arrow name. Set an action to `""` to disable it. `[keybindings].modifier` substitutes for `mod`; `super` is literal. Invalid actions, key names, duplicate modifiers and conflicting chords cause a startup error rather than partial installation. Bindings match a level-zero Latin keysym (or current layout fallback), with exact modifier combinations; Shift+1 is not configured as `!`. Intercepted presses are tracked by physical keycode until release, even if modifiers change or focus moves.

## Workspace identity, order and focus

A managed root has one monotonic `WindowId`. `WorkspaceId` identifies a numbered space, not a position in a container. Core holds the role lifecycle (`Created` → `Configured` → `Mapped`, `Unmapped` on a null commit, removal on destruction). Membership begins at role creation on the active workspace. Unmapping removes layout participation, not membership. Remapping uses the same ID and order; destroying the role removes the member, even when inactive.

Each workspace stores its name, layout parameters and ordered IDs. The manager's stacking order restricted to that workspace gives its focus history: the frontmost mapped member is its logical focus. There is no second mutable focus list to reconcile. First map raises; a replacement buffer does not. Raising never implicitly exchanges tile slots. A transfer appends to the destination order and raises the transferred member there; the source falls back to its next mapped member. Core also supports rename, numbered creation, layout configuration, focus by ordered position and removing empty, non-active spaces. These are not shell UI or IPC commands. State persists across switches, **not compositor restarts**.

Switching changes keyboard focus, XDG activation and the scene used for rendering and pointer targeting. A grabbed popup is dismissed; a move/resize rolls back before hiding the root. The underlying surfaces stay alive. `wl_surface.enter`/`leave` still represent assignment to the sole output at map/unmap: a workspace change does not pretend a different monitor was connected. Inactive roots and popup trees do not receive submitted-frame callbacks.

## Layout and geometry ownership

| Layout | Placement policy |
|---|---|
| Floating | Cascading initial position; client-committed content dimensions, compositor-owned origins. Raising changes z-order. A floating rectangle is saved separately when tiling starts. |
| Master-stack | First `master_count` tiled members share the left column; remaining members share the right. With no stack the master column takes the whole usable width. Ratio applies **after** subtracting the inter-column gap. Each column divides remaining height evenly, giving leftover pixels to earlier rows. |
| Monocle | The frontmost mapped, non-exception member gets the whole region inside the outer gap. Other tiled members stay managed and navigable but are not in the scene. Floating exceptions retain their own geometry and ordinary stacking. |

The region is the nested output; there are no panels or reservations. Gaps shrink first on tiny outputs. If even one pixel per member of a column cannot fit, use monocle visibility rather than overlap or issue zero-size cells. No optional fourth layout is needed to implement these policies. Fullscreen/maximize use the full output independently of the layout; the member retains its spot so other tiles don't swap places when it restores.

**A cell is not a buffer.** Core owns the desired logical slot and actual committed logical content extent. The role adapter queues a placement goal and sends a pending XDG configure at a frame boundary. Smithay tracks the configure/ack sequence; a layout serial remains pending until that configure or a newer one has reached a content commit. Activation changes don't resize a window back to the initial suggestion. The first tile negotiation follows first map; the initial configure alone does not admit an unbuffered role to the tile set.

Client min/max hints bound the requested size for layout changes. When minimum sizes exceed the available area, Aurora does **not** let one client push a neighboring tile offscreen. The renderer crops root and subsurface elements to the tile, with matching pointer clipping. Smaller or delayed content leaves background exposed. A larger old buffer remains at its actual scale: no texture stretching, fabricated commits or blocking the whole desktop waiting for a client. Popups are separate surface trees, not clipped to the parent's cell. They inherit the parent root origin plus nested XDG positioner offsets; reactive constraints are revisited when the origin changes.

## Tests and limits

Run `cargo test --workspace`, then `PYTHON=/usr/bin/python3 scripts/test-nested-compositor.sh` with the [native dependencies and debugging setup](COMPOSITOR_TESTING.md). The script runs the floating/popup regression suite, then a separate ten-client workspace scenario. Each native SHM client has a distinctive color. The test samples final Xvfb pixels, not an internal tree or a configure log alone; it can delay a content commit after ack to check cropping and expose unpainted area. It also exercises inactive destruction/disconnect, focus, popup reordering and changing workspaces mid-drag. [Performance notes](PERFORMANCE.md) distinguish submit time from presentation latency.

Historical 0.0.4 verification scope: nested Winit/GLES, one scale-one output and a keyboard/pointer seat. No output migration, session restore, desktop shell, live configuration reload, direct DRM/KMS, XWayland or claim of a physical GPU/toolkit compatibility matrix.
