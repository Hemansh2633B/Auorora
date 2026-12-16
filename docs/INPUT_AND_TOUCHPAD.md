# Native input

Settings → Mouse stores preferences for next native login. Each admitted or hotplugged device is checked for acceleration, left-handed configuration, natural scroll and tap finger capability before applying the corresponding libinput setting. A preference is not evidence that the device supports it. Settings does not yet list a live per-device capability inventory. Keyboard layout, variant, options and repeat are native profile settings. No raw input device is opened by the settings client.

Three-finger libinput **swipe** left/right selects the next/previous existing workspace (no wrap). Up invokes task switching. Settings → Mouse controls enablement and distance threshold (24–400; default 80). The dominant axis must exceed the other by a factor of 1.5. Only End commits; cancellation, device loss, buttons, drag or popup grab suppress actions. This is not mouse-coordinate emulation. Nested Winit does not test physical gesture delivery.

For a seat test: verify next/previous and boundaries; cancel mid-swipe; repeat with two fingers, with a popup grab and with gestures disabled; unplug during an update, suspend/resume, and check the next swipe starts fresh. Record hardware and libinput version. Physical: NOT RUN.
