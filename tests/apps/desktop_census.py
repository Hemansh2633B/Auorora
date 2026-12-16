"""Short resource observation; only named children of the private test login."""

import json
import os
from pathlib import Path
import signal
import subprocess as sp
import time
from contextlib import ExitStack

ROLES = {
    "aurora-compositor",
    "aurora-gtk-shell",
    "aurora-settings",
    "aurora-files",
    "aurora-terminal",
    "aurora-system-monitor",
    "aurora-notifications",
    "aurora-clipboard",
    "aurora-portal",
    "xdg-desktop-portal",
    "Xwayland",
}


def run(bin_dir, out, env, supervisor, wait, named, sample, descendants, key, stop):
    from gi.repository import Gio, GLib

    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    report = {}
    with ExitStack() as cleanup:
        clients = []
        for binary, label in [
            ("aurora-settings", "Aurora Settings"),
            ("aurora-clipboard", "Clipboard history"),
        ]:
            child = sp.Popen([bin_dir / binary], env=env)
            clients.append(child)
            cleanup.callback(stop, child)
            wait(lambda: named(label), label + " accessible")

        def collect():
            observed = {}
            pids = set(descendants(supervisor.pid) + [p.pid for p in clients])
            # GIO launches can be independent of the shell process tree. Ask
            # only for known names on this fixture's private bus, never start
            # a service just to count it or enumerate other user processes.
            for name in (
                "org.aurora.Terminal",
                "org.aurora.Files",
                "org.aurora.SystemMonitor",
                "org.freedesktop.Notifications",
                "org.freedesktop.portal.Desktop",
                "org.freedesktop.impl.portal.desktop.aurora",
            ):
                try:
                    (pid,) = bus.call_sync(
                        "org.freedesktop.DBus",
                        "/org/freedesktop/DBus",
                        "org.freedesktop.DBus",
                        "GetConnectionUnixProcessID",
                        GLib.Variant("(s)", (name,)),
                        None,
                        Gio.DBusCallFlags.NO_AUTO_START,
                        1500,
                        None,
                    ).unpack()
                    pids.add(pid)
                except GLib.Error:
                    pass
            for pid in pids:
                try:
                    name = Path(f"/proc/{pid}/exe").readlink().name
                    if name in ROLES:
                        stats = sample(pid)
                        observed[(name, pid, stats["start_ticks"])] = stats
                except (FileNotFoundError, ProcessLookupError):
                    continue
            return observed

        def record(stage):
            start = time.monotonic()
            before = collect()
            time.sleep(2)
            after = collect()
            dt = time.monotonic() - start
            rows = []
            for ident, stats in sorted(after.items()):
                row = dict(
                    name=ident[0],
                    pid=ident[1],
                    pss_kib=stats["pss_kib"],
                    fds=stats["fds"],
                )
                if ident in before:
                    row["cpu_pct"] = round(
                        100
                        * (stats["ticks"] - before[ident]["ticks"])
                        / (os.sysconf("SC_CLK_TCK") * dt),
                        2,
                    )
                rows.append(row)
            names = {v["name"] for v in rows}
            required = {
                "aurora-compositor",
                "aurora-gtk-shell",
                "aurora-terminal",
                "aurora-files",
                "aurora-settings",
                "aurora-system-monitor",
                "aurora-clipboard",
            }
            assert required <= names, (stage, required - names)
            report[stage] = dict(
                interval_s=round(dt, 3),
                readable_named_pss_kib=sum(r["pss_kib"] for r in rows),
                rows=rows,
                not_observed=sorted(ROLES - names),
            )
            return {k for k in after if k[0] in required}

        initial = record("open")
        def panel_count():
            import pyatspi

            return sum(
                1
                for a in pyatspi.Registry.getDesktop(0)
                for w in a
                if w
                and (w.name or "").startswith("Aurora panel · ")
                and w.getState().contains(pyatspi.STATE_SHOWING)
            )

        cycles = []
        for cycle in range(3):
            started = time.monotonic()
            key("Super_L+Shift_L+o")
            wait(lambda: panel_count() == 1, "one surviving panel during census")
            one = time.monotonic()
            key("Super_L+Shift_L+o")
            wait(lambda: panel_count() == 2, "both panels after reconnect")
            two = time.monotonic()
            stage = "reconnected" if cycle == 2 else f"reconnected-{cycle+1}"
            assert record(stage) == initial
            cycles.append(dict(disconnect_ms=round((one-started)*1000,2), reconnect_ms=round((two-one)*1000,2), stage=stage))
        (out / "nested-hotplug.json").write_text(json.dumps(cycles,indent=2))
        (shell,) = [k for k in initial if k[0] == "aurora-gtk-shell"]
        os.kill(shell[1], signal.SIGTERM)
        wait(
            lambda: any(k[0] == "aurora-gtk-shell" and k != shell for k in collect())
            and panel_count() == 2,
            "new accessible panels during census",
        )
        final = record("restarted")
        assert initial - final == {shell} and len(final - initial) == 1, (
            initial,
            final,
        )
    (out / "desktop-census.json").write_text(json.dumps(report, indent=2))
    print(
        "::notice title=Named desktop PSS KiB::"
        + json.dumps({k: v["readable_named_pss_kib"] for k, v in report.items()})
    )
