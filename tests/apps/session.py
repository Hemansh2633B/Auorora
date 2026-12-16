"""Nested suite contract. Only synthetic files/terminal input on a private Xvfb.
Run after `cargo build --workspace --no-default-features --locked`, from repository root.
"""

from pathlib import Path
from contextlib import ExitStack
import argparse, json, os, subprocess as sp, tempfile, time
from PIL import ImageChops, ImageGrab

parser = argparse.ArgumentParser()
parser.add_argument("--output", type=Path, required=True)
parser.add_argument("--seconds", type=int, default=0)
parser.add_argument("--panel-count", type=int, choices=(1, 2))
parser.add_argument("--live-panels", action="store_true")
parser.add_argument("--portal-review", action="store_true")
parser.add_argument("--shell-review", action="store_true")
parser.add_argument(
    "--contrast-bottom",
    action="store_true",
    help="exercise bottom panels with HighContrast and larger text",
)
parser.add_argument("--activity-seconds", type=int, choices=(300, 600), default=300)
args = parser.parse_args()
assert args.seconds in (0, 1800) and (not args.contrast_bottom or args.shell_review)
out = args.output.resolve()
out.mkdir(parents=True, exist_ok=True)
bin_dir = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve() / "debug"
assert os.environ.get("DISPLAY") and not os.environ.get("WAYLAND_DISPLAY"), (
    "requires isolated Xvfb"
)


def wait(f, what, timeout=12):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if r := f():
            return r
        time.sleep(0.04)
    raise TimeoutError(what)


def stop(p):
    if p.poll() is None:
        p.terminate()
        try:
            p.wait(timeout=8)
        except sp.TimeoutExpired:
            p.kill()
            p.wait()


def sample(pid):
    p = Path("/proc", str(pid))
    f = (p / "stat").read_text().rsplit(")", 1)[1].split()
    return {
        "pid": pid,
        "ticks": int(f[11]) + int(f[12]),
        "start_ticks": int(f[19]),
        "pss_kib": int(
            next(
                l.split()[1]
                for l in (p / "smaps_rollup").read_text().splitlines()
                if l.startswith("Pss:")
            )
        ),
        "fds": len(list((p / "fd").iterdir())),
    }


def descendants(pid):
    try:
        kids = list(
            map(int, Path(f"/proc/{pid}/task/{pid}/children").read_text().split())
        )
    except FileNotFoundError:
        return []
    return kids + [c for k in kids for c in descendants(k)]


def key(k):
    sp.run(["xdotool", "key", "--clearmodifiers", k], check=True, timeout=4)


def type_text(s):
    sp.run(
        ["xdotool", "type", "--clearmodifiers", "--delay", "2", s],
        check=True,
        timeout=8,
    )


with tempfile.TemporaryDirectory(prefix="s", dir="/tmp") as t, ExitStack() as cleanup:
    root = Path(t)
    home = root / "home"
    home.mkdir()
    r = root / "r"
    r.mkdir(mode=0o700)
    folder = home / "Documents"
    folder.mkdir()
    (folder / "Welcome.txt").write_text("Aurora file-manager fixture\n")
    (folder / "Pictures").mkdir()
    (folder / "Notes").mkdir()
    (folder / "雪.txt").write_text("snow")
    (folder / ".hidden").touch()
    (home / "prompt").touch()
    env = dict(
        os.environ,
        CARGO_HOME=os.environ.get("CARGO_HOME", str(Path.home() / ".cargo")),
        RUSTUP_HOME=os.environ.get("RUSTUP_HOME", str(Path.home() / ".rustup")),
        CARGO_TARGET_DIR=str(bin_dir.parent),
        HOME=str(home),
        SHELL="/bin/bash",
        LC_ALL="C.UTF-8",
        XDG_RUNTIME_DIR=str(r),
        LIBGL_ALWAYS_SOFTWARE="1",
        GSK_RENDERER="cairo",
        GTK_A11Y="atspi",
        DBUS_SYSTEM_BUS_ADDRESS="unix:path=" + t + "/nosystem",
    )
    command = ["scripts/run-integrated-preview.sh"]
    if args.shell_review:
        env["AURORA_GTK_SHELL"] = "1"
        desktop = home / "desktop-fixture"
        desktop.mkdir(mode=0o700)
        env["AURORA_DESKTOP_DIR"] = str(desktop)
        config = Path("examples/desktop.toml")
        if args.contrast_bottom:
            env.update(GTK_THEME="HighContrast", GDK_DPI_SCALE="1.35")
            text = config.read_text().replace(
                'panel_edge = "top"',
                'panel_edge = "bottom"\ngtk_theme = "HighContrast"',
            )
            config = root / "bottom.toml"
            config.write_text(text)
        command.extend(["--config", str(config)])
    if args.panel_count:
        text = (
            Path("examples/panels.toml")
            .read_text()
            .replace('output = "aurora-0"', 'output = "aurora-1"')
        )
        if args.panel_count == 1:
            text = text.rsplit("[[shell.panels]]", 1)[0]
        config = root / "panels.toml"
        config.write_text(text)
        command.extend(["--config", str(config)])
    supervisor = sp.Popen(command, env=env, start_new_session=True)
    cleanup.callback(stop, supervisor)
    sock = wait(lambda: next(r.glob("*/runtime/*/bus"), None), "private bus", 100)
    runtime = sock.parent
    way = next(runtime.glob("aurora-control-wayland-*")).name.removeprefix(
        "aurora-control-"
    )
    env.update(
        DBUS_SESSION_BUS_ADDRESS="unix:path=" + str(sock),
        WAYLAND_DISPLAY=way,
        GDK_BACKEND="wayland",
        XDG_RUNTIME_DIR=str(runtime),
        XDG_STATE_HOME=str(runtime.parent.parent / "state"),
        XDG_CONFIG_HOME=str(runtime.parent.parent / "config"),
        XDG_DATA_HOME=str(runtime.parent.parent / "data"),
    )
    os.environ.update(env)
    import pyatspi

    def node(pred):
        for a in pyatspi.Registry.getDesktop(0):
            try:
                item = pyatspi.findDescendant(
                    a,
                    lambda n: n.getState().contains(pyatspi.STATE_SHOWING) and pred(n),
                )
                if item:
                    return item
            except (RuntimeError, LookupError):
                pass

    def named(name):
        return node(lambda n: n.name == name)

    def click(name):
        def activate():
            n = named(name)
            return n and n.queryAction().doAction(0)

        wait(activate, name)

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
    if args.live_panels:
        import panel_review

        shell = (
            "aurora-gtk-shell" if env.get("AURORA_GTK_SHELL") == "1" else "aurora-shell"
        )

        def live_owner():
            for pid in descendants(supervisor.pid):
                try:
                    if Path("/proc", str(pid), "exe").readlink().name == shell:
                        return pid
                except FileNotFoundError:
                    continue

        panel_review.live_edits(bin_dir / "aurora-session-info", wait, live_owner)
        supervisor.terminate()
        assert supervisor.wait(timeout=20) == 143 and not list(r.iterdir())
        raise SystemExit(0)
    if args.portal_review:
        # A private bus socket exists before its supervisor starts the portal.
        # Observe ownership without starting a competing activatable frontend.
        sp.run(
            [
                "gdbus",
                "wait",
                "--session",
                "--timeout",
                "20",
                "org.freedesktop.portal.Desktop",
            ],
            check=True,
            timeout=22,
        )
        sp.run(
            ["/usr/bin/python3", "tests/services/portal-client.py"],
            env=dict(
                env,
                AURORA_TEST_NESTED_PORTAL="1",
                AURORA_PORTAL_TEST_BACKEND=str(bin_dir / "aurora-portal"),
            ),
            check=True,
            timeout=120,
        )
        supervisor.terminate()
        assert supervisor.wait(timeout=20) == 143 and not list(r.iterdir())
        raise SystemExit(0)
    if args.panel_count:
        import panel_review

        panel_review.run(
            out, bin_dir, supervisor, descendants, wait, key, sample, args.panel_count
        )
        supervisor.terminate()
        assert supervisor.wait(timeout=20) == 143 and not list(r.iterdir())
        raise SystemExit(0)
    if args.shell_review:
        import shell_review

        try:
            shell_review.run(
                wait,
                named,
                node,
                key,
                type_text,
                supervisor,
                descendants,
                out,
                bottom=args.contrast_bottom,
            )
            if not args.contrast_bottom:
                import desktop_census

                desktop_census.run(
                    bin_dir,
                    out,
                    env,
                    supervisor,
                    wait,
                    named,
                    sample,
                    descendants,
                    key,
                    stop,
                )
        except Exception:
            for name in ("compositor.log", "shell.log"):
                path = runtime / name
                if path.is_file():
                    print(name, path.read_text(errors="replace")[-1000:], flush=True)
            raise
        supervisor.terminate()
        assert supervisor.wait(timeout=20) == 143 and not list(r.iterdir())
        raise SystemExit(0)
    expected_shell = (
        "aurora-gtk-shell" if env.get("AURORA_GTK_SHELL") == "1" else "aurora-shell"
    )
    wait(
        lambda: any(
            Path("/proc", str(p), "comm").read_text().strip() == expected_shell[:15]
            for p in descendants(supervisor.pid)
            if Path("/proc", str(p), "comm").exists()
        ),
        "shell ready",
    )
    time.sleep(0.5)
    samples = []
    apps = {}
    starts = []
    marker = home / "pty-result"

    def host_pixels():
        return ImageGrab.grab(xdisplay=os.environ["DISPLAY"]).convert("RGB")

    def start(binary, ready, *argv, profile=False):
        frame = host_pixels()
        start = time.monotonic()
        # Profile the final, controlled short session only. No trace I/O in
        # either treatment of the long baseline/candidate comparison.
        err = (
            cleanup.enter_context((root / "monitor-stderr").open("w"))
            if profile
            else None
        )
        proc = sp.Popen(
            [bin_dir / ("aurora-" + binary), *argv],
            env=dict(env, AURORA_MONITOR_PROFILE="1") if profile else env,
            cwd=home,
            stderr=err,
        )
        cleanup.callback(stop, proc)
        apps[binary] = proc

        def changed():
            assert proc.poll() is None, binary
            region = (140, 140, 620, 420)
            return ImageChops.difference(
                frame.crop(region), host_pixels().crop(region)
            ).getbbox()

        try:
            wait(changed, "first rendered pixels: " + binary)
        except TimeoutError:
            # Only on this isolated synthetic host: retain evidence instead of
            # widening the probe or counting a mapped-but-blank window.
            frame.save(out / f"{binary}-before-timeout.png")
            host_pixels().save(out / f"{binary}-at-timeout.png")
            raise
        first = time.monotonic() - start
        wait(ready, "first usable control: " + binary)
        starts.append(
            {
                "app": binary,
                "frame_ms": first * 1000,
                "usable_ms": (time.monotonic() - start) * 1000,
                **sample(proc.pid),
            }
        )
        return proc

    def capture(binary):
        time.sleep(0.25)
        host_pixels().save(out / (binary + ".png"))

    def close(binary):
        key("ctrl+q")
        assert apps[binary].wait(timeout=8) == 0
        del apps[binary]

    files = start("files", lambda: named("Welcome.txt"), folder)
    key("ctrl+shift+n")
    wait(lambda: named("Create folder"), "new folder dialog")
    type_text("Created by Aurora")
    key("Return")
    wait(lambda: (folder / "Created by Aurora").is_dir(), "folder created")
    wait(lambda: named("Created by Aurora"), "folder visible")
    capture("files")
    # ShowItems selects the source in a real manager window. Use window
    # actions rather than poking at the transfer implementation directly.
    payload = folder / "transfer.bin"
    payload.write_bytes(b"file fixture\0" * (1 << 20))
    dest = folder / "Created by Aurora"
    sp.run(
        [
            "gdbus",
            "call",
            "--session",
            "--dest",
            "org.freedesktop.FileManager1",
            "--object-path",
            "/org/freedesktop/FileManager1",
            "--method",
            "org.freedesktop.FileManager1.ShowItems",
            str([payload.as_uri()]),
            "",
        ],
        check=True,
        timeout=5,
        env=env,
    )
    wait(lambda: named("transfer.bin"), "ShowItems enumerated source")
    wait(lambda: named("1 selected"), "FileManager1 selection applied")
    key("ctrl+c")
    wait(lambda: named("1 items ready to paste"), "ShowItems selected requested item")
    key("ctrl+l")
    type_text(str(dest))
    key("Return")
    wait(lambda: named("No matching items"), "empty destination")
    begin = time.monotonic()
    key("ctrl+v")
    wait(
        lambda: named("transfer.bin") and (dest / payload.name).is_file(),
        "transfer published",
    )
    copy_ms = (time.monotonic() - begin) * 1000
    assert (dest / payload.name).read_bytes() == payload.read_bytes()
    close("files")

    def term_ready():
        return named("New tab") and any(
            Path("/proc", str(p), "comm").read_text().strip() == "bash"
            for p in descendants(apps["terminal"].pid)
            if Path("/proc", str(p), "comm").is_file()
        )

    term = start("terminal", term_ready)
    type_text(
        "printf '\\033[36mAurora PTY\\033[0m · Unicode \\316\\273\\n'; printf '%s\\n' \"$$\" > pty-result"
    )
    key("Return")
    pid = int(
        wait(
            lambda: marker.read_text().strip() if marker.exists() else "",
            "interactive shell",
        )
    )
    type_text("stty size > size-before; printf '\\316\\273' > unicode")
    key("Return")
    wait(
        lambda: (
            (home / "unicode").exists()
            and (home / "unicode").read_bytes() == "λ".encode()
        ),
        "UTF-8 PTY input/output fixture",
    )
    key("Super_L+m")
    time.sleep(0.45)
    type_text("stty size > size-after")
    key("Return")
    wait(
        lambda: (
            (home / "size-after").exists()
            and (home / "size-after").read_bytes()
            != (home / "size-before").read_bytes()
        ),
        "PTY resized",
    )
    key("Super_L+m")
    burst = time.monotonic()
    type_text("seq 1 15000; printf done > burst-end")
    key("Return")
    wait(lambda: (home / "burst-end").exists(), "terminal output burst")
    burst_ms = (time.monotonic() - burst) * 1000
    type_text("clear; printf '\\033[36mAurora PTY\\033[0m  Unicode \\316\\273\\n'")
    key("Return")
    key("ctrl+shift+t")
    wait(
        lambda: (
            len(
                [
                    p
                    for p in descendants(term.pid)
                    if Path("/proc", str(p), "comm").exists()
                    and Path("/proc", str(p), "comm").read_text().strip() == "bash"
                ]
            )
            >= 2
        ),
        "two PTY shells",
    )
    type_text("sleep 30")
    key("Return")
    key("ctrl+c")
    type_text("printf ok > interrupted")
    key("Return")
    wait(lambda: (home / "interrupted").exists(), "Ctrl+C restored shell")
    key("ctrl+d")
    wait(lambda: node(lambda n: n.name.startswith("Exited (")), "EOF reaped child")
    key("ctrl+shift+w")
    capture("terminal")
    close("terminal")
    wait(lambda: not Path("/proc", str(pid)).exists(), "shell cleaned up")
    monitor = start(
        "system-monitor", lambda: node(lambda n: "readable processes" in n.name)
    )
    wait(
        lambda: node(
            lambda n: n.name.startswith("CPU ") and "%" in n.name.split("Memory")[0]
        ),
        "CPU delta displayed",
    )
    time.sleep(2.1)
    click("Pause")
    capture("system-monitor")
    # Only ever signal this synthetic owned child. Filter by its exact PID;
    # confirm both the displayed row and the PID-bearing confirmation text.
    fixture = sp.Popen(["/bin/sleep", "90"])
    cleanup.callback(stop, fixture)
    click("Pause")
    key("ctrl+f")
    type_text(str(fixture.pid))
    row = wait(
        lambda: node(lambda n: n.name.strip().startswith(f"{fixture.pid}   sleep")),
        "owned test process row",
    )
    process_row = row.parent
    assert process_row.parent.querySelection().selectChild(
        process_row.getIndexInParent()
    )
    click("Details")
    wait(
        lambda: node(lambda n: f"PID {fixture.pid} · UID" in n.name), "identity details"
    )
    click("Force terminate")
    wait(
        lambda: node(lambda n: f"Force terminate sleep (PID {fixture.pid})?" in n.name),
        "force confirmation",
    )
    key("Escape")
    assert fixture.poll() is None
    click("Terminate")
    wait(
        lambda: node(lambda n: f"Terminate sleep (PID {fixture.pid})?" in n.name),
        "terminate confirmation",
    )
    dialog = wait(
        lambda: node(
            lambda n: (
                n.getRole() in (pyatspi.ROLE_ALERT, pyatspi.ROLE_DIALOG)
                and pyatspi.findDescendant(
                    n, lambda c: c.name == f"Terminate sleep (PID {fixture.pid})?"
                )
            )
        ),
        "confirmed fixture identity",
    )
    button = pyatspi.findDescendant(
        dialog,
        lambda c: c.name == "Terminate" and c.getRole() == pyatspi.ROLE_PUSH_BUTTON,
    )
    assert button and button.queryAction().doAction(0)
    assert fixture.wait(timeout=5) == -15
    close("system-monitor")
    launches = [
        ("files", lambda: named("Welcome.txt"), [folder]),
        ("terminal", term_ready, []),
        ("system-monitor", lambda: node(lambda n: "readable processes" in n.name), []),
    ]
    # Warm repeated single-process launches; do not call this a cold-cache
    # benchmark. Each cycle actually closes the last window and waits for exit.
    for binary, ready, argv in launches:
        for _ in range(4):
            start(binary, ready, *argv)
            close(binary)
            time.sleep(0.15)
    for binary, ready, argv in launches:
        start(
            binary,
            ready,
            *argv,
            profile=args.seconds == 0 and binary == "system-monitor",
        )

    def snapshot(phase):
        data = {k: sample(p.pid) for k, p in apps.items()}
        monitor_pid = apps["system-monitor"].pid
        stat = (
            Path(f"/proc/{monitor_pid}/task/{monitor_pid}/stat")
            .read_text()
            .rsplit(")", 1)[1]
            .split()
        )
        data["system-monitor"]["ui_ticks"] = int(stat[11]) + int(stat[12])
        data["system-monitor"]["threads"] = int(stat[17])
        total = 0
        components = {}
        missing = []
        observed_tree = set(
            descendants(supervisor.pid)
            + [p.pid for p in apps.values()]
            + [c for p in apps.values() for c in descendants(p.pid)]
        )
        for p in observed_tree:
            try:
                observed = sample(p)
                total += observed["pss_kib"]
                # Only collect named desktop binaries, never command arguments.
                comm = Path(f"/proc/{p}/comm").read_text().strip()
                if comm.startswith("aurora-") or comm in (
                    "Xwayland",
                    "xdg-desktop-por",
                ):
                    components[str(p)] = dict(name=comm, **observed)
            except (FileNotFoundError, ProcessLookupError, StopIteration):
                pass
            except PermissionError:
                missing.append(p)
        samples.append(
            dict(
                time=time.monotonic(),
                phase=phase,
                apps=data,
                components=components,
                sampled_tree_process_count=len(observed_tree),
                readable_session_pss_kib=total,
                unreadable=missing,
            )
        )

    # Select a running task by app/title and require subsequent keyboard input
    # to reach its existing PTY, not an accidental new terminal window.
    def choose_task(title):
        key("Super_L+d")
        time.sleep(0.35)
        type_text("@" + title)
        time.sleep(0.15)
        key("Return")
        time.sleep(0.3)

    choose_task("aurora terminal")
    type_text("printf active > focus-result")
    key("Return")
    wait(
        lambda: (home / "focus-result").is_file(), "task picker restored terminal focus"
    )
    snapshot("reopened")
    start_time = time.monotonic()
    iteration = 0
    post_context = None
    while (elapsed := time.monotonic() - start_time) < args.seconds:
        if 300 <= elapsed < 300 + args.activity_seconds:
            iteration += 1
            if iteration % 3 == 1:
                choose_task("aurora terminal")
                type_text(f"seq 1 1500; printf {iteration} > activity-ack")
                key("Return")
                wait(
                    lambda: (
                        (home / "activity-ack").exists()
                        and (home / "activity-ack").read_text() == str(iteration)
                    ),
                    "activity PTY completion",
                )
            elif iteration % 3 == 2:
                choose_task("aurora files")
                (folder / "activity.txt").write_text(str(iteration))
                key("F5")
                wait(lambda: named("activity.txt"), "activity file refresh")
            else:
                choose_task("system monitor")
                helper = sp.Popen(["/bin/sleep", ".25"])
                helper.wait(3)
                key("Super_L+2")
                key("Super_L+1")
        elif elapsed >= 300 + args.activity_seconds and post_context is None:
            # One passive observation. Do not move focus to make the metric
            # look like idle: the original workload deliberately leaves clients up.
            post_context = {
                "iterations": iteration,
                "last_requested_task": (
                    ("system-monitor", "terminal", "files")[iteration % 3]
                    if iteration
                    else None
                ),
                "atspi_active_suite_apps": [],
            }
            pids = {p.pid: name for name, p in apps.items()}
            for application in pyatspi.Registry.getDesktop(0):
                try:
                    name = pids.get(application.get_process_id())
                    if name and any(
                        w and w.getState().contains(pyatspi.STATE_ACTIVE)
                        for w in application
                    ):
                        post_context["atspi_active_suite_apps"].append(name)
                except (LookupError, RuntimeError, AttributeError):
                    # Empty means not observed, not proof that no window had focus.
                    continue
        time.sleep(5)
        snapshot(
            "idle"
            if elapsed < 300
            else "activity"
            if elapsed < 300 + args.activity_seconds
            else "soak"
        )
    if args.seconds == 0 or expected_shell == "aurora-gtk-shell":
        import monitor_decay

        monitor_decay.run(
            apps["system-monitor"].pid, out, choose_task, click, key, wait, named
        )
    for p in apps.values():
        stop(p)
    trace = root / "monitor-stderr"
    if args.seconds == 0:
        import re

        stages = [
            dict(end_mono_ns=int(t), stage=k, thread_cpu_ns=int(n))
            for t, k, n in re.findall(
                r"^aurora-stage (\d+) (enumeration|sort|chart|table) (\d+)$",
                trace.read_text(),
                re.M,
            )
        ]
        assert {r["stage"] for r in stages} == {
            "enumeration",
            "sort",
            "chart",
            "table",
        }, "incomplete Monitor stage trace"
        (out / "monitor-stages.json").write_text(json.dumps(stages))
    supervisor.terminate()
    assert supervisor.wait(timeout=20) == 143 and not list(r.iterdir())
    (out / "measurements.json").write_text(
        json.dumps(
            dict(
                starts=starts,
                samples=samples,
                copy_bytes=payload.stat().st_size,
                copy_interaction_ms=copy_ms,
                ticks_per_second=os.sysconf("SC_CLK_TCK"),
                duration=args.seconds,
                shell=expected_shell,
                activity_seconds=args.activity_seconds,
                post_activity_context=post_context,
                pty_15000_lines_producer_ms=burst_ms,
            ),
            indent=2,
        )
    )
