# Native seat and device lifetimes

```text
start → open seat → waiting for activation → acquire card + graphics → active
                           ↑                                    │
                           └── activate / rebuild ← paused ← disable
active → card removed → monitor udev for a replacement → acquire again
any failure / termination → stop scheduling → drop sources/resources → exit
```

The libseat notifier owns the broker connection. Its session handle opens the DRM card and supplies Smithay's `LibinputSessionInterface`; neither backend opens arbitrary input devices directly. The compositor dispatches Wayland, libseat, udev, libinput and DRM through one calloop loop. Only an active seat and acquired GPU may render. Native input events share the same shortcut, focus, pointer, scroll, drag and popup code as Winit. Pressed keys/buttons are aggregated across devices; unplug releases only codes no other device holds. Key repeat info is delivered through `wl_keyboard`; repeat synthesis is the Wayland client's responsibility.

On disable: balance delivered presses, cancel grabs, clear device state, suspend libinput, mark graphics for teardown, discard pending completions and stop scheduling presentation. Existing Wayland clients, window IDs, workspaces and the shell control subscription are not recreated by a normal pause. On activation: assign/resume libinput, reacquire the card, recreate EGL/GLES/GBM, re-enumerate modes/CRTCs, revalidate physical globals and work areas, and force fresh damage. No inference about successful laptop suspend follows from testing this state machine alone.

On card loss or no remaining connectors after startup, withdraw missing outputs; use core fallback, or park application members when there is nowhere to move them. On initial startup without an eligible card/connected output, fail rather than advertise an empty successful desktop. Device errors and failed presentation are logged; an unrecoverable error exits the session. If the broker itself disappears a clean broker-mediated restore cannot be guaranteed (the pinned upstream notifier also owns its dispatch error behavior). A compositor exit necessarily disconnects Wayland applications. This is not persistent application session restore.

The **native** supervisor preserves the original login `XDG_RUNTIME_DIR` for user services, validates a local active login, and listens for its own child's readiness record. It does not scan the host for an arbitrary Wayland socket. It appends shell logs across bounded restarts. SIGINT/SIGTERM/HUP cleanup addresses owned children and the supervisor-created log directory only. The **nested** supervisor instead isolates the preview under a fresh child runtime and preserves the host graphical connection. Never use either supervisor as root.

## 0.5 development

See [0.5 recovery boundaries](SESSION_RECOVERY.md) for input gating, connector event coalescing and actual scanout restoration.

Supervised portal and notification startup writes private `services.log` transitions. `starting` precedes acquisition, `ready` names a tested method (backend Settings.Read or notification GetServerInformation); it does not certify unrelated interfaces. An existing login owner is retained, never replaced. Notification restart is limited to four attempts, recording PID/exit status; a clean owned-daemon exit stops retries. Settings1 and document grants are activation-driven, not background children to keep respawning. Clipboard windows and other user-closed apps are not restarted. A `NameHasNoOwner` response alone says neither “crashed” nor “ready”. The installed fixture separately tests public portal reads, a real chooser request and daemon loss/reconnection. The test exec domain excludes optional host dconf writers; reading defaults is not evidence of a successful persistent GSettings write.
