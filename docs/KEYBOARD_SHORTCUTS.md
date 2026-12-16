# Function keys and shortcuts

F1 through F24 are ordinary keys. With the default profile, F10 belongs to the application and **Super+F10** focuses the panel in the GTK session. While navigating the panel, **F6 / Shift+F6** switches panels on that output; Tab traverses widgets and Escape releases focus. Outside panel navigation, F6 is not reserved. A laptop's printed F10 legend is not the event: in action-key mode the same position may send a speaker key instead. See [laptop keys](LAPTOP_FUNCTION_KEYS.md).

In **Settings → Keyboard**, choose **Record shortcut…**, focus the dialog and wait for **Ready**. Press the key and modifiers, review the detected chord, then choose **Use shortcut**. Cancel leaves the field alone. **Reset shortcut** restores that action's default. Save validates the entire profile; a duplicate chord must be cleared or reassigned before saving. Start a new session to use the saved bindings. Recording doesn't execute the action and isn't a background keyboard listener.

Example (profile fragment; do not add a second bindings table):

```toml
[keybindings]
modifier = "super"

[keybindings.bindings]
focus_panel = "mod+f10"
layout = "ctrl+f5"
maximize = "shift+end"
brightness_up = "" # forward the brightness key, e.g. on firmware-managed hardware
```

Bindings are action → chord. `mod` means the configured primary modifier; `super`, `ctrl`, `shift` and `alt` can be combined. Key names are case-insensitive. Function/navigation names include F1–F24, Home, End, Insert, Delete, PageUp/PageDown and arrows. The compositor uses XKB symbols (not US key positions); Shift stays a modifier. Unsupported key names, duplicate modifiers, unknown actions and colliding effective chords are errors. Existing bindings for workspace, launcher, tiling and task switching are in [the user guide](USER_GUIDE_0.9.md).

Native defaults include screen and keyboard brightness, speaker volume/mute, microphone mute, MPRIS transport, touchpad toggle and the display editor. Wi-Fi, suspend and lock are **not** assigned by default: firmware or logind may already own the key. Only assign e.g. `suspend = "XF86Sleep"` after verifying that one press won't request sleep twice. `wifi_toggle` changes NetworkManager Wi-Fi, not a hardware airplane switch. A camera shutter or Fn-lock event is not evidence of a writable privacy or firmware setting.
