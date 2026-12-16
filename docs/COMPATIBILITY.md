# Aurora Compatibility and Platform Support

**Historical baseline.** These results and design notes refer to the revisions discussed below. For current behavior and test evidence see [architecture](ARCHITECTURE.md) and [0.9 qualification](QUALIFICATION_0.9.md).

## 0.3 application evidence

The automated GTK fixtures exchange text and primary selections on native Wayland. Separate GTK/X11 fixtures target an authenticated rootless Xwayland display. libnotify (`notify-send`) and a GIO portal test client exercise actual desktop services. Tests do not certify general GTK, Qt, Electron, browsers, games, arbitrary MIME types or all X11 INCR transfers. `pactl` tests use a virtual PipeWire sink; NetworkManager/BlueZ/UPower use disposable mock buses, not personal devices. See [integration status](IMPLEMENTATION_STATUS.md).


## Native status by evidence tier

**Tested under Xvfb:** the Winit preview, two virtual outputs, real shell and real clients. **Built and policy-tested in CI:** the experimental single-GPU KMS/GLES/libinput backend. **Physical Fedora systems:** none qualified. libseat abstracts logind/seatd but no physical pause/resume, monitor, input or GPU/driver compatibility is asserted. No fractional scaling, touchscreen gestures, hardware direct scanout or cross-GPU import. [XWayland investigation](XWAYLAND.md) and [test matrix](HARDWARE_VALIDATION.md).

## Nested desktop preview · 0.1.0-alpha

Nested X11/Wayland host via Winit; automated framebuffer checks use Xvfb + software EGL. `wl_output` v4, integer scale, XDG output and wlr-layer-shell v4 support the nested shell. [Outputs](OUTPUTS.md) are virtual regions, not DRM connectors. No fractional scale, XWayland, suspend/resume, hardware scanout or display-manager session claim.


## 1. Support philosophy

Aurora is Wayland-first. The first target is a Linux user session on Fedora, followed by additional distributions once package dependencies and system integrations are documented.

The nested Smithay/Winit smoke test covers native XDG/SHM clients on Ubuntu 24.04 under Xvfb and software EGL. This result does not establish hardware GPU support or broad toolkit compatibility; consult [Implementation status](IMPLEMENTATION_STATUS.md) for verification details.

Do not advertise hardware or application support until it has been tested and recorded.

### Workspace and tiling scope (0.0.4)

The workspace probe uses native XDG/SHM clients with configurable buffer sizes, including a deliberately delayed resize. Tile clipping is not evidence of toolkit compliance with a requested size. Floating/Weston and popup regression checks remain separate; no new GTK, Qt, hardware or multi-output compatibility claim is made. Output membership does not change solely because a workspace becomes hidden.

### Native clients exercised in the 0.0.3 job

| Client | Observed coverage | Not implied |
|---|---|---|
| Aurora's v3 libwayland probe | SHM, seat, nested popup grabs, positioning/reposition, eight-direction policy with two resize directions driven end-to-end, client move, window modes and teardown | Toolkit compatibility |
| `weston-image` | Opens an image alongside another client, submits frames and yields focus on click-to-raise | Color management or GPU imaging |
| `weston-simple-shm` | Submits animated frames; abrupt exit does not stop the compositor | DMA-BUF or Vulkan |
| `weston-terminal` | Starts maximized and responds to a compositor close request | Clipboard, IME, or a terminal emulator test suite |

GTK and Qt menus/popovers are **not certified or tested** by this run. Clipboard/DnD and xdg-decoration negotiation are not supplied; no Wayland-host or physical GPU compatibility is inferred from Xvfb. See [the reproducible scenarios](COMPOSITOR_TESTING.md).

## 2. Wayland protocol priorities

### Core protocols

Initial compositor work should prioritize:

- Wayland core interfaces.
- XDG shell for normal application windows and popups.
- Seat and input interfaces.
- Output management and output description.
- Shared-memory buffers.
- Linux DMA-BUF support where the chosen backend supports it.
- Data-device clipboard and drag-and-drop behavior.
- Presentation feedback where supported.

### Desktop-oriented protocols

Evaluate and implement as required:

- Layer-shell for desktop backgrounds, panels, docks, and overlays.
- Fractional-scale and viewporter support.
- Primary selection.
- Data-control protocol for compositor/shell clipboard management.
- Screen capture and screencopy interfaces.
- Color-management protocols where the renderer and application ecosystem support them.
- Idle and idle-inhibit behavior.
- Text-input and input-method support.
- XDG activation.
- Session lock.
- Output power management.

Protocol names and versions must be checked against the current upstream protocol definitions. Implement only the versions Aurora can correctly support.

## 3. X11 application compatibility

The native desktop session remains Wayland-only. XWayland may be added as an optional compatibility layer after the native compositor is stable.

XWayland is not equivalent to providing an X11 session. Its support should be documented separately, including clipboard, scaling, window positioning, and application activation limitations.

## 4. Display and input hardware

Test progressively:

1. One monitor at 1080p/60 Hz.
2. HiDPI output and scale changes.
3. Multiple outputs with different resolutions.
4. Output hotplug and removal.
5. Keyboard layout switching and key repeat.
6. Pointer, touchpad, and scroll behavior.
7. Touchscreen input if available.
8. Suspend/resume.
9. GPU reset or renderer failure recovery where feasible.

Direct DRM/KMS and nested development backends must be tested separately.

## 5. Linux service compatibility

| Subsystem | Preferred dependency | Required behavior |
|---|---|---|
| Session/seat | logind or supported seat service | No root compositor; clean session teardown |
| Audio | PipeWire and session manager | Device discovery, volume, mute, unavailable-state handling |
| Network | NetworkManager | Connection status and user-authorized controls |
| Bluetooth | BlueZ | Adapter/device state and graceful absence |
| Power | UPower or documented kernel interfaces | Battery, charging, power state |
| Authorization | polkit | Privileged actions require proper authorization |
| Notifications | freedesktop Notifications | Standard application notifications |
| Portals | xdg-desktop-portal ecosystem | File chooser, screen capture, sharing integrations as supported |
| Applications | XDG desktop entries | Search, launch, MIME associations |

Do not assume a service exists on every distribution. Display a clear unsupported/unavailable state rather than failing the desktop session.

## 6. Application compatibility testing

Maintain a small test set covering:

- A GTK Wayland application.
- A Qt Wayland application.
- A terminal.
- A browser.
- A file chooser/portal workflow.
- A notification sender.
- A media application using PipeWire.
- A screen-capture or screen-sharing workflow once portals are integrated.

Use simple smoke tests first; extend the suite as real incompatibilities are found.

## 7. Distribution strategy

### Initial target: Fedora

Document:

- Required development packages.
- Runtime system-library packages.
- Session entry installation.
- systemd user units where used.
- polkit policy/agent expectations.
- xdg-desktop-portal backend requirements.
- Uninstall and rollback procedure.

### Later targets

Consider other systemd-based distributions after the Fedora packaging path is reproducible. Support for non-systemd distributions requires a session lifecycle abstraction and separate integration tests; it should not be promised prematurely.

## 8. Compatibility reporting

For each tested combination, record:

- Distribution and version.
- Kernel version.
- GPU and driver.
- Session backend.
- Output configuration.
- Application and toolkit version.
- Protocols advertised by the compositor.
- Test result and known limitations.

The support matrix must distinguish tested, partially tested, unsupported, and not yet evaluated.
