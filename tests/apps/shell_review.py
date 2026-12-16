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
        pid = shell_pid()
        names = []
        for a in pyatspi.Registry.getDesktop(0):
            try:
                if not pid or a.get_process_id() != pid:
                    continue
                for w in a:
                    if (
                        w
                        and w.getState().contains(pyatspi.STATE_SHOWING)
                        and not w.getState().contains(pyatspi.STATE_DEFUNCT)
                        and (w.name or "").startswith("Aurora panel · ")
                    ):
                        names.append(w.name)
            except (RuntimeError, LookupError):
                continue
        return sorted(names)

    wait(
        lambda: panels() == ["Aurora panel · aurora-0", "Aurora panel · aurora-1"],
        "two accessible panel windows",
    )
    wait(
        lambda: node(
            lambda n: (
                n.name == "Applications" and n.getRole() == pyatspi.ROLE_PUSH_BUTTON
            )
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

    def compositor():
        return sp.check_output([info, "--compositor-only"], text=True, timeout=5)

    def panel_keyboard(expected):
        text = compositor()
        held = re.search(r" panel_keyboard=(\d+)", text)[1]
        focused = [
            line
            for line in text.splitlines()
            if line.startswith("layer=panel ") and "focused=true" in line
        ]
        return (
            (held != "0" and len(focused) == 1 and f"output={held} " in focused[0])
            if expected
            else (held == "0" and not focused)
        )

    def zones(count=2):
        rows = re.findall(
            r"^output=\d+ \S+ (\d+)x(\d+) at (\d+),(\d+) .* work=(\d+)x(\d+)\+(\d+)\+(\d+)$",
            compositor(),
            re.M,
        )
        areas = []
        for row in rows:
            w, h, x, y, ww, wh, wx, wy = map(int, row)
            reserve = h - wh
            if ww != w or wx != 0 or reserve < 36 or (wy != (0 if bottom else reserve)):
                return None
            areas.append((x, y + (wh if bottom else 0), w, reserve))
        return areas if len(areas) == count else None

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
    # Both callers create this exact folder under a disposable HOME. Do not
    # test menu writes on an implicitly resolved login desktop.
    desktop = Path(os.environ["AURORA_DESKTOP_DIR"])
    assert desktop == Path.home() / "desktop-fixture" and desktop.is_dir()
    fixture = desktop / "Monitor-雪.txt"
    with fixture.open("x") as doc:
        doc.write("fixture")
    wait(lambda: named(fixture.name), "monitored desktop file in accessible grid")
    fixture.unlink()
    wait(lambda: not named(fixture.name), "removed file disappears")
    # Click blank space on the first output, outside the panel and grid rows.
    hx, hy, _, hh = host_box
    sp.run(
        [
            "/usr/bin/xdotool",
            "mousemove",
            str(hx + 120),
            str(hy + hh // 2),
            "click",
            "3",
        ],
        check=True,
        timeout=3,
    )
    # A GTK menu may expose the text on a child of the actionable menu item.
    # Don't repeatedly invoke it while waiting for the filesystem side effect.
    try:
        entry = wait(
            lambda: named("New Folder"),
            "visible New Folder menu entry after right-click",
        )
        for _ in range(4):
            if not entry:
                raise AssertionError("New Folder has no accessible action ancestor")
            try:
                action = entry.queryAction()
                if action.nActions and action.doAction(0):
                    break
            except NotImplementedError:
                pass
            entry = entry.parent
        else:
            raise AssertionError("New Folder menu entry has no activatable action")
    except Exception:
        observe(areas, host_box)[0].save(out / "failed-context-menu.png")
        print(compositor(), flush=True)
        raise
    wait(lambda: (desktop / "New Folder").is_dir(), "menu created real directory")
    wait(lambda: named("New Folder"), "created folder announced")
    (desktop / "New Folder").rmdir()
    wait(lambda: not named("New Folder"), "removed directory disappears")
    metrics["desktop_file_monitor_and_context_create"] = True
    wait(lambda: panel_keyboard(False), "panel initially keyboard-inactive")
    key("Super_L+F10")
    wait(
        lambda: node(
            lambda n: (
                n.name == "Applications"
                and n.getState().contains(pyatspi.STATE_FOCUSED)
            )
        ),
        "keyboard focus enters panel",
    )
    wait(lambda: panel_keyboard(True), "compositor routed keyboard to requested panel")
    key("Tab")
    wait(
        lambda: node(
            lambda n: (
                n.getState().contains(pyatspi.STATE_FOCUSED)
                and n.name != "Applications"
            )
        ),
        "panel focus advances",
    )
    key("Escape")
    wait(lambda: panel_keyboard(False), "Escape releases compositor panel focus")

    start = time.monotonic()
    key("Super_L+d")
    wait(
        lambda: node(
            lambda n: (
                n.getRole() in (pyatspi.ROLE_TEXT, pyatspi.ROLE_ENTRY)
                and n.getState().contains(pyatspi.STATE_FOCUSED)
            )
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
    # AT-SPI can see a GTK widget before its initial Wayland buffer commit.
    # Alt+Tab must be delivered with client focus, not to the retiring launcher.
    wait(
        lambda: " client_keyboard=true" in compositor(),
        "Terminal acquired seat keyboard",
    )
    start = time.monotonic()
    key("alt+Tab")
    try:
        wait(lambda: named("Switch windows"), "task chooser opened")
    except TimeoutError:
        print(compositor(), flush=True)
        raise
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
            lambda n: (
                n.getRole() in (pyatspi.ROLE_TEXT, pyatspi.ROLE_ENTRY)
                and n.getState().contains(pyatspi.STATE_FOCUSED)
            )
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
            lambda n: (
                " · " in n.name
                and app in n.name
                and n.getState().contains(pyatspi.STATE_FOCUSED)
            )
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
    key("Super_L+d")
    wait(
        lambda: named("Search applications and windows"), "launcher search for Monitor"
    )
    type_text("System Monitor")
    wait(lambda: named("Aurora System Monitor"), "Monitor launcher result")
    key("Return")
    wait(lambda: named("Pause"), "launched Monitor with sampler control")
    # Observe compositor workspace changes, not just synthetic key delivery.
    key("Super_L+2")
    wait(lambda: " workspace=2 " in compositor(), "switched to workspace 2")
    key("Super_L+d")
    button = wait(lambda: named("Show all workspaces"), "overview launcher action")
    assert button.queryAction().doAction(0)
    wait(
        lambda: node(
            lambda n: (
                (n.name or "").startswith("Workspace 1 · ")
                and "Terminal" in n.name
                and n.getRole() == pyatspi.ROLE_LIST_ITEM
            )
        ),
        "Terminal overview row on inactive workspace",
    )
    # Focus the real row and activate through the keyboard; compositor state
    # and an actual PTY operation must agree, not just a GTK selection.
    # GTK on Wayland need not implement the AT-SPI Component.GrabFocus RPC.
    # Navigate as the operator does and observe each real seat-driven change.
    key("Home")

    def current_row():
        return node(
            lambda n: (
                (n.name or "").startswith("Workspace 1 · ")
                and n.getState().contains(pyatspi.STATE_FOCUSED)
            )
        )

    for _ in range(3):
        name = wait(current_row, "overview keyboard focus").name
        if "Terminal" in name:
            break
        key("Down")
        wait(lambda: (r := current_row()) and r.name != name, "overview next row")
    assert "Terminal" in wait(current_row, "selected overview row").name
    key("Return")
    wait(
        lambda: " workspace=1 " in compositor(), "overview switched to task's workspace"
    )
    type_text(": > ~/overview-restored")
    key("Return")
    wait((Path.home() / "overview-restored").exists, "overview activated Terminal")
    key("Super_L+d")
    wait(
        lambda: named("Search applications and windows"), "launcher before cancellation"
    )
    key("Escape")
    wait(
        lambda: (
            " chooser_output=0" in compositor()
            and not named("Search applications and windows")
        ),
        "launcher dismissed without launching",
    )
    key("Super_L+Shift_L+o")
    wait(lambda: panels() == ["Aurora panel · aurora-0"], "removed panel")
    areas = wait(lambda: zones(1), "single surviving work area")
    wait(visible_panels, "one visible panel").save(out / "gtk-single-panel.png")
    key("Super_L+Shift_L+o")
    wait(
        lambda: panels() == ["Aurora panel · aurora-0", "Aurora panel · aurora-1"],
        "recreated panel",
    )
    pid = wait(shell_pid, "GTK shell PID")
    areas = wait(zones, "reconnected work areas")
    wait(visible_panels, "visible panels after reconnect").save(
        out / "gtk-reconnected.png"
    )
    snapshot("reconnected")
    start = time.monotonic()
    os.kill(pid, signal.SIGTERM)
    wait(
        lambda: (
            shell_pid() not in (None, pid)
            and panels() == ["Aurora panel · aurora-0", "Aurora panel · aurora-1"]
        ),
        "supervised GTK panel replacement",
    )
    metrics["restart_to_two_panels_ms"] = elapsed(start)
    areas = wait(zones, "restarted work areas")
    wait(visible_panels, "visible panels after restart").save(out / "gtk-restarted.png")
    wait(lambda: panel_keyboard(False), "replacement panel keyboard inactive")
    snapshot("restarted")
    (out / "shell-metrics.json").write_text(json.dumps(metrics, indent=2))
    print(
        "::notice title=GTK shell observations::"
        + json.dumps(metrics, separators=(",", ":"))
    )
    assert named("New tab") and named("Refresh") and named("Pause")
    print(
        "GTK panel, launcher, task chooser, focus, reconnect and shell restart passed"
    )
