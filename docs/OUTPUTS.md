# Outputs on a nested canvas

## Physical connectors (experimental)

Winit's virtual `outputs` config remains independent of `[[native.outputs]]`. Native discovery matches kernel connector names, chooses physical mode/refresh and a compatible CRTC, and publishes a normal Smithay Output in the same topology. New globals preserve physical dimensions, mode and logical scale/transform. Explicit positions use nonnegative canvas coordinates; an automatic connector uses available horizontal space. App/layer geometry stays logical and output-local; the DRM adapter subtracts the connector origin then converts to physical pixels. Disconnect uses the existing fallback or parks ownership if the final monitor vanishes. [Implementation and limits](NATIVE_BACKEND.md).

`outputs.virtual_pair = true` divides one Winit window horizontally at half width by default; the second connector gets the remainder. Set `layout = "vertical"` for a top/bottom arrangement, `primary_percent` (10–90) for a different split and `secondary_scale` for an independent integer buffer scale. These are independent Wayland globals, **not physical monitors**. Resizing the host updates modes, connector positions, exclusive areas and tile proposals. The default is one connector. [`desktop.toml`](../examples/desktop.toml) shows the two-output profile. Configured integer scale determines mode pixels per logical unit; for left/right orientation the two mode dimensions swap. Logical coordinates still describe the upright desktop shown by Winit. No hardware rotation or mixed-DPI scanout is implied.

```text
host pointer (x,y) ── bounds lookup ──> owning OutputId, local pointer
wl_surface buffer ── scale/transform ──> surface logical coordinates
surface tree + popup offsets + window origin + output origin = canvas scene
                                     clip to owner / tile, not buffer stretching
```

`aurora-core::output::Topology` validates bounded nonoverlapping rectangles, connector names and scale, and allocates monotonically increasing IDs. A removed/recreated connector is a new instance even if its name is reused. Window ownership is separate from workspace membership and stacking order. There is one global selected workspace, not one switch per monitor. A workspace's ordered members are filtered by owner before reflow. Moving a window retains its Wayland resources and workspace. Modes configure from destination bounds (fullscreen) or work area (maximized); saved floating origins are constrained without scaling the buffer.

New roles use the selected output. Pointer motion selects the containing connector; focus and `Super+O` can also change selection. `Super+Shift+O` removes/recreates the second virtual connector. Its layers close, members move to a surviving output and are not automatically moved back on recreation. The pure model can park ownership at `None` when no output survives. The Winit backend itself needs a host window: closing it exits rather than running a headless no-output session.

## 0.5 development

The display editor can preview a [complete virtual layout](MULTI_OUTPUT_TRANSACTIONS.md) inside the host bounds. Host size changes regenerate slices. Physical output discovery and layout proposals are separate from atomic device commits.
