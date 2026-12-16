"""Synthetic GDK key metadata in a real Settings dialog on a private Aurora seat."""

from contextlib import ExitStack
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile
import time

import pyatspi


def wait(label, test):
    end = time.monotonic() + 10
    while time.monotonic() < end:
        assert all(p.poll() is None for p in children), "fixture exited: " + label
        if value := test():
            return value
        time.sleep(0.05)
    raise AssertionError(label)


def accessible(prefix, role):
    for app in pyatspi.Registry.getDesktop(0):
        try:
            item = pyatspi.findDescendant(
                app,
                lambda n: (
                    n.getRole() == role
                    and n.name.startswith(prefix)
                    and n.getState().contains(pyatspi.STATE_SHOWING)
                ),
            )
            if item:
                return item
        except (LookupError, RuntimeError):
            continue


def click(label, role=pyatspi.ROLE_PUSH_BUTTON):
    item = wait(label, lambda: accessible(label, role))
    assert item.queryAction().doAction(0), label


with ExitStack() as stack:
    root = Path(stack.enter_context(tempfile.TemporaryDirectory()))
    children = []

    def launch(binary, env):
        child = sp.Popen([Path(sys.argv[1]).resolve() / binary], env=env)
        children.append(child)
        stack.callback(child.wait, 4)
        stack.callback(child.terminate)

    env = dict(
        os.environ,
        XDG_RUNTIME_DIR=str(root),
        HOME=str(root),
        XDG_CONFIG_HOME=str(root / "config"),
        XDG_STATE_HOME=str(root / "state"),
        XDG_DATA_HOME=str(root / "share"),
        LIBGL_ALWAYS_SOFTWARE="1",
        DBUS_SYSTEM_BUS_ADDRESS=os.environ["DBUS_SESSION_BUS_ADDRESS"],
    )
    env.pop("WAYLAND_DISPLAY", None)
    env.pop("WAYLAND_SOCKET", None)
    launch("aurora-compositor", env)
    sock = wait(
        "Wayland socket",
        lambda: next((p for p in root.glob("wayland-*") if p.is_socket()), None),
    )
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
    launch(
        "aurora-settings",
        dict(
            env,
            WAYLAND_DISPLAY=sock.name,
            GDK_BACKEND="wayland",
            GTK_A11Y="atspi",
            GSK_RENDERER="cairo",
        ),
    )
    click("Keyboard", pyatspi.ROLE_TOGGLE_BUTTON)
    click("Test a physical function key…")
    wait(
        "compositor granted focused inhibition",
        lambda: accessible("Ready.", pyatspi.ROLE_LABEL),
    )
    sp.run(["xdotool", "key", "Super_L+F10"], check=True, timeout=5)
    wait(
        "modified F10 recorded, not executed",
        lambda: accessible("Detected: super+f10 ", pyatspi.ROLE_LABEL),
    )
    click("Close")
print("Focused Settings recorder received Super+F10 on Aurora Wayland")
