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
            if conn == "aurora-1":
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
        if heads == 1:
            # The assigned connector was withdrawn: no top role, not even an
            # unsubmitted remnant, may survive or transfer to the primary.
            return (
                rows[0][1] == "aurora-0"
                and not re.search(r"^layer=\S+ output=\d+ kind=Top ", text, re.M)
                and " panel_keyboard=0 " in text
            )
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
        [
            "xdotool",
            "mousemove",
            str(host[0] + rects[0][0] + 25),
            str(host[1] + rects[0][1] + 20),
            "click",
            "1",
        ],
        check=True,
        timeout=4,
    )
    wait(
        lambda: re.search(r" chooser_output=[1-9]\d*", info()),
        "launcher widget opened compositor chooser",
    )
    # chooser_output changes before the shell has created a wl_surface. Do not
    # deliver Escape to the previous keyboard owner in that interval.
    wait(
        lambda: re.search(
            r"^layer=\S+ output=\d+ kind=Overlay .*buffer=true submitted=true .*keyboard=Exclusive focused=true$",
            info(),
            re.M,
        ),
        "launcher frame submitted and exclusive keyboard focus delivered",
    )
    key("Escape")
    wait(lambda: " chooser_output=0" in info(), "keyboard dismissal")
    if name == "aurora-gtk-shell" and count == 2:

        def focused_panel(anchors):
            text = info()
            row = re.search(r"^output=(\d+) aurora-1 ", text, re.M)
            focused = [
                line
                for line in text.splitlines()
                if line.startswith("layer=panel ") and "keyboard=Exclusive" in line
            ]
            return (
                row
                and len(focused) == 1
                and f"output={row[1]} " in focused[0]
                and f"anchors={anchors} " in focused[0]
                and "focused=true" in focused[0]
            )

        key("Super_L+F10")
        wait(lambda: focused_panel(13), "top panel owns keyboard")
        key("F6")
        wait(lambda: focused_panel(11), "clock rail owns keyboard")
        key("shift+F6")
        wait(lambda: focused_panel(13), "reverse traversal to launcher")
        key("Escape")
        wait(
            lambda: (
                " panel_keyboard=0 " in info()
                and not re.search(r"^layer=panel .*focused=true$", info(), re.M)
            ),
            "release all panel focus",
        )
    key("Super_L+Shift_L+o")
    wait(lambda: areas(1), "output withdrawn")
    key("Super_L+Shift_L+o")
    rects = wait(areas, "assigned panels returned to reannounced connector")
    wait(rendered, "both assigned panel views rendered after reconnect")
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


def live_edits(info_binary, wait, owner):
    """Change the *default* profile on the private bus, never an explicit --config.

    Check actual submitted surfaces and reservations before and after removal.
    The separate editor driver tests the GUI that produces these transactions.
    """
    from gi.repository import Gio, GLib

    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

    def settings(method, params=None):
        return bus.call_sync(
            "org.aurora.Settings1",
            "/org/aurora/Settings1",
            "org.aurora.Settings1",
            method,
            params,
            None,
            Gio.DBusCallFlags.NONE,
            4000,
            None,
        ).unpack()

    def apply(text):
        rev, _, valid = settings("Read")
        assert valid
        settings("Apply", GLib.Variant("(ss)", (rev, text)))

    def layout():
        text = sp.check_output([info_binary, "--compositor-only"], text=True, timeout=4)
        m = re.search(
            r"^output=\d+ aurora-0 (\d+)x(\d+) at 0,0 .* work=(\d+)x(\d+)\+(\d+)\+(\d+)$",
            text,
            re.M,
        )
        if m is None:
            return None
        w, h, ww, wh, wx, wy = map(int, m.groups())
        panels = len(
            re.findall(
                r"^layer=\S+ output=\d+ kind=Top .*buffer=true submitted=true ",
                text,
                re.M,
            )
        )
        return panels, w - ww, h - wh, wx, wy

    pid = wait(owner, "live profile shell owner")
    original = settings("Read")[1]
    baseline = wait(
        lambda: v if (v := layout()) and v[0] == 1 and v[2] >= 24 else None,
        "default panel committed",
    )
    left = "schema_version=2\n[[shell.panels]]\nid='left'\nedge='left'\nthickness=80\nwidgets=[{id='watch',kind='clock'}]\n"
    bottom = "[[shell.panels]]\nid='bottom'\nedge='bottom'\nthickness=42\nwidgets=[{id='apps',kind='launcher'}]\n"
    apply(left + bottom)
    wait(
        lambda: (
            (v := layout())
            and v[0] == 2
            and v[1] >= 80
            and v[2] >= 42
            and v[3] == v[1]
            and v[4] == 0
        ),
        "live left and bottom work areas",
    )
    apply("schema_version=2\n" + bottom)
    wait(
        lambda: (
            (v := layout())
            and v[0] == 1
            and v[1] == 0
            and v[2] >= 42
            and v[3:] == (0, 0)
        ),
        "left rail withdrawn without restarting shell",
    )
    # Compare the gap against the actual rectangle (GTK minimum requisitions
    # need not match the requested thickness), not merely the profile bytes.
    empty = "schema_version=2\n[[shell.panels]]\nid='empty'\nedge='top'\nthickness=40\ninset=12\nwidgets=[]\n"
    if os.environ.get("AURORA_GTK_SHELL") == "1":
        sp.run(
            ["xdotool", "key", "--clearmodifiers", "Super_L+F10"], check=True, timeout=4
        )
        wait(
            lambda: re.search(
                r"^layer=panel .*keyboard=Exclusive focused=true$",
                sp.check_output(
                    [info_binary, "--compositor-only"], text=True, timeout=4
                ),
                re.M,
            ),
            "focus populated bar before replacement",
        )
    apply(empty)

    def inset_geometry(dock=False):
        text = sp.check_output([info_binary, "--compositor-only"], text=True, timeout=4)
        if " panel_keyboard=0 " not in text:
            return False
        output = re.search(
            r"^output=(\d+) aurora-0 (\d+)x(\d+) at 0,0 .* work=(\d+)x(\d+)\+(\d+)\+(\d+)$",
            text,
            re.M,
        )
        if not output:
            return False
        oid, w, h, ww, wh, wx, wy = map(int, output.groups())
        rows = re.findall(
            rf"^layer=\S+ output={oid} kind=Top .*buffer=true submitted=true rect=(\d+)x(\d+)\+(\d+)\+(\d+) .* anchors=(\d+) margins=([\d,]+) zone=(-?\d+) ",
            text,
            re.M,
        )
        if len(rows) != 1:
            return False
        pw, ph, x, y, anchors = map(int, rows[0][:5])
        margins, zone = rows[0][5:]
        if dock:
            return (
                anchors == 2
                and margins == "0,0,12,0"
                and zone == "0"
                and pw >= 320
                and abs(2 * x + pw - w) <= 1
                and y + ph == h - 12
                and (ww, wh, wx, wy) == (w, h, 0, 0)
            )
        return (
            anchors == 13
            and margins == "12,12,0,12"
            and x == 12
            and y == 12
            and pw == w - 24
            and ph >= 40
            and (ww, wh, wx, wy) == (w, h - ph - 12, 0, ph + 12)
        )

    wait(inset_geometry, "empty bar with real anchored gaps and one reservation")
    apply(
        "schema_version=2\n[[shell.panels]]\nid='dock'\nedge='bottom'\nlength=320\ninset=12\nvisibility='overlay'\nwidgets=[{id='watch',kind='clock'}]\n"
    )
    wait(lambda: inset_geometry(True), "inset overlay dock consumes no usable space")
    apply("schema_version=2\n[shell]\npanels=[]\n")
    wait(lambda: layout() == (0, 0, 0, 0, 0), "last panel removed; whole output usable")
    apply(original)
    wait(lambda: layout() == baseline, "legacy work area restored")
    assert owner() == pid, "layout applied by restarting the shell"
    print(
        "Live panel transactions reserved left and bottom, released each zone and restored the original panel",
        flush=True,
    )
