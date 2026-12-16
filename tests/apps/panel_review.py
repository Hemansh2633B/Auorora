"""Run only in session.py's private Xvfb/bus. Observe work area, pixels and seat effects."""

import json
import os
from pathlib import Path
import platform
import re
import signal
import subprocess as sp
import time

from PIL import ImageGrab
from host_frame import canvas, geometry


def run(out, bin_dir, supervisor, descendants, wait, key, sample, count):
    name = (
        "aurora-gtk-shell" if os.environ["AURORA_GTK_SHELL"] == "1" else "aurora-shell"
    )

    def owner():
        for p in descendants(supervisor.pid):
            try:
                if Path(f"/proc/{p}/exe").readlink().name == name:
                    return p
            except FileNotFoundError:
                pass

    def info():
        return sp.check_output(
            [bin_dir / "aurora-session-info", "--compositor-only"], text=True, timeout=4
        )

    def areas(heads=2):
        text = info()
        rows = re.findall(
            r"^output=(\d+) (\S+) (\d+)x(\d+) at (\d+),(\d+) .* work=(\d+)x(\d+)\+(\d+)\+(\d+)$",
            text,
            re.M,
        )
        if len(rows) != heads:
            return None
        rects = []
        for oid, conn, w, h, x, y, ww, wh, wx, wy in rows:
            w, h, x, y, ww, wh, wx, wy = map(int, (w, h, x, y, ww, wh, wx, wy))
            top = h - wh
            side = w - ww
            if conn == "aurora-0":
                if (
                    top < 40
                    or wy != top
                    or wx != 0
                    or (count == 2 and side < 64)
                    or (count == 1 and side != 0)
                ):
                    return None
                if (
                    len(
                        re.findall(
                            rf"^layer=\S+ output={oid} kind=Top .*buffer=true submitted=true ",
                            text,
                            re.M,
                        )
                    )
                    != count
                ):
                    return None
                rects.append((x, y, ww, top))
                if count == 2:
                    rects.append((x + ww, y + wy, side, wh))
            elif (ww, wh, wx, wy) != (w, h, 0, 0):
                return None
        return rects or None

    pid = wait(owner, "shell owner")
    rects = wait(areas, "configured panels and usable work area")
    host = geometry()

    def rendered():
        image = canvas(
            ImageGrab.grab(xdisplay=os.environ["DISPLAY"]).convert("RGB"), host
        )
        for x, y, w, h in rects:
            colors = image.crop((x, y, x + w, y + h)).getcolors(256)
            if colors is not None and len(colors) < 5:
                return None
        return image

    frame = wait(rendered, "panel widget glyphs on host")
    frame.save(out / f"{name}-{count}-panels.png")
    # The first panel contains just the launcher. Hit it in physical canvas coordinates.
    sp.run(
        ["xdotool", "mousemove", str(host[0] + 25), str(host[1] + 20), "click", "1"],
        check=True,
        timeout=4,
    )
    wait(
        lambda: re.search(r" chooser_output=[1-9]\d*", info()),
        "launcher widget opened compositor chooser",
    )
    key("Escape")
    wait(lambda: " chooser_output=0" in info(), "keyboard dismissal")
    key("Super_L+Shift_L+o")
    wait(lambda: areas(1), "output withdrawn")
    key("Super_L+Shift_L+o")
    wait(areas, "output reannounced")
    os.kill(pid, signal.SIGKILL)
    pid = wait(lambda: n if (n := owner()) and n != pid else None, "replacement shell")
    wait(areas, "no stale/duplicate panel after shell crash")
    wait(rendered, "replacement pixels")
    a = sample(pid)
    start = time.monotonic()
    time.sleep(5)
    b = sample(pid)
    elapsed = time.monotonic() - start
    data = dict(
        commit=sp.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
        shell=name,
        logical_panels=count,
        host_xywh=host,
        rectangles=rects,
        kernel=platform.release(),
        environment="Winit/Xvfb software GL, Cairo GTK, two virtual outputs, five-second idle after restart",
        elapsed_seconds=elapsed,
        start=a,
        end=b,
        cpu_percent_one_core=100
        * (b["ticks"] - a["ticks"])
        / os.sysconf("SC_CLK_TCK")
        / elapsed,
    )
    (out / f"{name}-{count}.json").write_text(json.dumps(data, indent=2) + "\n")
    print("::notice::Panel observation " + json.dumps(data), flush=True)
