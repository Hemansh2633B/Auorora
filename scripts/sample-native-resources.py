#!/usr/bin/env python3
"""Optional hardware-test sampler: only measure this supervisor's two named children."""

import os
import sys
import time
from pathlib import Path

supervisor, compositor = map(int, sys.argv[1:3])
root = Path("/proc")
print("monotonic_s\tprocess\tpid\tpss_kib\tcpu_pct_one_core\tfds", flush=True)
last = {}
while os.getppid() == supervisor:
    try:
        children = (
            (root / str(supervisor) / "task" / str(supervisor) / "children")
            .read_text()
            .split()
        )
    except FileNotFoundError:
        break
    live = {}
    for child in children:
        p = root / child
        try:
            name = p.joinpath("exe").readlink().name
            if int(child) != compositor and name not in (
                "aurora-shell",
                "aurora-gtk-shell",
            ):
                continue
            now = time.monotonic()
            fields = p.joinpath("stat").read_text().rsplit(")", 1)[1].split()
            ticks = int(fields[11]) + int(fields[12])
            pss = next(
                line.split()[1]
                for line in p.joinpath("smaps_rollup").read_text().splitlines()
                if line.startswith("Pss:")
            )
            previous = last.get(child)
            cpu = (
                "NA"
                if previous is None
                else f'{100*(ticks-previous[1])/os.sysconf("SC_CLK_TCK")/(now-previous[0]):.3f}'
            )
            fd_count=sum(1 for _ in p.joinpath("fd").iterdir())
            print(f"{now:.3f}\t{name}\t{child}\t{pss}\t{cpu}\t{fd_count}", flush=True)
            live[child] = (now, ticks)
        except (FileNotFoundError, ProcessLookupError, PermissionError, StopIteration):
            pass  # exited or gone between procfs reads
    last = live
    time.sleep(5)
