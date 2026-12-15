"""Within-process controls after (not part of) the original measured workload."""

import json
import os
from pathlib import Path
import time
from report import bounds


def run(pid, output, choose, click, key, wait, named):
    import pyatspi

    hz = os.sysconf("SC_CLK_TCK")

    def point():
        def ticks(path):
            f = path.read_text().rsplit(")", 1)[1].split()
            return int(f[11]) + int(f[12])

        root = Path("/proc", str(pid))
        return (
            time.monotonic(),
            ticks(root / "stat"),
            ticks(root / "task" / str(pid) / "stat"),
        )

    def phase():
        # Allow focus animations to settle. 4 consecutive 2s intervals at
        # the unmodified default refresh rate; report resolution and sample n.
        time.sleep(0.5)
        a = point()
        begin = a[0]
        data = [[], []]
        for _ in range(4):
            time.sleep(2)
            b = point()
            for i, series in enumerate(data, 1):
                series.append(100 * (b[i] - a[i]) / (hz * (b[0] - a[0])))
            a = b
        return {
            "start_mono_s": begin,
            "end_mono_s": a[0],
            "process_pct": bounds(data[0]),
            "main_thread_pct": bounds(data[1]),
        }

    report = {"as_left_by_workload": phase()}
    choose("system monitor")

    def monitor_active():
        window = named("Aurora System Monitor")
        return window and window.getState().contains(pyatspi.STATE_ACTIVE)

    wait(monitor_active, "active monitor window for decay probe")
    report["foreground_sampling"] = phase()
    click("Pause")
    wait(
        lambda: named("Pause").getState().contains(pyatspi.STATE_PRESSED),
        "paused monitor",
    )
    report["foreground_paused"] = phase()
    click("Pause")
    wait(
        lambda: not named("Pause").getState().contains(pyatspi.STATE_PRESSED),
        "resumed monitor",
    )
    key("Super_L+2")
    report["other_workspace_sampling"] = phase()
    key("Super_L+1")
    (output / "monitor-decay.json").write_text(json.dumps(report, indent=2))
    print(
        "::notice title=Monitor visibility controls::"
        + json.dumps(report, separators=(",", ":")),
        flush=True,
    )
