"""Runs inside the inherited installed-test domain; invoked via run_driver."""

import os
from pathlib import Path
import subprocess as sp
import sys
import time
import pyatspi
from shell_review import run


def wait(f, what, timeout=15):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if value := f():
            return value
        time.sleep(0.05)
    raise TimeoutError(what)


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
    Path(os.environ["HOME"]),
)
