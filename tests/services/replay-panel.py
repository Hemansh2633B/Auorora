"""Diagnostic only, on the synthetic RPM replay session (not release acceptance)."""

import os
from pathlib import Path
import json
import re
import subprocess as sp
import time
from host_frame import geometry, observe

out = Path(os.environ["AURORA_REVIEW_DIR"])
xd = "/usr/bin/xdotool"
sp.run(
    [xd, "search", "--onlyvisible", "--name", "^Smithay$", "windowfocus", "--sync"],
    check=True,
    timeout=5,
)
info = ["/usr/bin/aurora-session-info", "--compositor-only"]
box = geometry()
end = time.monotonic() + 15
while time.monotonic() < end:
    state = sp.check_output(info, text=True, timeout=12)
    areas = [
        (int(x), int(y), int(w), int(h) - int(wh))
        for w, h, x, y, wh in re.findall(
            r"^output=\d+ \S+ (\d+)x(\d+) at (\d+),(\d+) .* work=\d+x(\d+)\+\d+\+\d+$",
            state,
            re.M,
        )
    ]
    if len(areas) == 2 and all(a[3] >= 36 for a in areas):
        break
    time.sleep(0.05)
else:
    raise AssertionError(state)
from PIL import ImageGrab

root = ImageGrab.grab(xdisplay=os.environ["DISPLAY"])
(out / "geometry.json").write_text(
    json.dumps(dict(root=root.size, host=box, areas=areas))
)
frame, colors = observe(areas, box)
frame.save(out / "host-frame.png")
if out.name == "xtest":
    from panel_chord import panel_chord

    panel_chord()
else:
    trace = sp.run(
        [xd, "key", "--clearmodifiers", "Super_L+F10"],
        check=True,
        capture_output=True,
        text=True,
        env=dict(os.environ, DEBUG="1"),
        timeout=4,
    )
    (out / "synthetic-chord.txt").write_text(trace.stderr + trace.stdout)
end = time.monotonic() + 3
while time.monotonic() < end:
    state = sp.check_output(info, text=True, timeout=12)
    if re.search(r" panel_keyboard=[1-9]", state):
        break
    time.sleep(0.1)
report = dict(
    host=box,
    panels=areas,
    probe_colors=colors,
    state=state.split("backend=")[-1].splitlines()[0],
)
(out / "probe.json").write_text(json.dumps(report, indent=2))
