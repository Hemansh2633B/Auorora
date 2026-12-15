"""Functional probes inside the installed fixture's inherited exec domain.

Forked from the observer (never exec a Python interpreter). Uses no test-only
control interface: keyboard to the host Xvfb, normal AT-SPI, synthetic HOME.
"""

import os
from pathlib import Path
import subprocess
import sys
import time
import pyatspi


def until(f, description):
    end = time.monotonic() + 12
    while time.monotonic() < end:
        if r := f():
            return r
        time.sleep(0.07)
    raise AssertionError(description)


def visible(predicate):
    for app in pyatspi.Registry.getDesktop(0):
        try:
            result = pyatspi.findDescendant(
                app,
                lambda n: n.getState().contains(pyatspi.STATE_SHOWING) and predicate(n),
            )
            if result:
                return result
        except (LookupError, RuntimeError):
            pass


def xd(*args):
    subprocess.run(["/usr/bin/xdotool", *args], check=True, timeout=6)


binary = sys.argv[1]
home = Path(os.environ["HOME"])
xd("search", "--onlyvisible", "--name", "^Smithay$", "windowfocus", "--sync")
if binary == "files":
    until(
        lambda: visible(lambda n: n.name == "Parent folder"),
        "installed Files navigation",
    )
    xd("key", "ctrl+shift+n")
    until(
        lambda: visible(lambda n: n.name == "Create folder"),
        "installed Files create dialog",
    )
    xd("type", "Installed folder")
    xd("key", "Return")
    until(lambda: (home / "Installed folder").is_dir(), "installed Files mkdir")
elif binary == "terminal":
    until(lambda: visible(lambda n: n.name == "New tab"), "installed VTE toolbar")
    time.sleep(0.25)
    xd("type", "printf '%s' \"$$\" > installed-pty")
    xd("key", "Return")
    pid = int(
        until(
            lambda: (
                (home / "installed-pty").read_text()
                if (home / "installed-pty").is_file()
                else ""
            ),
            "installed login shell input",
        )
    )
    assert Path(f"/proc/{pid}/exe").readlink().name == "bash"
    xd("key", "ctrl+d")
    until(
        lambda: visible(lambda n: n.name.startswith("Exited (")), "installed PTY exited"
    )
    until(lambda: not Path(f"/proc/{pid}").exists(), "installed PTY reaped")
else:
    assert binary == "system-monitor"
    until(
        lambda: visible(
            lambda n: "readable processes" in n.name
            and n.name.startswith("CPU ")
            and "%" in n.name.split("Memory")[0]
        ),
        "installed live CPU delta",
    )
    button = until(
        lambda: visible(lambda n: n.name == "Pause"), "installed monitor pause"
    )
    assert button.queryAction().doAction(0)
    until(
        lambda: button.getState().contains(pyatspi.STATE_CHECKED)
        or button.getState().contains(pyatspi.STATE_PRESSED),
        "installed monitor paused",
    )
