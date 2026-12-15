"""The editor gets an unnamed socket only from the real compositor shortcut."""

import os
import json
import re
from statistics import median
from pathlib import Path
import signal
import subprocess as sp
import time


def run(stack, work, binary, runtime, start, until):
    config = work / "display-pair.toml"
    config.write_text("[outputs]\nvirtual_pair=true\n")
    saved_root = work / "display-state"
    record = saved_root / "aurora/display/winit-layout-v1"
    env = dict(
        os.environ,
        XDG_STATE_HOME=str(saved_root),
        RUST_LOG=os.environ.get("RUST_LOG", "info")
        + ",aurora_compositor::state::display_settings=debug",
    )
    comp, log = start(stack, "display-preview", [binary, "--config", config], env)
    ws = until(
        "compositor socket for display preview",
        lambda: next((p for p in runtime.glob("wayland-*") if p.is_socket()), None),
        comp,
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
        timeout=3,
    )
    client, events = start(
        stack,
        "output-observer",
        [work / "pattern"],
        dict(os.environ, WAYLAND_DISPLAY=ws.name),
    )
    until("observer mapped", lambda: b"frame\n" in events.read_bytes(), client)

    def key(s):
        sp.run(["xdotool", "key", s], check=True, timeout=3)

    key("Super_L+Shift_L+d")
    until(
        "display editor focused and populated",
        lambda: all(
            v in log.read_text() for v in ("editor focused", "editor inventory ready")
        ),
        comp,
    )
    key("Up")
    key("alt+p")
    until(
        "scale preview advertised on wl_output",
        lambda: "output scale 2 aurora-0" in events.read_text(),
        client,
    )
    at = events.stat().st_size
    # Nothing is confirmed. Deadline lives in calloop, not a GTK timer.
    time.sleep(6)
    until(
        "unconfirmed mode automatically rolled back",
        lambda: b"output scale 1 aurora-0" in events.read_bytes()[at:],
        client,
    )
    until(
        "editor refreshed after deadline",
        lambda: log.read_text().count("editor inventory ready") >= 2,
        comp,
    )
    at = events.stat().st_size
    key("Up")
    key("alt+p")
    until(
        "second preview",
        lambda: b"output scale 2 aurora-0" in events.read_bytes()[at:],
        client,
    )
    children = Path(f"/proc/{comp.pid}/task/{comp.pid}/children").read_text().split()
    (pid,) = [
        int(p)
        for p in children
        if b"/display-editor" in Path(f"/proc/{p}/cmdline").read_bytes()
    ]
    os.kill(pid, signal.SIGKILL)
    # until() is bounded below the 15-second fallback timeout: exercise pidfd readiness.
    until(
        "editor death rolled back preview",
        lambda: b"output scale 1 aurora-0" in events.read_bytes()[at:],
        client,
    )
    assert not record.exists(), "preview or rollback saved an unconfirmed layout"
    # A fresh editor can confirm after all virtual targets submit; driving a
    # mnemonic before the compositor acknowledgement must not be necessary.
    baseline = log.stat().st_size
    key("Super_L+Shift_L+d")
    until(
        "replacement editor ready",
        lambda: all(
            tag in log.read_bytes()[baseline:]
            for tag in (b"editor focused", b"editor inventory ready")
        ),
        comp,
    )
    for step in range(5):
        pos = log.stat().st_size
        key("Up")
        key("alt+p")
        until(
            "complete preview presented to editor",
            lambda: b"editor preview presented" in log.read_bytes()[pos:],
            comp,
        )
        key("alt+k" if step == 4 else "alt+r")
        until(
            "confirmed or reverted editor refreshed",
            lambda: b"editor inventory ready" in log.read_bytes()[pos:],
            comp,
        )
        if step < 4:
            assert not record.exists(), "explicit Revert saved a layout"
    lines = record.read_text().splitlines()
    assert len(lines) == 3 and lines[0] == "aurora-0", lines
    assert [r.split()[3] for r in lines[1:]] == ["2", "1"], lines
    plain = re.sub(r"\x1b\[[0-9;]*m", "", log.read_text())
    durations = [int(v) for v in re.findall(r"preview_present_us=(\d+)", plain)]
    assert len(durations) >= 5, durations
    print(
        "::notice title=Nested preview presentation::"
        + json.dumps(
            {
                "unit": "us",
                "samples": durations,
                "median": median(durations),
                "p95": sorted(durations)[(95 * len(durations) + 99) // 100 - 1],
            }
        )
    )
    comp.send_signal(signal.SIGINT)
    assert comp.wait(timeout=6) == 0
