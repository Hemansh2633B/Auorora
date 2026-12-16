"""Drive the actual seat, SHM clients and host framebuffer. No scene introspection."""

import os
import re
import signal
import time
from statistics import median

from PIL import ImageGrab

from interaction import cpu, mouse, pss


def run(stack, work, binary, runtime, start, until, quiet):
    config = work / "wm.toml"
    config.write_text('max_windows=10\n[keybindings.bindings]\nback="mod+b"\n')
    server, trace = start(
        stack, "workspace-server", [binary, "--config", config], os.environ.copy()
    )
    socket = until(
        "workspace socket",
        lambda: next((p for p in runtime.glob("wayland-*") if p.is_socket()), None),
        server,
    )
    mouse("search", "--onlyvisible", "--name", "^Smithay$", "windowfocus", "--sync")
    quiet(trace)
    metrics = [f"empty9_pss={pss(server.pid)}KiB"]
    t, ticks = time.monotonic(), cpu(server.pid)
    time.sleep(1)
    metrics.append(f"idle_cpu={100*(cpu(server.pid)-ticks)/(time.monotonic()-t):.1f}%")
    clients = []
    colors = [(65 + i * 13, 68 + i * 7, 170 - i * 8) for i in range(10)]

    def wait(desc, predicate):
        return until(desc, predicate, server)

    def pixel(x, y):
        return ImageGrab.grab().convert("RGB").getpixel((x, y))

    def at(x, y, i):
        return pixel(x, y) == colors[i]

    def msg(i, s):
        p, _ = clients[i]
        p.stdin.write(s.encode())
        p.stdin.flush()

    def launch():
        i = len(clients)
        color = "%02x%02x%02x" % colors[i]
        client = dict(os.environ, WAYLAND_DISPLAY=socket.name, AURORA_TEST_RGB=color)
        proc, log = start(stack, f"tile-{i}", [work / "pattern"], client)
        clients.append((proc, log))
        until(f"client {i} first frame", lambda: b"frame\n" in log.read_bytes(), proc)

    def key(combo):
        mouse("key", "super+" + combo)

    def frame_sample(n):
        quiet(trace)
        begin = trace.stat().st_size
        for _ in range(6):
            msg(0, "R")
            time.sleep(0.07)
        times = list(
            map(
                int,
                re.findall(
                    r"render_us=(\d+)",
                    re.sub(r"\x1b\[[0-9;]*m", "", trace.read_text()[begin:]),
                ),
            )
        )
        assert times
        metrics.append(f"frame{n}_us_median={median(times)}(n={len(times)})")

    launch()
    wait("floating client visible before minimize", lambda: at(33, 33, 0))
    key("h")
    wait("minimize removes client pixels", lambda: not at(33, 33, 0))
    assert clients[0][0].poll() is None, "minimize destroyed the client"
    mouse("key", "alt+Tab")
    wait("task cycle restores the same client", lambda: at(33, 33, 0))
    msg(0, "AH")
    wait("hold initial size", lambda: "holding commits" in clients[0][1].read_text())
    key("space")
    wait(
        "one delayed client at tile origin",
        lambda: at(13, 13, 0) and not at(400, 400, 0),
    )
    wait(
        "one requested size", lambda: "configure 1256 776" in clients[0][1].read_text()
    )
    wait(
        "still waiting for client ack",
        lambda: "configure held before ack" in clients[0][1].read_text(),
    )
    msg(0, "ZY")
    wait("ack then full-sized SHM content", lambda: at(1267, 787, 0))
    frame_sample(1)
    msg(0, "H")
    wait(
        "hold oversized master",
        lambda: clients[0][1].read_text().count("holding commits") == 2,
    )
    launch()
    wait(
        "master and stack separated by gap",
        lambda: at(697, 700, 0) and at(706, 700, 1) and pixel(700, 700) not in colors,
    )
    msg(0, "YL")
    wait(
        "honor client min without covering gap",
        lambda: "configure 900 776" in clients[0][1].read_text()
        and pixel(700, 700) not in colors,
    )
    msg(0, "l")
    msg(1, "p")
    blue = (33, 52, 223)
    wait("popup on tiled stack", lambda: pixel(730, 34) == blue)
    key("shift+k")
    wait(
        "reordered popup follows parent",
        lambda: pixel(36, 34) == blue and at(730, 34, 0),
    )
    msg(1, "d")
    key("shift+j")
    wait("master restored", lambda: at(13, 13, 0) and at(706, 13, 1))
    key("space")
    wait("monocle top", lambda: at(1267, 787, 1))
    mouse("key","alt+Tab")
    wait("Alt+Tab reveals obscured task",lambda:at(1267,787,0))
    mouse("key","alt+shift+Tab")
    wait("reverse task cycle restores focus",lambda:at(1267,787,1))
    key("j")
    wait("monocle focus cycles", lambda: at(1267, 787, 0))
    key("space")
    wait(
        "floating positions restored",
        lambda: at(33, 33, 0) and at(190, 150, 1) and not at(706, 13, 1),
    )
    mouse("mousemove", 45, 45, "click", 1)
    msg(0, "g")
    wait("grab before workspace change", lambda: pixel(52, 49) == blue)
    key("2")
    wait(
        "workspace switch dismisses grab",
        lambda: "popup done 0" in clients[0][1].read_text()
        and pixel(52, 49) != blue
        and not at(33, 33, 0),
    )
    msg(0, "d")
    quiet(trace)
    count = trace.read_text().count("nested frame submitted")
    before = clients[0][1].stat().st_size
    msg(0, "R")
    mouse("mousemove", 45, 45, "click", 1, "key", "a")
    time.sleep(0.15)
    assert (
        trace.read_text().count("nested frame submitted") == count
    ), "hidden commit triggered a frame"
    events = clients[0][1].read_text()[before:]
    assert "button 272" not in events and "key 30" not in events
    key("1")
    for i in range(3, 10):
        key("shift+" + str(i))
        wait(f"send to {i}", lambda: not at(33, 33, 0) and at(65, 65, 1))
        key(str(i))
        wait(
            f"only transferred window on {i}",
            lambda: at(33, 33, 0) and not at(190, 150, 1),
        )
        key("alt+1")
        wait(f"follow back from {i}", lambda: at(33, 33, 0) and at(190, 150, 1))
    key("1")
    wait("original members return", lambda: at(33, 33, 0))
    mouse(
        "mousemove", 45, 45, "keydown", "Super_L", "mousedown", 1, "mousemove", 245, 245
    )
    wait("live drag before workspace switch", lambda: at(245, 245, 0))
    mouse("key", "2", "mouseup", 1, "keyup", "Super_L")
    wait("drag target hidden", lambda: not at(245, 245, 0))
    key("b")
    wait(
        "back restores pre-drag geometry", lambda: at(33, 33, 0) and not at(245, 245, 0)
    )
    key("shift+2")
    wait("send without following", lambda: not at(33, 33, 0) and at(65, 65, 1))
    key("alt+2")
    wait("send and follow", lambda: at(33, 33, 0) and at(65, 65, 1))
    key("space")
    wait("destination independent layout", lambda: at(13, 13, 0) and at(706, 13, 1))
    key("shift+space")
    wait("floating exception", lambda: at(65, 65, 1) and at(1267, 787, 0))
    key("shift+space")
    wait("exception rejoins stack", lambda: at(706, 13, 1))
    key("f")
    wait("tile fullscreen", lambda: at(0, 0, 1))
    key("f")
    wait("leave fullscreen to tile", lambda: at(706, 13, 1) and not at(0, 0, 1))
    key("m")
    wait("tile maximized", lambda: at(0, 0, 1))
    key("f")
    wait("layered tile", lambda: "mode 1 1" in clients[1][1].read_text())
    key("f")
    key("m")
    wait("restore tile after both modes", lambda: at(706, 13, 1) and not at(0, 0, 1))
    for i in range(2, 10):
        launch()
        if i == 4:
            wait(
                "five tile rows",
                lambda: all(at(707, 13 + j * 196, j + 1) for j in range(4)),
            )
            frame_sample(5)
    wait("ten visible clients", lambda: at(1267, 787, 9))
    frame_sample(10)
    metrics.append(f"ten_pss={pss(server.pid)}KiB")
    for label, commands in [("switch", ["1", "2"] * 6), ("layout", ["space"] * 9)]:
        before = sum(log.read_text().count("configure ") for _, log in clients)
        t, ticks = time.monotonic(), cpu(server.pid)
        for k in commands:
            key(k)
            time.sleep(0.075)
        time.sleep(0.15)
        dt = time.monotonic() - t
        after = sum(log.read_text().count("configure ") for _, log in clients)
        metrics.append(
            f"{label}={100*(cpu(server.pid)-ticks)/dt:.1f}%cpu,{(after-before)/dt:.1f}cfg/s,{dt:.2f}s"
        )
    key("1")
    msg(0, "q")
    assert clients[0][0].wait(timeout=5) == 0
    clients[4][0].kill()
    clients[4][0].wait(timeout=5)
    key("2")
    wait(
        "inactive destroy promotes surviving master",
        lambda: at(13, 13, 1) and at(1267, 787, 9),
    )
    server.send_signal(signal.SIGINT)
    assert server.wait(timeout=5) == 0 and not socket.exists()
    print("::notice::workspace metrics " + "; ".join(metrics), flush=True)
