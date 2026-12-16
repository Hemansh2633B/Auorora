"""Synthetic wl_keyboard recorder (pattern.c), exercised on two compositor keymaps."""

import re
import os
import subprocess as sp


def run(stack, work, binary, start, until, layout):
    config = work / "function-row.toml"
    config.write_text(
        f'[native.input]\nxkb_layout="{layout}"\n[keybindings.bindings]\nlayout="ctrl+f5"\n'
    )
    runtime = work / ("function-runtime-" + layout)
    runtime.mkdir(mode=0o700)
    env = dict(os.environ, XDG_RUNTIME_DIR=str(runtime))
    server, _ = start(
        stack, "function-row-" + layout, [binary, "--config", config], env
    )
    sock = until(
        "private Wayland socket",
        lambda: next((s for s in runtime.glob("wayland-*") if s.is_socket()), None),
        server,
    )
    env["WAYLAND_DISPLAY"] = sock.name
    client, log = start(stack, "function-client-" + layout, [work / "pattern"], env)
    sp.run(
        [
            "xdotool",
            "search",
            "--onlyvisible",
            "--name",
            "^Smithay$",
            "windowfocus",
            "--sync",
        ],
        check=True,
        timeout=5,
    )
    until("focused wl_keyboard", lambda: "keyboard enter" in log.read_text(), client)
    offset = log.stat().st_size
    # Use a forwarded sentinel after the intercepted chord, rather than sleeping
    # and incorrectly passing before all release events have reached the client.
    sp.run(
        ["xdotool", "key", *[f"F{i}" for i in range(1, 13)], "ctrl+F5"],
        check=True,
        timeout=8,
    )
    # KEY_RECORD is not assigned to Aurora. Inject its actual evdev+8 X code,
    # rather than asking xdotool to invent a keysym mapping on the host.
    from Xlib import X, display
    from Xlib.ext import xtest

    host = display.Display()
    # Linux F13..F24 and navigation scancodes. Host keysym names for these
    # codes vary by layout; inspect the actual wl_keyboard codes received.
    extended = [*range(183,195), 102, 107, 104, 109, 110, 111]
    for code in [167, *extended]:
        for event in (X.KeyPress, X.KeyRelease):
            xtest.fake_input(host, event, code + 8)
    host.sync()
    host.close()
    sp.run(["xdotool", "key", "F1"], check=True, timeout=5)
    until(
        "final forwarded release",
        lambda: log.read_bytes()[offset:].count(b"key 59 0\n") == 2,
        client,
    )
    codes = [*range(59, 69), 87, 88]
    expected = [(c, s) for c in codes for s in (1, 0)] + [(59, 1), (59, 0)]
    observed = [
        tuple(map(int, m))
        for m in re.findall(rb"^key (\d+) ([01])$", log.read_bytes()[offset:], re.M)
    ]
    assert [v for v in observed if v[0] in extended] == [(k,s) for k in extended for s in (1,0)], (layout,observed)
    assert [s for c, s in observed if c == 167] == [1, 0], observed
    assert [x for x in observed if x[0] in codes] == expected, (layout, observed)
