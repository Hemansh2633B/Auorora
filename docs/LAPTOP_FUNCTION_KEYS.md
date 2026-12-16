# Laptop function row: what Aurora can control

The path is **firmware → kernel/ACPI → evdev → libinput → Smithay seat → XKB → Aurora binding → authorized service or focused Wayland client**. In native mode the compositor makes the single hotkey decision; GTK and the shell aren't competing global key handlers. On some laptops Fn only selects what the controller emits. Fn+F5 might generate F5, a brightness event, or no input event at all. External keyboards and nested preview do not establish which case applies on a laptop.

| Key class | Intended handling / limits |
|---|---|
| F1–F24, navigation, vendor | Forward unless explicitly bound. Consume both halves of a handled chord; clear held state on device removal/seat loss. |
| Monitor brightness ± / cycle | One unambiguous kernel panel backlight, maximum and actual level; active local logind session `SetBrightness`, then read actual level. No writes to sysfs; no promise for DDC/CI or multiple adapters. |
| Keyboard light ± / toggle | UPower `KbdBacklight` level/range; step one level or switch off/full. Display readback, not requested value. No invented per-keyboard selector. |
| Speaker and microphone | Resolve the current default PipeWire-Pulse endpoint, check identity, change volume in five-point steps (cap 100%) or toggle the corresponding mute; re-read it. |
| Play/pause/stop/next/previous | MPRIS over the session bus. Prefer a capable playing player; stable bus-name order breaks ties. A transport acknowledgement isn't playback-state telemetry. |
| Touchpad | Toggle one configurable libinput touchpad, verify send-events mode, retain the session preference over reconnect. Multiple/absent pads or hardware switches are not interchangeable. |
| Display switch | Open Displays to choose and confirm a configuration; no blind output cycling. |
| WLAN, rfkill, sleep, lock | Recognize standard symbols. Optional Wi-Fi uses NetworkManager; sleep requires logind `CanSuspend`; lock requires an existing screen locker. No Aurora-simulated lock or airplane mode. |
| Camera shutter / Fn-lock | No general provider in Aurora. Report a known symbol if exposed; don't claim the physical state or synthesize Fn. Use the vendor's documented firmware control. |

Confirmed level/mute actions request a short, replacing notification on the active output. Missing/denied providers report `NOT AVAILABLE`, not success. If firmware also adjusts a level, disable that Aurora binding rather than trying to counteract the firmware. See [configuration](KEYBOARD_SHORTCUTS.md) and [diagnostics](INPUT_DIAGNOSTICS.md).

## Physical qualification

Copy this sheet per machine. Record revision/RPM, non-unique model, kernel, session type, active layout, power state, outputs and firmware action-key mode. **PASS** = observed expectation; **FAIL** = observed mismatch; **NOT RUN** = not tested; **NOT AVAILABLE** = checked and device/interface absent. For each key record emitted symbol or “none observed”, focused application effect, hardware/provider before → after, OSD and status. No unattended suspend or privacy changes.

| Keys | Alone | With Fn | After documented Fn-lock change |
|---|---|---|---|
| F1 | NOT RUN | NOT RUN | NOT RUN |
| F2 | NOT RUN | NOT RUN | NOT RUN |
| F3 | NOT RUN | NOT RUN | NOT RUN |
| F4 | NOT RUN | NOT RUN | NOT RUN |
| F5 | NOT RUN | NOT RUN | NOT RUN |
| F6 | NOT RUN | NOT RUN | NOT RUN |
| F7 | NOT RUN | NOT RUN | NOT RUN |
| F8 | NOT RUN | NOT RUN | NOT RUN |
| F9 | NOT RUN | NOT RUN | NOT RUN |
| F10 | NOT RUN | NOT RUN | NOT RUN |
| F11 | NOT RUN | NOT RUN | NOT RUN |
| F12 | NOT RUN | NOT RUN | NOT RUN |

| Physical check | Expectation | Result |
|---|---|---|
| Fn-lock / action-key mode | Record documented toggle, observed row inversion and any independent LED; don't infer state from one symbol | NOT RUN |
| Brightness up/down/cycle | One actual change per press; boundaries, hold, readback, active-output OSD | NOT RUN |
| Keyboard light up/down/on-off | Measured hardware levels agree with UPower; missing light has no enabled slider | NOT RUN |
| Speaker volume/mute; mic mute | Correct default endpoints, bounded level, reversible mute, accurate OSD | NOT RUN |
| Play/pause, stop, previous, next | Only selected capable player responds; check two players then no player | NOT RUN |
| Touchpad | Real pointer stops/returns; external mouse unaffected; preference reapplied after reconnect | NOT RUN |
| Display switch | Displays opens; verify the chosen output and revert path | NOT RUN |
| Wireless / camera privacy | Compare hardware switch/LED to provider; no double toggle | NOT RUN |
| Suspend / resume / real lock | One authorized request, successful recovery; missing locker never pretends to lock | NOT RUN |
| App forwarding / configured chord | In a native client test unbound F1–12 press/release, Super+F10, rebound chord and held-key focus change | NOT RUN |
| External keyboard removal/reconnect | Hold same key on both devices, unplug one, release other; no stuck modifier or extra action | NOT RUN |
| OSD/accessibility | Readable name/icon/value, large text and screen reader, correct screen, one transient surface under burst input | NOT RUN |

**Tested hardware matrix:** no physical machines qualified on this branch. Do not add a model until this sheet has observations. Native Wayland nested fixtures, mock buses and virtual audio are separate evidence, not laptop or firmware results.

For 0.10 include a held modifier across graphics recovery, a pad swipe during external keyboard removal, and a brightness-provider replacement. Distinguish a real light level from an old daemon's late reply; compare the new owner's level before retrying a mutation. Attach the worksheet to [hardware evidence](HARDWARE_VALIDATION.md#publish-a-010-compatibility-record); no worksheet has been completed by CI.
