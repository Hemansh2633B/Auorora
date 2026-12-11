"""Real two-output shell, apps, keyboard/control channel and framebuffer checks."""

import os
import re
import signal
import subprocess
import time
from pathlib import Path
from statistics import median
from PIL import ImageGrab
from interaction import cpu, mouse, pss


def run(stack, work, binary, runtime, start, until, quiet):
    config = Path("examples/desktop.toml").resolve()
    env = os.environ.copy()
    appdir = work / "data" / "applications"
    appdir.mkdir(parents=True, exist_ok=True)
    env.update(XDG_DATA_HOME=str(appdir.parent), XDG_DATA_DIRS=str(work / "no-apps"))
    marker = work / "launched"
    marker.unlink(missing_ok=True)
    for id, name, cmd in [
        ("a", "Test Amber", "/usr/bin/false"),
        ("b", "Test Blue", f"/usr/bin/touch {marker}"),
        ("c", "Test Invalid", f"/usr/bin/touch {marker}-bad %Z"),
    ]:
        (appdir / f"{id}.desktop").write_text(
            f"[Desktop Entry]\nType=Application\nName={name}\nKeywords=preview;\nExec={cmd}\n"
        )
    comp, trace = start(stack, "desktop", [binary, "--config", config], env)
    sock = until(
        "desktop ready",
        lambda: next(iter(runtime.glob("aurora-control-wayland-*")), None),
        comp,
    )
    env.update(WAYLAND_DISPLAY=sock.name.removeprefix("aurora-control-"))
    wid = (
        subprocess.check_output(
            ["xdotool", "search", "--onlyvisible", "--name", "^Smithay$"], text=True
        )
        .strip()
        .splitlines()[-1]
    )
    mouse("windowfocus", "--sync", wid)

    def shell_start():
        return start(
            stack,
            "shell",
            [Path(binary).with_name("aurora-shell"), "--config", config],
            env,
        )[0]

    shell = shell_start()
    bg = (24, 43, 55)
    panel = (21, 35, 45)
    accent = (133, 224, 189)
    red = (166, 53, 58)
    blue = (46, 96, 167)

    def px(x, y):
        return ImageGrab.grab().convert("RGB").getpixel((x, y))

    def wait(desc, pred):
        until(desc, pred, comp)

    def key(k):
        mouse("key", "super+" + k)

    def panels():
        return px(3, 4) == panel and px(643, 4) == panel and px(643, 790) == bg

    wait("two shell panels and wallpaper", panels)

    def launch(rgb, x):
        mouse("mousemove", x, 180)
        time.sleep(0.1)
        p, log = start(
            stack, "colored-app", [work / "pattern"], dict(env, AURORA_TEST_RGB=rgb)
        )
        until("native app frame", lambda: "frame\n" in log.read_text(), p)
        return p, log

    a, al = launch("a6353a", 100)
    wait(
        "left work area",
        lambda: px(13, 48) == red and px(600, 780) == red and px(13, 42) == bg,
    )
    b, bl = launch("2e60a7", 800)
    wait(
        "independent right work area",
        lambda: px(653, 48) == blue and px(1260, 780) == blue and px(13, 48) == red,
    )
    mouse("mousemove", 780, 180, "click", 1)
    wait("pointer delivered to right app", lambda: "button 272 1" in bl.read_text())
    mouse("mousemove", 96 + 28 + 7, 15, "click", 1)
    wait(
        "workspace click reflected on both panels",
        lambda: px(132, 34) == accent
        and px(772, 34) == accent
        and px(20, 60) == bg
        and px(660, 60) == bg,
    )
    key("1")
    wait(
        "keyboard workspace restoration",
        lambda: px(100, 34) == accent and px(660, 60) == blue,
    )
    key("o")
    wait(
        "move focused client left",
        lambda: px(660, 60) == bg and px(616, 770) == blue and px(16, 770) == red,
    )
    key("o")
    wait("transfer back", lambda: px(660, 60) == blue and px(616, 770) == red)
    mouse("mousemove", 660, 12, "click", 1)
    wait(
        "launcher opens on panel output",
        lambda: px(720, 264) == panel or px(720, 263) == panel,
    )
    mouse("key", "Escape")
    wait("overlay gone", lambda: px(720, 264) == blue)
    mouse("mousemove", 760, 150, "click", 1)
    key("d")
    wait("shortcut overlay", lambda: px(720, 264) == panel or px(720, 263) == panel)
    mouse("type", "no-results")
    mouse("key", "Return")
    assert not marker.exists()
    mouse("key", "Escape")
    wait("restore app focus", lambda: px(720, 264) == blue)
    key("d")
    wait("reopen launcher", lambda: px(720, 264) == panel or px(720, 263) == panel)
    mouse("type", "preview")
    mouse("key", "Down", "Return")
    wait("selected real desktop entry executes", marker.exists)
    assert not (work / "launched-bad").exists()
    wait("launcher closes on activation", lambda: px(720, 264) == blue)
    for _ in range(2):
        shell.send_signal(signal.SIGINT)
        assert shell.wait(timeout=5) == 0
        wait(
            "panel destruction releases work area",
            lambda: px(13, 13) == red and px(653, 13) == blue,
        )
        shell = shell_start()
        wait("shell restart reserves space again", panels)
    for width in (1100, 1280, 1000, 1280):
        mouse("windowsize", wid, width, 800)
        wait(
            "host resize reslices outputs",
            lambda: px(width // 2 + 15, 60) == blue and px(width // 2 - 16, 60) == red,
        )
    key("shift+o")
    wait(
        "output removal migrates both windows",
        lambda: px(16, 760) == red and px(1260, 760) == blue and px(652, 4) == panel,
    )
    key("shift+o")
    wait(
        "recreate output without stealing migrated windows",
        lambda: px(616, 760) == blue and px(660, 760) == bg,
    )
    key("o")
    wait(
        "send to recreated output", lambda: px(660, 760) == blue and px(616, 760) == red
    )
    quiet(trace)
    dest = os.getenv("AURORA_EVIDENCE_DIR")
    if dest:
        Path(dest).mkdir(parents=True, exist_ok=True)
        ImageGrab.grab().save(Path(dest) / "two-outputs.png")
    secs = int(os.getenv("AURORA_IDLE_SECONDS", "3"))
    assert 1 <= secs <= 3600
    pos = trace.stat().st_size
    t = time.monotonic()
    c0, s0 = cpu(comp.pid), cpu(shell.pid)
    time.sleep(secs)
    dt = time.monotonic() - t
    frames = trace.read_text()[pos:].count("nested frame submitted")
    assert frames <= 4 * (secs // 60 + 1), f"static surfaces submitted {frames} frames"
    timings = [
        int(v)
        for v in re.findall(
            r"render_us=(\d+)", re.sub(r"\x1b\[[0-9;]*m", "", trace.read_text())
        )
    ]
    cp, sp = pss(comp.pid), pss(shell.pid)
    print(
        f"::notice::desktop preview: compositor={cp}KiB shell={sp}KiB combined={cp+sp}KiB; idle {dt:.1f}s compositor={100*(cpu(comp.pid)-c0)/dt:.2f}% shell={100*(cpu(shell.pid)-s0)/dt:.2f}% frames={frames}; submit_us median={median(timings)} n={len(timings)}; 2 outputs 3 clients 6 roots",
        flush=True,
    )
    comp.send_signal(signal.SIGINT)
    assert comp.wait(timeout=5) == 0
    comp, _ = start(
        stack, "restarted-desktop", [binary, "--config", config], os.environ.copy()
    )
    wait("shell reconnects to restarted compositor", panels)
    shell.send_signal(signal.SIGINT)
    assert shell.wait(timeout=5) == 0
    comp.send_signal(signal.SIGINT)
    assert comp.wait(timeout=5) == 0
