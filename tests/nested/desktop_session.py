"""Real two-output shell, apps, keyboard/control channel and framebuffer checks."""

import os
import re
import signal
import subprocess
import time
import tomllib
from pathlib import Path
from statistics import median
from PIL import Image, ImageGrab
from interaction import cpu, mouse, pss


def run(stack, work, binary, runtime, start, until, quiet):
    config = Path("examples/desktop.toml").resolve()
    env = os.environ.copy()
    appdir = work / "data" / "applications"
    appdir.mkdir(parents=True, exist_ok=True)
    # Hide host desktop entries, not the shared MIME database. GdkPixbuf
    # uses it to identify the fixture PNG before selecting a decoder.
    (appdir.parent / "mime").symlink_to("/usr/share/mime", target_is_directory=True)
    env.update(XDG_DATA_HOME=str(appdir.parent), XDG_DATA_DIRS=str(work / "no-apps"))
    marker = work / "launched"
    marker.unlink(missing_ok=True)
    probe = work / "startup-recipient"
    probe.write_text("#!/usr/bin/python3\nimport os,sys\nfrom pathlib import Path\nif os.environ.get('XDG_ACTIVATION_TOKEN'): Path(sys.argv[1]).touch()\n")
    probe.chmod(0o700)
    env.pop("XDG_ACTIVATION_TOKEN", None)
    for id, name, cmd in [
        ("a", "Test Amber", "/usr/bin/false"),
        ("b", "Test Blue", f"{probe} {marker}"),
        ("c", "Test Invalid", f"/usr/bin/touch {marker}-bad %Z"),
    ]:
        (appdir / f"{id}.desktop").write_text(
            f"[Desktop Entry]\nType=Application\nName={name}\nKeywords=preview;\nStartupNotify=true\nExec={cmd}\n"
        )
    env["AURORA_RESOURCE_TRACE"] = "1"
    tstart = time.monotonic()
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

    bg = (76, 46, 85)  # distinct from the configured solid fallback
    wallpaper = work / "session wallpaper.png"
    # A native-sized flat field gives exact RGB oracles independent of the
    # image scaler’s interpolation and rounding at extreme magnifications.
    Image.new("RGB", (1280, 800), bg).save(wallpaper)
    env["AURORA_WALLPAPER"] = str(wallpaper)
    shell = shell_start()
    # Probe the configured chrome token, not a historical palette. The
    # wallpaper oracle above is intentionally independent of this color.
    with Path("services/settings/design.toml").open("rb") as f:
        panel = tuple(tomllib.load(f)["dark"][0].to_bytes(3, "big"))
    accent = (133, 224, 189)
    red = (166, 53, 58)
    blue = (46, 96, 167)

    def px(x, y):
        return ImageGrab.grab().convert("RGB").getpixel((x, y))

    def wait(desc, pred):
        until(desc, pred, comp)

    def key(k):
        mouse("key", "super+" + k)

    def has_panels(frame):
        return frame.getpixel((3, 4)) == panel and frame.getpixel((643, 4)) == panel

    def panels():
        frame = ImageGrab.grab().convert("RGB")
        return has_panels(frame) and frame.getpixel((643, 790)) == bg

    try:
        wait("two shell panels and wallpaper", panels)
    except TimeoutError as error:
        frame = ImageGrab.grab().convert("RGB")
        samples = [frame.getpixel(p) for p in ((3, 4), (643, 4), (643, 790))]
        raise AssertionError(f"panel/panel/wallpaper RGB: {samples}, expected {[panel, panel, bg]}") from error

    startup = time.monotonic() - tstart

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
    wait(
        "native wl_output membership",
        lambda: "output enter aurora-0" in al.read_text()
        and "output enter aurora-1" in bl.read_text(),
    )
    layer, ll = start(stack, "layer", [work / "layer"], env)
    orange = (227, 151, 76)

    def cmd(c):
        before = ll.read_text().count(f"processed {c}\n")
        layer.stdin.write(c.encode())
        layer.stdin.flush()
        if c != "q":
            until(
                "layer commit processed",
                lambda: ll.read_text().count(f"processed {c}\n") > before,
                layer,
            )

    wait(
        "only right panel adds margin plus zone",
        lambda: px(650, 42) == orange
        and px(660, 70) == bg
        and px(660, 78) == blue
        and px(20, 60) == red,
    )
    mouse("mousemove", 740, 45, "click", 1, "key", "a")
    wait("on-demand keyboard focus", lambda: "key 30 1" in ll.read_text())
    cmd("p")
    wait("layer XDG popup extends below panel", lambda: px(662, 72) == (33, 52, 223))
    cmd("d")
    cmd("u")
    wait("null commit releases zone", lambda: px(660, 60) == blue)
    cmd("m")
    wait("new initial configure after layer unmap", lambda: px(650, 42) == orange)
    for kind in [0, 1, 2, 3]:
        cmd(str(kind))
        wait(
            f"layer {kind} relative to app",
            lambda: px(740, 100) == (blue if kind < 2 else orange),
        )
    cmd("e")
    mouse("key", "a")
    wait("exclusive focus", lambda: ll.read_text().count("key 30 1") >= 2)
    cmd("i")
    mouse("mousemove", 740, 100, "click", 1)
    wait(
        "empty input region passes pointer through",
        lambda: "button 272 1" in bl.read_text(),
    )
    cmd("q")
    assert layer.wait(timeout=5) == 0
    wait("layer destruction erases surface", lambda: px(740, 100) == blue)
    mouse("key", "a")
    wait("keyboard restored to application", lambda: "key 30 1" in bl.read_text())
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
    wait(
        "leave B and enter A",
        lambda: "output leave aurora-1" in bl.read_text()
        and "output enter aurora-0" in bl.read_text(),
    )
    key("o")
    wait("transfer back", lambda: px(660, 60) == blue and px(616, 770) == red)
    mouse("mousemove", 660, 12, "click", 1)
    wait(
        "launcher opens on panel output",
        lambda: px(720, 273) == panel or px(720, 274) == panel,
    )
    mouse("key", "Escape")
    wait("overlay gone", lambda: px(720, 273) == blue)
    mouse("mousemove", 760, 150, "click", 1)
    key("d")
    wait("shortcut overlay", lambda: px(720, 273) == panel or px(720, 274) == panel)
    dest = os.getenv("AURORA_EVIDENCE_DIR")
    if dest:
        Path(dest).mkdir(parents=True, exist_ok=True)
        ImageGrab.grab().save(Path(dest) / "launcher.png")
    # Change installation twice without reopening, typing again or touching
    # the panel. The selected result paints a tall accent stripe; compare the
    # result area only (not the search text, cursor, clock or desktop).
    def result_selected():
        region = ImageGrab.grab().convert("RGB").crop((726, 330, 729, 405))
        return any(n >= 90 and color == accent for n, color in region.getcolors(225))

    mouse("type", "no-results")
    wait("initial query has no selected application", lambda: not result_selected())
    live = appdir / "live.desktop"
    for _ in range(2):
        temp = live.with_suffix(".tmp")
        temp.write_text("[Desktop Entry]\nType=Application\nName=no-results fixture\nExec=/usr/bin/false\n")
        temp.replace(live)
        wait("installed result painted without further input", result_selected)
        live.unlink()
        wait("uninstalled result erased without further input", lambda: not result_selected())
    mouse("key", "Return")
    assert not marker.exists()
    mouse("key", "Escape")
    wait("restore app focus", lambda: px(720, 273) == blue)
    key("d")
    wait("reopen launcher", lambda: px(720, 273) == panel or px(720, 274) == panel)
    mouse("type", "preview")
    mouse("key", "End", "Page_Up", "Home", "Down", "KP_Enter")
    wait("selected real desktop entry executes", marker.exists)
    assert not (work / "launched-bad").exists()
    wait("launcher closes on activation", lambda: px(720, 273) == blue)
    for _ in range(2):
        shell.send_signal(signal.SIGINT)
        assert shell.wait(timeout=5) == 0
        wait(
            "panel destruction releases work area",
            lambda: px(13, 13) == red and px(653, 13) == blue,
        )
        shell = shell_start()
        wait("shell restart reserves space again", panels)
    key("m")
    wait(
        "maximize uses right work area",
        lambda: px(640, 36) == blue and px(640, 35) == panel,
    )
    key("f")
    wait(
        "fullscreen configure includes reserved area",
        lambda: "configure 640 800" in bl.read_text(),
    )
    key("o")
    wait(
        "transferred fullscreen clips to left output",
        lambda: px(0, 40) == blue and px(660, 60) == bg,
    )
    key("f")
    key("m")
    wait(
        "return to tile on new owner", lambda: px(615, 770) == blue and px(3, 40) == bg
    )
    key("o")
    wait("restored on right", lambda: px(660, 60) == blue)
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
    counts = re.findall(
        r"clients=(\d+) surfaces=(\d+)",
        re.sub(r"\x1b\[[0-9;]*m", "", trace.read_text()),
    )
    assert counts[-1] == ("3", "6"), counts[-8:]
    cp, sp = pss(comp.pid), pss(shell.pid)
    print(
        f"::notice::desktop preview: compositor={cp}KiB shell={sp}KiB combined={cp+sp}KiB; idle {dt:.1f}s compositor={100*(cpu(comp.pid)-c0)/dt:.2f}% shell={100*(cpu(shell.pid)-s0)/dt:.2f}% frames={frames}; submit_us median={median(timings)} p95={sorted(timings)[(len(timings)-1)*95//100]} n={len(timings)}; startup_to_pixels={startup:.3f}s; 2 outputs clients={counts[-1][0]} surfaces={counts[-1][1]}",
        flush=True,
    )
    tstop = time.monotonic()
    comp.send_signal(signal.SIGINT)
    assert comp.wait(timeout=5) == 0
    print(
        f"::notice::desktop compositor SIGINT to exit {time.monotonic()-tstop:.3f}s",
        flush=True,
    )
    scaled = work / "scaled.toml"
    scaled.write_text(
        config.read_text()
        .replace("scale = 1", "scale = 2")
        .replace('layout = "horizontal"', 'layout = "vertical"')
    )
    comp, restarted_log = start(
        stack, "restarted-desktop", [binary, "--config", scaled], os.environ.copy()
    )
    wait(
        "new compositor accepted reconnecting shell",
        lambda: "Wayland client connected" in restarted_log.read_text(),
    )
    wait(
        "two stacked scale-two outputs after reconnect",
        lambda: px(3, 4) == panel and px(3, 404) == panel and px(3, 442) == bg,
    )
    shell.send_signal(signal.SIGINT)
    assert shell.wait(timeout=5) == 0
    comp.send_signal(signal.SIGINT)
    assert comp.wait(timeout=5) == 0
    # Public entry point: host X11 is still the isolated Xvfb from the harness.
    sentinel = runtime / "untouched"
    sentinel.write_text("keep")
    session, _ = start(
        stack,
        "session",
        ["scripts/run-nested-session.sh", "--config", config],
        os.environ.copy(),
    )
    # Unlike the directly launched shell above, the public entry point picks
    # real artwork. Observe the artwork on both outputs, not the fixture RGB.
    def session_shell():
        children = (
            Path(f"/proc/{session.pid}/task/{session.pid}/children").read_text().split()
        )
        for child in children:
            comm = Path(f"/proc/{child}/comm")
            if comm.exists() and comm.read_text().strip() == "aurora-shell":
                return int(child)
        return None

    # Keep the pointer off the wallpaper; compare both complete interiors, not
    # a single patch which can legitimately be all black in bundled artwork.
    until("session has separate shell child", session_shell, session)
    mouse("mousemove", 1270, 12)
    observation = {}

    def session_art():
        frame = ImageGrab.grab().convert("RGB")
        left = frame.crop((24, 70, 616, 788))
        right = frame.crop((664, 70, 1256, 788))
        pixels = left.tobytes()
        observation.update(panels=has_panels(frame), nonuniform=left.getcolors(1) is None,
                           same=pixels == right.tobytes(), panel_samples=[frame.getpixel((x,4)) for x in (3,643)])
        if observation["panels"] and observation["nonuniform"] and observation["same"]:
            return pixels
        return None

    try:
        chosen_art = until("session wallpaper on both outputs", session_art, session)
    except TimeoutError as error:
        # Only expose the public, repo-owned image basename from this fixture.
        child_pid = session_shell()
        chosen = 'unknown'
        if child_pid:
            for item in Path(f"/proc/{child_pid}/environ").read_bytes().split(b"\0"):
                if item.startswith(b"AURORA_WALLPAPER="):
                    image = Path(os.fsdecode(item.partition(b"=")[2]))
                    if image.resolve().parent == Path('wallpapers').resolve():
                        chosen = image.name
        raise AssertionError(f"session artwork {chosen}: {observation}") from error

    child = until("session has separate shell child", session_shell, session)
    os.kill(child, signal.SIGTERM)
    until(
        "supervisor restarts shell",
        lambda: session_shell() not in (None, child) and session_art() == chosen_art,
        session,
    )
    session.terminate()
    assert session.wait(timeout=8) == 143
    assert sentinel.read_text() == "keep" and not list(runtime.glob("aurora-preview.*"))
