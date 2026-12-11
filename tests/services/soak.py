"""Exercise actual desktop service processes; no private content, credentials or adapters."""
from contextlib import ExitStack
import os
from pathlib import Path
import signal
from statistics import median
import subprocess as sp
import sys
import time
from gi.repository import Gio, GLib

os.environ['DBUS_SYSTEM_BUS_ADDRESS'] = os.environ['DBUS_SESSION_BUS_ADDRESS']
bindir = Path(os.environ['AURORA_BUILD_BIN'])
runtime = Path(os.environ['XDG_RUNTIME_DIR'])
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
con = Gio.DBusCallFlags.NONE
processes = {}


def call(name, path, iface, method, args=None):
    return bus.call_sync(name, path, iface, method, args, None, con, 5000, None).unpack()


def sample(pid):
    proc = Path('/proc') / str(pid)
    pss = int(next(l.split()[1] for l in (proc/'smaps_rollup').read_text().splitlines() if l.startswith('Pss:')))
    ticks = (proc/'stat').read_text().rsplit(')',1)[1].split()
    sched = (proc/'sched').read_text().splitlines()
    wakeups = next((int(l.rsplit(':',1)[1]) for l in sched if l.split(':')[0].strip()=='se.statistics.nr_wakeups'), None)
    return pss, (int(ticks[11])+int(ticks[12]))/os.sysconf('SC_CLK_TCK'), wakeups


with ExitStack() as stack:
    def start(key, exe, *args):
        proc = sp.Popen([exe,*args], stdin=sp.DEVNULL, stdout=sp.DEVNULL)
        processes[key] = proc.pid
        def stop():
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=6)
                except sp.TimeoutExpired:
                    proc.kill(); proc.wait()
        stack.callback(stop)
        return proc

    comp = start('compositor', bindir/'aurora-compositor')
    deadline = time.monotonic() + 10
    while not (sockets := list(runtime.glob('aurora-control-wayland-*'))):
        assert comp.poll() is None and time.monotonic()<deadline
        time.sleep(.05)
    os.environ.update(WAYLAND_DISPLAY=sockets[0].name.removeprefix('aurora-control-'), GDK_BACKEND='wayland')
    start('shell', bindir/'aurora-shell')
    start('notification', 'services/notifications/aurora-notifications')
    start('settings', 'services/settings/aurora-settings')
    start('portal', 'services/portal/aurora-portal')
    start('history', '/usr/bin/python3', 'services/settings/clipboard_history.py')
    config = 'org.aurora.Settings1'
    call(config,'/org/aurora/Settings1',config,'Read')
    processes['configd'], = call('org.freedesktop.DBus','/org/freedesktop/DBus','org.freedesktop.DBus',
                                 'GetConnectionUnixProcessID',GLib.Variant('(s)',(config,)))
    names = ['org.freedesktop.Notifications', 'org.freedesktop.impl.portal.desktop.aurora','org.aurora.ClipboardHistory']
    deadline = time.monotonic()+12
    for name in names:
        while not call('org.freedesktop.DBus','/org/freedesktop/DBus','org.freedesktop.DBus','NameHasOwner',GLib.Variant('(s)',(name,)))[0]:
            assert time.monotonic()<deadline, name
            time.sleep(.02)
    durations=[]
    args=GLib.Variant('(susssasa{sv}i)',('Soak fixture',0,'','Synthetic toast','',[],{},250))
    for i in range(128):
        t=time.monotonic_ns()
        call(names[0],'/org/freedesktop/Notifications',names[0],'Notify',args)
        durations.append((time.monotonic_ns()-t)/1e6)
    print(f'::notice::128 Notify calls median={median(durations):.2f} ms p95={sorted(durations)[121]:.2f} ms')
    time.sleep(2)
    before={k:sample(pid) for k,pid in processes.items()}
    t=time.monotonic(); time.sleep(int(sys.argv[1])); elapsed=time.monotonic()-t
    for k,pid in processes.items():
        pss,cpu,wake=sample(pid); prev=before[k]
        print(f'::notice::{k}: {pss} KiB PSS, {100*(cpu-prev[1])/elapsed:.2f}% CPU over {elapsed:.1f}s; '
              f'wakeups={wake-prev[2] if wake is not None and prev[2] is not None else "unavailable"}')
    call(names[0],'/org/freedesktop/Notifications',names[0],'GetCapabilities')
    comp.send_signal(signal.SIGINT)
    assert comp.wait(timeout=6)==0
