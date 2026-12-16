# Keyboard illumination

Settings → Keyboard uses the system bus `org.freedesktop.UPower.KbdBacklight` object. Positive `GetMaxBrightness` and an in-range `GetBrightness` are required. Off, dimmer, half, brighter and full presets are deduplicated and bounded. `SetBrightness` is sent only on user action through the current provider; failures remain failures. Brightness change signals and service owner replacement trigger rediscovery. No direct sysfs writes or permission changes. Caps/Num/Scroll lock LEDs and per-key RGB are not brightness providers. No slider or multi-keyboard selector yet.

Check a real machine by comparing the UI with `busctl call org.freedesktop.UPower /org/freedesktop/UPower/KbdBacklight org.freedesktop.UPower.KbdBacklight GetBrightness` before and after a single step. Check unplug/owner loss and authorization denial. No UPower object means no usable control. Physical light change: NOT RUN.
