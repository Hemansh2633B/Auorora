"""Translate Aurora's Winit canvas to X root coordinates, never assume (0,0)."""

import os
import subprocess
from PIL import ImageGrab


def geometry():
    tool = "/usr/bin/xdotool"

    def query(*args):
        return subprocess.check_output([tool, *args], text=True, timeout=3)

    windows = query("search", "--onlyvisible", "--name", "^Smithay$").split()
    if len(windows) != 1:
        raise AssertionError(f"expected one visible nested host, found {len(windows)}")
    values = dict(
        line.split("=", 1)
        for line in query("getwindowgeometry", "--shell", windows[0]).splitlines()
    )
    return tuple(int(values[key]) for key in ("X", "Y", "WIDTH", "HEIGHT"))


def canvas(root, box):
    x, y, w, h = box
    if x < 0 or y < 0 or w < 1 or h < 1 or x + w > root.width or y + h > root.height:
        raise AssertionError(
            f"nested host {box} not entirely visible on root {root.size}"
        )
    return root.crop((x, y, x + w, y + h))


def observe(areas, box):
    # The observer has a nested WAYLAND_DISPLAY as well as a host DISPLAY.
    # Explicit X connection; never delegate capture to a portal or fallback tool.
    root = ImageGrab.grab(xdisplay=os.environ["DISPLAY"]).convert("RGB")
    frame = canvas(root, box)
    colors = []
    for x, y, w, h in areas:
        if (
            x < 0
            or y < 0
            or x + w > frame.width
            or y + h > frame.height
            or w < 20
            or h < 8
        ):
            raise AssertionError(f"panel {(x,y,w,h)} outside canvas {frame.size}")
        probe = frame.crop((x + 4, y + 2, x + w // 2, y + h - 2))
        counts = probe.getcolors(255)
        colors.append(len(counts) if counts is not None else 256)
    return frame, colors
