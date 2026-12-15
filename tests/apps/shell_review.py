"""GTK-shell-only contract, run under session.py's private bus and Xvfb."""

import json
import time
import os
import signal
import re
import subprocess as sp
from pathlib import Path
from host_frame import geometry, observe


def run(
    wait, named, node, key, type_text, supervisor, descendants, out, *, bottom=False
):
    import pyatspi

    def shell_pid():
        for pid in descendants(supervisor.pid):
            try:
                if Path(os.readlink(f"/proc/{pid}/exe")).name == "aurora-gtk-shell":
                    return pid
            except (FileNotFoundError, PermissionError):
                pass

    metrics = {
        "environment": "nested Xvfb; accessibility observation includes client and observer scheduling",
        "resources": {},
    }

    def snapshot(phase):
        pid = wait(shell_pid, "live GTK shell")
        proc = Path("/proc", str(pid))
        metrics["resources"][phase] = {
            "pid": pid,
            "fds": len(list((proc / "fd").iterdir())),
            "pss_kib": int(
                next(
                    line.split()[1]
                    for line in (proc / "smaps_rollup").read_text().splitlines()
                    if line.startswith("Pss:")
                )
            ),
        }

    def elapsed(start):
        return round(1000 * (time.monotonic() - start), 2)

    def panels():
        # Only top-levels owned by the panel client. Don't count desktop entries
        # or windows of unrelated clients with similar accessible names.
        return [
            w
            for a in pyatspi.Registry.getDesktop(0)
            for w in a
            if w
            and w.name == "Aurora panel"
            and w.getState().contains(pyatspi.STATE_SHOWING)
        ]

    wait(lambda: len(panels()) == 2, "two accessible panel windows")
    wait(
        lambda: node(
            lambda n: n.name == "Applications"
            and n.getRole() == pyatspi.ROLE_PUSH_BUTTON
        ),
        "Applications button",
    )
    pid = wait(shell_pid, "panel owner")
    start_ticks = int(
        Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[19]
    )
    metrics["process_start_to_observed_panel_ms"] = round(
        1000
        * (
            time.clock_gettime(time.CLOCK_BOOTTIME)
            - start_ticks / os.sysconf("SC_CLK_TCK")
        ),
        2,
    )
    snapshot("panel")
    # Inspect compositor-authoritative work areas, not GTK's requested height.
    info = Path(f"/proc/{pid}/exe").readlink().with_name("aurora-session-info")

    def zones():
        rows = re.findall(
            r"^output=\d+ \S+ (\d+)x(\d+) at (\d+),(\d+) .* work=(\d+)x(\d+)\+(\d+)\+(\d+)$",
            sp.check_output([info], text=True, timeout=10),
            re.M,
        )
        areas = []
        for row in rows:
            w, h, x, y, ww, wh, wx, wy = map(int, row)
            reserve = h - wh
            if ww != w or wx != 0 or reserve < 36 or (wy != (0 if bottom else reserve)):
                return None
            areas.append((x, y + (wh if bottom else 0), w, reserve))
        return areas if len(areas) == 2 else None

    areas = wait(zones, "both panels reserve the configured edge")
    metrics["panel_rectangles"] = areas

    host_box = geometry()
    last = {}

    def visible_panels():
        frame, colors = observe(areas, host_box)
        last.update(frame=frame, colors=colors)
        return frame if all(n > 4 for n in colors) else None

    try:
        pixels = wait(visible_panels, "rendered panel pixels on both outputs")
    except Exception:
        if "frame" in last:
            last["frame"].save(out / "failed-first-frame.png")
        print(
            f"host XYWH={host_box} panel XYWH={areas} distinct probe colors={last.get('colors')}",
            flush=True,
        )
        raise
    pixels.save(out / "gtk-panels.png")
    metrics["panel_pixels_ms_since_process_start"] = round(
        1000
        * (
            time.clock_gettime(time.CLOCK_BOOTTIME)
            - start_ticks / os.sysconf("SC_CLK_TCK")
        ),
        2,
    )
    metrics.update(host_xywh=host_box, panel_probe_colors=last["colors"])
    key("Super_L+F10")
    wait(
        lambda: node(
            lambda n: n.name == "Applications"
            and n.getState().contains(pyatspi.STATE_FOCUSED)
        ),
        "keyboard focus enters panel",
    )
    key("Tab")
    wait(
        lambda: node(
            lambda n: n.getState().contains(pyatspi.STATE_FOCUSED)
            and n.name != "Applications"
        ),
        "panel focus advances",
    )
    key("Escape")

    start = time.monotonic()
    key("Super_L+d")
    wait(
        lambda: node(
            lambda n: n.getRole() in (pyatspi.ROLE_TEXT, pyatspi.ROLE_ENTRY)
            and n.getState().contains(pyatspi.STATE_FOCUSED)
        ),
        "launcher search has keyboard focus",
    )
    metrics["shortcut_to_launcher_focus_ms"] = elapsed(start)
    type_text("Aurora Terminal")
    wait(lambda: named("Aurora Terminal"), "search result by accessible name")
    observe(areas, host_box)[0].save(out / "gtk-launcher.png")
    key("Return")

    def terminal_ready():
        error = node(lambda n: (n.name or "").startswith("Cannot launch"))
        if error:
            raise AssertionError(error.name)
        return named("New tab")

    wait(terminal_ready, "launched Terminal window")
    start = time.monotonic()
    key("alt+Tab")
    wait(lambda: named("Switch windows"), "task chooser opened")
    wait(
        lambda: node(lambda n: "Terminal" in n.name and " · " in n.name),
        "task identity",
    )
    metrics["shortcut_to_switcher_task_ms"] = elapsed(start)
    observe(areas, host_box)[0].save(out / "gtk-switcher.png")
    key("Escape")
    wait(lambda: not named("Switch windows"), "task chooser dismissed")
    # Verify input actually returns to the pre-existing PTY.
    marker = Path.home() / "restored"
    type_text(": > ~/restored")
    key("Return")
    wait(marker.exists, "restored PTY keyboard focus")
    # Exercise a nontrivial stack, not just a one-row selector. Focused
    # list rows expose the task identity; final PTY input verifies routing.
    key("Super_L+d")
    wait(
        lambda: node(
            lambda n: n.getRole() in (pyatspi.ROLE_TEXT, pyatspi.ROLE_ENTRY)
            and n.getState().contains(pyatspi.STATE_FOCUSED)
        ),
        "second launcher search",
    )
    type_text("Aurora Files")
    wait(lambda: named("Aurora Files"), "Files launcher result")
    key("Return")
    wait(lambda: named("Refresh"), "launched Files window")
    key("alt+shift+Tab")

    def focused_task(app):
        return node(
            lambda n: " · " in n.name
            and app in n.name
            and n.getState().contains(pyatspi.STATE_FOCUSED)
        )

    wait(lambda: focused_task("Terminal"), "previous task highlighted")
    key("Tab")
    wait(lambda: focused_task("Files"), "forward wraps to Files")
    key("shift+Tab")
    wait(lambda: focused_task("Terminal"), "reverse restores Terminal selection")
    key("Return")
    wait(lambda: not named("Switch windows"), "task selection confirmed")
    type_text(": > ~/confirmed")
    key("Return")
    wait((Path.home() / "confirmed").exists, "confirmed task receives input")
    key("Super_L+Shift_L+o")
    wait(lambda: len(panels()) == 1, "removed panel")
    key("Super_L+Shift_L+o")
    wait(lambda: len(panels()) == 2, "recreated panel")
    pid = wait(shell_pid, "GTK shell PID")
    snapshot("reconnected")
    start = time.monotonic()
    os.kill(pid, signal.SIGTERM)
    wait(
        lambda: shell_pid() not in (None, pid) and len(panels()) == 2,
        "supervised GTK panel replacement",
    )
    metrics["restart_to_two_panels_ms"] = elapsed(start)
    snapshot("restarted")
    (out / "shell-metrics.json").write_text(json.dumps(metrics, indent=2))
    print(
        "::notice title=GTK shell observations::"
        + json.dumps(metrics, separators=(",", ":"))
    )
    assert named("New tab")
    print(
        "GTK panel, launcher, task chooser, focus, reconnect and shell restart passed"
    )
