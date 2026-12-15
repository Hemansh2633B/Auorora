"""Runs inside the inherited installed-test domain; invoked via run_driver."""

import os
from pathlib import Path
import subprocess as sp
import sys
import time
from gi.repository import GLib
import pyatspi
from shell_review import run


def wait(f, what, timeout=15):
    end = time.monotonic() + timeout
    context = GLib.MainContext.default()
    while time.monotonic() < end:
        # Apply queued AT-SPI focus/state changes before consulting the cache.
        for _ in range(32):
            if not context.iteration(False):
                break
        if value := f():
            return value
        time.sleep(0.05)
    # Synthetic private login: expose whether Xvfb focus, toolkit focus, or
    # the layer mode transition was missing, without dumping the AT tree.
    focused = node(lambda n: n.getState().contains(pyatspi.STATE_FOCUSED))
    host = sp.run(
        ["/usr/bin/xdotool", "getwindowfocus", "getwindowname"],
        capture_output=True,
        text=True,
        timeout=3,
    )
    # Passive diagnostics only: do not replace the shell subscriber or send
    # a second shortcut that could hide a lost first request.
    info = sp.run(
        ["/usr/bin/aurora-session-info"], capture_output=True, text=True, timeout=12
    ).stdout
    state = "; ".join(
        line
        for line in info.splitlines()
        if line.startswith(("backend=", "output=", "layer="))
    )[:2500]
    raise TimeoutError(
        f"{what}: {state}; host={host.stdout.strip()!r}; focused role={focused.getRoleName() if focused else None!r}"
    )


def node(pred):
    pending = list(pyatspi.Registry.getDesktop(0))
    for _ in range(8192):
        if not pending:
            break
        item = pending.pop()
        try:
            if item and item.getState().contains(pyatspi.STATE_SHOWING) and pred(item):
                return item
            if item:
                pending.extend(child for child in item if child)
        except (RuntimeError, LookupError):
            pass


def descendants(pid):
    try:
        kids = [
            int(p) for p in Path(f"/proc/{pid}/task/{pid}/children").read_text().split()
        ]
    except FileNotFoundError:
        return []
    return kids + [g for child in kids for g in descendants(child)]


def x(*args):
    if args == ("key", "--clearmodifiers", "Super_L+F10"):
        with (Path(os.environ["AURORA_REVIEW_DIR"]) / "synthetic-chord.txt").open(
            "w"
        ) as trace:
            sp.run(
                ["/usr/bin/xdotool", *args],
                check=True,
                timeout=5,
                env=dict(os.environ, DEBUG="1"),
                stdout=trace,
                stderr=trace,
            )
    else:
        sp.run(["/usr/bin/xdotool", *args], check=True, timeout=5)


from types import SimpleNamespace

x("search", "--onlyvisible", "--name", "^Smithay$", "windowfocus", "--sync")
run(
    wait,
    lambda name: node(lambda n: n.name == name),
    node,
    lambda k: x("key", "--clearmodifiers", k),
    lambda text: x("type", "--delay", "3", text),
    SimpleNamespace(pid=int(sys.argv[1])),
    descendants,
    Path(os.environ["AURORA_REVIEW_DIR"]),
)
