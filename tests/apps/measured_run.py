"""Wrap the existing Xvfb workload; preserve its exit status and run conditions."""

import argparse
from pathlib import Path
import platform
import json
import os
import subprocess
import sys
import time

p = argparse.ArgumentParser()
p.add_argument("--output", required=True, type=Path)
p.add_argument("--seconds", type=int, required=True)
p.add_argument("--activity-seconds", type=int, required=True)
a = p.parse_args()
a.output.mkdir(parents=True, exist_ok=True)
renderer = subprocess.run(
    ["glxinfo", "-B"],
    env=dict(os.environ, LIBGL_ALWAYS_SOFTWARE="1"),
    capture_output=True,
    text=True,
    timeout=10,
)
start = time.monotonic()
rc = subprocess.run([sys.executable, "tests/apps/session.py", *sys.argv[1:]]).returncode
meta = dict(
    commit=subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
    distribution=platform.freedesktop_os_release()["PRETTY_NAME"],
    kernel=platform.release(),
    toolkit_versions=subprocess.check_output(
        ["pkg-config", "--modversion", "gtk4", "vte-2.91-gtk4", "egl"], text=True
    ).splitlines(),
    backend="Winit/Xvfb",
    host_renderer=next(
        (
            line.partition(":")[2].strip()
            for line in renderer.stdout.splitlines()
            if "OpenGL renderer string:" in line
        ),
        None,
    ),
    host_resolution="1280x800x24",
    gtk_renderer="cairo",
    shell="gtk" if os.environ.get("AURORA_GTK_SHELL") == "1" else "sctk",
    scenario="synthetic suite launch, interaction and "
    + ("soak" if a.seconds else "close"),
    requested_seconds=a.seconds,
    requested_activity_seconds=a.activity_seconds if a.seconds else 0,
    elapsed_seconds=round(time.monotonic() - start, 3),
    sample_sleep_seconds=5,
    exit_status=rc,
    measurements="measurements.json"
    if (a.output / "measurements.json").exists()
    else None,
    limitations="Host software GL probe, not physical GPU timing. Work between samples varies; use timestamp deltas. No energy measurement.",
)
(a.output / "run-environment.json").write_text(json.dumps(meta, indent=2) + "\n")
sys.exit(rc if rc >= 0 else 128 - rc)
