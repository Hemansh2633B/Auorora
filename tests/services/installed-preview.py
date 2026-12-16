"""Fedora installed-only preview gate. This Python harness is *not* in the component PATH."""

from contextlib import ExitStack
from pathlib import Path
import ctypes
import multiprocessing
import runpy
import sys
import os
import re
import shutil
import signal
import subprocess as sp
import tempfile
import time

assert os.geteuid() != 0, "test requires an unprivileged graphical user"


def until(predicate, description, seconds=15):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if preview.poll() is not None:
            raise AssertionError("installed supervisor exited")
        result = predicate()
        if result:
            return result
        time.sleep(0.06)
    # The supervisor removes the private logs during teardown. Preserve just
    # the component startup errors from this synthetic profile before then.
    evidence = []
    for log in sorted(run.glob("*/runtime/*/*.log")):
        with log.open("rb") as f:
            f.seek(max(0, log.stat().st_size - 640))
            evidence.append(log.name + ": " + f.read(640).decode(errors="replace"))
    raise AssertionError(description + "; " + " | ".join(evidence))


def stop(proc):
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=8)
        except sp.TimeoutExpired:
            proc.kill()
            proc.wait()


def executable(pid):
    try:
        return Path("/proc", str(pid), "exe").readlink()
    except (FileNotFoundError, ProcessLookupError):
        return None


def child_pids(pid):
    try:
        kids = list(
            map(int, Path(f"/proc/{pid}/task/{pid}/children").read_text().split())
        )
    except FileNotFoundError:
        return []
    return kids + [n for k in kids for n in child_pids(k)]


def run_driver(path, argv, env, timeout):
    # Fork before importing GI. The observer is not a session child. Its
    # inherited interpreter can drive AT-SPI; no interpreter can be exec'd.
    def drive():
        os.environ.clear()
        os.environ.update(env)
        sys.argv = [str(path), *argv]
        runpy.run_path(str(path), run_name="__main__")

    p = multiprocessing.get_context("fork").Process(target=drive)
    p.start()
    p.join(timeout)
    if p.is_alive():
        p.kill()
        p.join()
        raise TimeoutError(path)
    assert p.exitcode == 0, (path, p.exitcode)


with tempfile.TemporaryDirectory(
    prefix="a", dir="/tmp"
) as work, ExitStack() as cleanup:
    root = Path(work)
    bindir = root / "bin"
    bindir.mkdir()
    run = root / "runtime"
    run.mkdir(mode=0o700)
    home = root / "home"
    home.mkdir()
    for name in (
        "bash",
        "env",
        "sh",
        "dirname",
        "stat",
        "mktemp",
        "mkdir",
        "realpath",
        "sleep",
        "cat",
        "rm",
        "mountpoint",
        "fusermount3",
        "gio",
        "xkbcomp",
        "dbus-daemon",
        "gdbus",
        "xdg-open",
        "pactl",
        "xdpyinfo",
        "Xwayland",
        "xwayland-satellite",
        "aurora-welcome",
        "aurora-settings",
        "aurora-terminal",
        "aurora-files",
        "aurora-system-monitor",
    ):
        if exe := shutil.which(name):
            (bindir / name).symlink_to(exe)
    assert not shutil.which("python3", path=str(bindir))
    env = dict(
        os.environ,
        PATH=str(bindir),
        HOME=str(home),
        XDG_RUNTIME_DIR=str(run),
        XDG_DATA_DIRS="/usr/share",
        XDG_CONFIG_DIRS="/etc/xdg",
        LIBGL_ALWAYS_SOFTWARE="1",
        GSK_RENDERER="cairo",
        GTK_A11Y="atspi",
        LC_ALL="C.UTF-8",
        DBUS_SYSTEM_BUS_ADDRESS="unix:path=" + str(root / "no-system-bus"),
        PULSE_SERVER="unix:" + str(root / "no-pulse"),
    )
    for k in (
        "PYTHONHOME",
        "PYTHONPATH",
        "WAYLAND_DISPLAY",
        "WAYLAND_SOCKET",
        "DBUS_SESSION_BUS_ADDRESS",
    ):
        env.pop(k, None)
    # Grant individual executable inodes, never /usr/bin as a directory.
    allowed = [*bindir.iterdir(), Path("/lib64/ld-linux-x86-64.so.2")]
    for pkg in (
        "aurora-desktop",
        "aurora-desktop-settings",
        "aurora-desktop-xwayland",
        "aurora-desktop-config",
        "aurora-desktop-portal",
        "aurora-desktop-notifications",
        "aurora-desktop-files",
        "aurora-desktop-terminal",
        "aurora-desktop-system-monitor",
    ):
        allowed.extend(
            p
            for f in sp.check_output(["rpm", "-ql", pkg], text=True).splitlines()
            if (p := Path(f)).is_file()
            and os.access(p, os.X_OK)
            and not f.startswith("/usr/share/")
        )
    allowed.extend(
        p
        for f in (
            "xdg-desktop-portal",
            "xdg-document-portal",
            "xdg-permission-store",
            "at-spi-bus-launcher",
            "at-spi2-registryd",
        )
        if (p := Path("/usr/libexec", f)).is_file()
    )
    allowed.extend(
        p
        for p in [Path("/usr/bin/dbus-broker-launch"), Path("/usr/bin/dbus-broker")]
        if p.is_file()
    )
    # GLib's GDesktopAppInfo launches via its own compiled helper before
    # execing the desktop entry. Admit that packaged inode, not its directory
    # or a generic interpreter. The child remains in the same exec domain.
    (launch_helper,) = [
        Path(f)
        for f in sp.check_output(["rpm", "-ql", "glib2"], text=True).splitlines()
        if Path(f).name == "gio-launch-desktop" and Path(f).is_file()
    ]
    allowed.append(launch_helper)
    domain = [os.environ["AURORA_TEST_DOMAIN"], *allowed, "--"]
    assert sp.run([*domain, "/usr/bin/bash", "-c", "exit 0"]).returncode == 0
    assert (
        sp.run([*domain, "/usr/bin/python3", "-V"]).returncode == 126
    ), "absolute interpreter admitted"
    probe = root / "shebang"
    probe.write_text("#!/usr/bin/python3\nraise SystemExit(42)\n")
    probe.chmod(0o700)
    assert (
        sp.run([*domain[:-1], probe, "--", probe]).returncode == 126
    ), "absolute Python shebang ran"
    # Enter ONE Landlock hierarchy before forking either the frontend or its
    # clients. A frontend in a child domain cannot inspect an ancestor/sibling
    # caller's procfs root for app identification, even with the same UID.
    allowed.extend(map(Path, ("/usr/bin/notify-send", "/usr/bin/xdotool")))
    lib = ctypes.CDLL(os.environ["AURORA_TEST_DOMAIN"] + ".so")
    enter = lib.enter_domain
    enter.argtypes = [ctypes.c_int, ctypes.POINTER(ctypes.c_char_p)]
    enter.restype = None
    enter(len(allowed), (ctypes.c_char_p * len(allowed))(*map(os.fsencode, allowed)))
    domain = []  # inherited on every fork/exec, never nest a sibling domain
    try:
        sp.run(["/usr/bin/python3", "-V"])
    except PermissionError:
        pass
    else:
        raise AssertionError("common domain admits Python")
    # dconf-service is a host preference writer, not an installed Aurora
    # component. This private activation domain deliberately does not grant it.
    writer = Path("/usr/libexec/dconf-service")
    if writer.exists():
        try:
            sp.run([writer], timeout=2)
        except PermissionError:
            pass
        else:
            raise AssertionError("isolated domain admits dconf writer")
    config = root / "session.toml"
    gtk_shell = os.environ.get("AURORA_GTK_SHELL") == "1"
    if gtk_shell:
        desktop = home / "desktop-fixture"
        desktop.mkdir(mode=0o700)
        env["AURORA_DESKTOP_DIR"] = str(desktop)
    config.write_text(
        "[outputs]\nvirtual_pair=true\n" if gtk_shell else "xwayland=true\n"
    )
    if os.environ.get("AURORA_BOTTOM_REVIEW") == "1":
        assert gtk_shell
        with config.open("a") as f:
            f.write('[shell]\npanel_edge="bottom"\ngtk_theme="HighContrast"\n')
        env.update(GTK_THEME="HighContrast", GDK_DPI_SCALE="1.35")
    preview = sp.Popen(
        [*domain, "/usr/bin/aurora-integrated-preview", "--config", config],
        cwd=work,
        env=env,
        start_new_session=True,
    )
    cleanup.callback(stop, preview)
    sock = until(
        lambda: next(run.glob("*/runtime/*/aurora-control-wayland-*"), None),
        "installed compositor",
        45,
    )
    runtime = sock.parent
    outer = runtime.parent.parent
    client = dict(
        env,
        XDG_RUNTIME_DIR=str(runtime),
        WAYLAND_DISPLAY=sock.name.removeprefix("aurora-control-"),
        GDK_BACKEND="wayland",
        DBUS_SESSION_BUS_ADDRESS="unix:path=" + str(runtime / "bus"),
        XDG_CONFIG_HOME=str(outer / "config"),
        XDG_STATE_HOME=str(outer / "state"),
        XDG_DATA_HOME=str(outer / "data"),
    )

    def call(name, path, method, *args, stderr=None):
        return sp.check_output(
            [
                "/usr/bin/gdbus",
                "call",
                "--session",
                "--timeout",
                "5",
                "--dest",
                name,
                "--object-path",
                path,
                "--method",
                method,
                *args,
            ],
            env=client,
            text=True,
            stderr=stderr,
            timeout=8,
        )

    until(lambda: (runtime / "bus").is_socket(), "private bus")
    name = "org.aurora.Settings1"
    assert "true" in call(name, "/org/aurora/Settings1", name + ".Read")

    def owner(name):
        try:
            reply = call(
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus.GetConnectionUnixProcessID",
                name,
                stderr=sp.PIPE,
            )
            return int(re.search(r"uint32 (\d+)", reply)[1])
        except sp.CalledProcessError as error:
            if "NameHasNoOwner" in error.stderr:
                return None  # normal during start or deliberate restart
            raise RuntimeError(
                f"cannot query owner of {name}: {error.stderr[:240]}"
            ) from error

    def require(name, path):
        pid = until(lambda: owner(name), name)
        assert executable(pid) == Path(path), (name, executable(pid))
        return pid

    require(name, "/usr/libexec/aurora-configd")
    require("org.freedesktop.Notifications", "/usr/libexec/aurora-notifications")
    require("org.freedesktop.impl.portal.desktop.aurora", "/usr/libexec/aurora-portal")
    front = "org.freedesktop.portal.Desktop"
    assert "uint32" in call(
        front,
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings.Read",
        "org.freedesktop.appearance",
        "color-scheme",
    )
    if gtk_shell:
        until(
            lambda: any(
                executable(p) == Path("/usr/bin/aurora-gtk-shell")
                for p in child_pids(preview.pid)
            ),
            "RPM shell executable",
        )
        probe = os.environ.get("AURORA_REPLAY_PROBE") == "1"
        driver = Path(__file__).with_name(
            "replay-panel.py" if probe else "installed-gtk-shell.py"
        )
        try:
            run_driver(driver, [str(preview.pid)], client, 90)
        except Exception:
            for name in ("compositor.log", "shell.log"):
                path = runtime / name
                if path.exists():
                    print(name, path.read_text(errors="replace")[-1100:], flush=True)
            raise
        # Fresh calls after replacement: ownership alone is insufficient.
        assert "true" in call(name, "/org/aurora/Settings1", name + ".Read")
        assert "uint32" in call(
            front,
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings.Read",
            "org.freedesktop.appearance",
            "color-scheme",
        )
        assert "Aurora" in call(
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications.GetServerInformation",
        )
        if not probe:
            old = require(name, "/usr/libexec/aurora-configd")
            started = time.monotonic()
            os.kill(old, signal.SIGTERM)
            until(lambda: not executable(old), "terminated Settings1 instance")
            assert "true" in call(name, "/org/aurora/Settings1", name + ".Read")
            new = require(name, "/usr/libexec/aurora-configd")
            assert old != new
            print(
                f"::notice title=Installed Settings1 restart::old={old} new={new} usable_ms={1000*(time.monotonic()-started):.2f}"
            )
        survivors = (
            []
            if probe
            else [
                require(busname, "/usr/bin/aurora-" + binary)
                for busname, binary in [
                    ("org.aurora.Terminal", "terminal"),
                    ("org.aurora.Files", "files"),
                    ("org.aurora.SystemMonitor", "system-monitor"),
                ]
            ]
        )
        preview.terminate()
        assert preview.wait(timeout=20) == 143 and not list(run.iterdir())
        end = time.monotonic() + 5
        while any(executable(p) for p in survivors) and time.monotonic() < end:
            time.sleep(0.05)
        assert not any(
            executable(p) for p in survivors
        ), "application remained after private display shutdown"
        print(
            "Diagnostic RPM probe complete"
            if probe
            else "Installed GTK shell discovery, accessibility and supervised restart passed"
        )
        raise SystemExit(0)
    if not Path("/dev/fuse").exists():
        documents = "org.freedesktop.portal.Documents"
        denied = sp.run(
            [
                "/usr/bin/gdbus",
                "call",
                "--session",
                "--timeout",
                "8",
                "--dest",
                documents,
                "--object-path",
                "/org/freedesktop/portal/documents",
                "--method",
                documents + ".GetMountPoint",
            ],
            env=client,
            capture_output=True,
            text=True,
            timeout=12,
        )
        assert (
            denied.returncode and not (runtime / "doc").is_mount()
        ), "no-FUSE test must not claim a mounted document grant"
        print(
            "No /dev/fuse: Settings.Read worked; document export unavailable as expected"
        )
    info = sp.check_output(["/usr/bin/aurora-session-info"], env=client, text=True)
    assert (
        "backend=winit enabled_outputs=1" in info
        and "org.freedesktop.Notifications: owned" in info
    ), info
    # Driver input targets the host Xvfb, not the nested Xwayland display.
    harness = Path(__file__).resolve().parent
    gui = dict(
        client,
        AURORA_TEST_NESTED_PORTAL="1",
        AURORA_PORTAL_TEST_BACKEND="/usr/libexec/aurora-portal",
    )
    run_driver(harness / "portal-client.py", [], gui, 120)
    clients = []
    for exe, busname in [
        ("/usr/bin/aurora-settings", "org.aurora.Settings"),
        ("/usr/libexec/aurora/aurora-clipboard", "org.aurora.ClipboardHistory"),
    ]:
        proc = sp.Popen([*domain, exe], env=client, cwd=work)
        cleanup.callback(stop, proc)
        clients.append(proc)
        require(busname, str(Path(exe).resolve()))
    # Ordinary apps own independent user-bus names. Close, reopen, and
    # verify that a crashed instance has not taken the compositor with it.
    for binary, app in [
        ("files", "Files"),
        ("terminal", "Terminal"),
        ("system-monitor", "SystemMonitor"),
    ]:
        exe = "/usr/bin/aurora-" + binary
        identity = "org.aurora." + app
        for iteration in range(2):
            proc = sp.Popen([exe], env=dict(client, SHELL="/bin/bash"), cwd=home)
            cleanup.callback(stop, proc)
            assert require(identity, exe) == proc.pid
            if iteration == 0:
                proc.kill()
                proc.wait(timeout=5)
            else:
                run_driver(harness / "installed-app-actions.py", [binary], client, 55)
                stop(proc)
            until(lambda: not owner(identity), identity + " released")
    # The optional X server is separate from the Xvfb hosting the compositor.
    marker = until(
        lambda: next(runtime.glob("aurora-x11-*/display"), None), "X11 credentials", 25
    )
    xclient = dict(
        client,
        DISPLAY=":" + marker.read_text().strip(),
        XAUTHORITY=str(marker.parent / "authority"),
    )
    sp.run(
        [*domain, "/usr/bin/xdpyinfo"],
        env=xclient,
        stdout=sp.DEVNULL,
        check=True,
        timeout=5,
    )
    sp.run(
        ["/usr/bin/notify-send", "-t", "250", "Installed libnotify client"],
        env=client,
        check=True,
        timeout=5,
    )
    assert "uint32" in call(
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications.Notify",
        "Fixture",
        "0",
        "",
        "Installed toast",
        "",
        "[]",
        "{}",
        "250",
    )
    call(
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.aurora.NotificationCenter1.Show",
    )
    old = require(name, "/usr/libexec/aurora-configd")
    os.kill(old, signal.SIGTERM)
    until(lambda: not executable(old), "old configd stopped")
    assert (
        "true" in call(name, "/org/aurora/Settings1", name + ".Read")
        and require(name, "/usr/libexec/aurora-configd") != old
    )

    def child(name):
        return next(
            (p for p in child_pids(preview.pid) if executable(p) == Path(name)), None
        )

    until(lambda: child("/usr/libexec/aurora/aurora-status"), "installed status stream")
    shell = until(lambda: child("/usr/bin/aurora-shell"), "installed shell")
    os.kill(shell, signal.SIGKILL)
    until(
        lambda: (p if (p := child("/usr/bin/aurora-shell")) and p != shell else None),
        "installed shell restart",
    )
    for p in child_pids(preview.pid):
        if exe := executable(p):
            assert "python" not in exe.name.lower(), exe
    for proc in clients:
        stop(proc)
    # These are test drivers, not session children. Only the drivers may run
    # Python; each GUI program they start enters the same restricted domain.
    driver = dict(xclient, GTK_A11Y="atspi", GSETTINGS_BACKEND="memory")
    run_driver(
        harness / "session-actions.py",
        [],
        dict(
            driver,
            DBUS_SYSTEM_BUS_ADDRESS=client["DBUS_SESSION_BUS_ADDRESS"],
            TEST_SETTINGS_BIN="/usr/bin/aurora-settings",
        ),
        90,
    )
    run_driver(
        harness / "history-runtime.py",
        ["/usr/libexec/aurora/aurora-clipboard"],
        dict(driver, GDK_BACKEND="x11", AURORA_TEST_XDOTOOL="/usr/bin/xdotool"),
        75,
    )
    old = require("org.freedesktop.Notifications", "/usr/libexec/aurora-notifications")
    os.kill(old, signal.SIGKILL)
    until(
        lambda: (p := owner("org.freedesktop.Notifications")) and p != old,
        "notification restart",
    )
    preview.terminate()
    assert preview.wait(timeout=20) == 143
    assert not list(run.iterdir()), "private runtime leaked"
print(
    "Installed GTK4 apps, service activation and shell restart/teardown with interpreter-free component PATH passed"
)
