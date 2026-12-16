"""Exercise actual desktop service processes; no private content, credentials or adapters."""
from contextlib import ExitStack
import os
import json
import platform
import re
import tempfile
from pathlib import Path
import signal
import socket
from statistics import median
import subprocess as sp
import sys
import time
from gi.repository import Gio, GLib

os.environ['DBUS_SYSTEM_BUS_ADDRESS'] = os.environ['DBUS_SESSION_BUS_ADDRESS']
bindir = Path(os.environ['AURORA_BUILD_BIN'])
runtime = Path(os.environ['XDG_RUNTIME_DIR'])
variant=os.environ['AURORA_SOAK_VARIANT']
reference=Path(os.environ['AURORA_REFERENCE_ROOT']) if variant=='reference' else Path.cwd()
def program(native, legacy):
    return reference/legacy if variant=='reference' and native=='aurora-settings' else bindir/native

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
    def start(key, exe, *args, stdout=sp.DEVNULL):
        proc = sp.Popen([exe,*args], stdin=sp.DEVNULL, stdout=stdout)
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

    launch=time.monotonic()
    comp = start('compositor', bindir/'aurora-compositor')
    deadline = time.monotonic() + 10
    while not (sockets := list(runtime.glob('aurora-control-wayland-*'))):
        assert comp.poll() is None and time.monotonic()<deadline
        time.sleep(.05)
    ready_ms=(time.monotonic()-launch)*1000
    os.environ.update(WAYLAND_DISPLAY=sockets[0].name.removeprefix('aurora-control-'), GDK_BACKEND='wayland')
    shell=start('shell', bindir/'aurora-shell')
    from PIL import ImageGrab
    deadline=time.monotonic()+12
    # The pinned reference has different artwork. On the candidate the panel
    # and background share Night Ink: check a cyan pixel *in the panel mark*
    # so a flat, empty background cannot pass as a rendered shell.
    if variant == 'reference':
        panel_point, panel_rgb, bg_rgb = (3,4), (21,35,45), (24,43,55)
    else:
        panel_point, panel_rgb, bg_rgb = (11,22), (54,205,232), (11,13,31)
    while True:
        frame=ImageGrab.grab().convert('RGB')
        if frame.getpixel(panel_point)==panel_rgb and frame.getpixel((3,700))==bg_rgb:break
        assert comp.poll() is None and shell.poll() is None and time.monotonic()<deadline, 'first shell pixels'
        time.sleep(.02)
    first_frame_ms=1000*(time.monotonic()-launch)
    start('notification', program('aurora-notifications','services/notifications/aurora-notifications'))
    start('settings', program('aurora-settings','services/settings/aurora-settings'))
    start('portal', program('aurora-portal','services/portal/aurora-portal'))
    start('history', bindir/'aurora-clipboard')
    status_stream,writer=socket.socketpair();stack.callback(status_stream.close)
    start('panel-status',program('aurora-status','services/settings/aurora-status'),stdout=writer);writer.close()
    def network_state(expected):
        deadline=time.monotonic()+10
        while time.monotonic()<deadline:
            status_stream.settimeout(max(.01, deadline-time.monotonic()))
            frame=status_stream.recv(4,socket.MSG_WAITALL)
            assert len(frame)==4
            if frame[0]==expected:return
        raise TimeoutError('panel provider state')
    network_state(255)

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
    profile_times=[]
    for _ in range(100):
        t=time.monotonic_ns();call(config,'/org/aurora/Settings1',config,'Read');profile_times.append((time.monotonic_ns()-t)/1e6)
    def session_pss(extra=()):
        # All Aurora process roots plus every client of this private login bus,
        # including its daemon, and their descendants. Exclude only this probe.
        daemon='org.freedesktop.DBus';path='/org/freedesktop/DBus'
        roots=set(processes.values()).union(extra);names_on_bus,=call(daemon,path,daemon,'ListNames')
        for n in names_on_bus:
            if n==daemon or n.startswith(':'):
                try: roots.add(call(daemon,path,daemon,'GetConnectionUnixProcessID',GLib.Variant('(s)',(n,)))[0])
                except GLib.Error:pass # a transient already left the bus
        roots.discard(os.getpid());parents={}
        for proc in Path('/proc').glob('[0-9]*'):
            try: parent=int((proc/'stat').read_text().rsplit(')',1)[1].split()[1]);parents.setdefault(parent,[]).append(int(proc.name))
            except (FileNotFoundError,ProcessLookupError,PermissionError):pass
        seen=set();pending=list(roots);total=0
        while pending:
            pid=pending.pop()
            if pid in seen or pid==os.getpid():continue
            seen.add(pid);pending.extend(parents.get(pid,[]))
            path=Path('/proc',str(pid),'smaps_rollup')
            try:
                try: rollup=path.read_text()
                except PermissionError:
                    # A distribution FUSE helper can be non-dumpable. Only
                    # the CI observer reads PSS; Aurora remains unprivileged.
                    rollup=sp.check_output(['sudo','-n','/usr/bin/cat',str(path)],text=True,timeout=3)
                total+=int(next(l.split()[1] for l in rollup.splitlines() if l.startswith('Pss:')))
            except (FileNotFoundError,ProcessLookupError,StopIteration):pass
            except sp.CalledProcessError:
                if path.exists():raise # never report an incomplete live total as complete
        return total
    session_samples={'before_burst':session_pss()}
    first_pss={k:sample(pid)[0] for k,pid in processes.items()}
    durations=[]
    args=GLib.Variant('(susssasa{sv}i)',('Soak fixture',0,'','Synthetic toast','',[],{},250))
    for i in range(128):
        t=time.monotonic_ns()
        call(names[0],'/org/freedesktop/Notifications',names[0],'Notify',args)
        durations.append((time.monotonic_ns()-t)/1e6)
    print(f'::notice::128 Notify calls median={median(durations):.2f} ms p95={sorted(durations)[121]:.2f} ms')
    # Active phase is separate from the idle CPU denominator. All input goes to
    # Xvfb; the clipboard below belongs to this test compositor, never the host.
    def key(keys="a"):
        sp.run(['xdotool','key',keys],check=True,timeout=4)
    def wait_marker(log, marker, proc):
        deadline=time.monotonic()+12
        while marker not in log.read_text():
            if proc.poll() is not None or time.monotonic()>deadline:
                # Only report protocol event names/counts from synthetic fixtures;
                # never emit trace lines, keycodes, file names or clipboard data.
                summary={}
                for trace in log.parent.glob('*.wire'):
                    wire=trace.read_text(errors='replace')
                    summary[trace.stem]={name:len(re.findall(pattern,wire)) for name,pattern in {
                        'keyboard_enter':r'wl_keyboard[@#]\d+\.enter\(', 'keyboard_leave':r'wl_keyboard[@#]\d+\.leave\(',
                        'publish':r'\.set_selection\(', 'offer':r'(?:wl_data_device|primary_selection_device_v1)[@#]\d+\.data_offer\(',
                        'withdraw':r'\.selection\(nil', 'cancelled':r'\.cancelled\('}.items()}
                raise AssertionError(f'cycle {cycle}: missing {marker}; {summary}')
            time.sleep(.02)
    probe=Path('tests/nested/gtk_selection.py')
    def fixture(group,role,log):
        output=group.enter_context(log.open('w'))
        wire=group.enter_context(log.with_suffix('.wire').open('w'))
        proc=sp.Popen([sys.executable,probe,role],stdout=output,stderr=wire,stdin=sp.DEVNULL,env=dict(os.environ,AURORA_WAIT_SELECTION='1',WAYLAND_DEBUG='client'))
        def stop():
            if proc.poll() is None: proc.kill()
            proc.wait()
        group.callback(stop)
        return proc
    sp.run(['xdotool','search','--onlyvisible','--name','^Smithay$','windowfocus','--sync'],check=True,timeout=5)
    # Keep the real Settings/history windows alive for resource sampling but
    # do not race their initial activation for focus. The user switches to a
    # fresh workspace for this synthetic copy workload; input policy is unchanged.
    key('Super_L+2')
    batches=[]
    for cycle in range(1,4):
        shell.kill();shell.wait(timeout=4)
        shell=start('shell',bindir/'aurora-shell')
        with ExitStack() as clients:
            logs=Path(clients.enter_context(tempfile.TemporaryDirectory()))
            owner=fixture(clients,'owner',logs/'owner')
            wait_marker(logs/'owner','owner focused',owner);key()
            wait_marker(logs/'owner','published',owner)
            reader=fixture(clients,'reader',logs/'reader')
            wait_marker(logs/'reader','both text offers ready',reader)
            if cycle==1:session_samples['with_copy_clients']=session_pss((owner.pid, reader.pid))
            key()
            assert reader.wait(timeout=15)==0
            timing=next(l for l in (logs/'reader').read_text().splitlines() if l.startswith('transfer batch us='))
            batches.append(int(timing.split('=')[1]))
    print('::notice::Three restart/launch/copy/close cycles; four paired paste rounds per batch (us):',batches)
    churn_pss={k:sample(pid)[0] for k,pid in processes.items()}
    session_samples['after_shell_restarts']=session_pss()
    restart_ms=[]
    for _ in range(2):
        t=time.monotonic_ns()
        # DBUS_SYSTEM_BUS_ADDRESS points at the private session bus, not the host.
        provider=sp.Popen([sys.executable,'-m','dbusmock','-t','networkmanager'],stdout=sp.DEVNULL)
        try:
            deadline=time.monotonic()+8
            while not call('org.freedesktop.DBus','/org/freedesktop/DBus','org.freedesktop.DBus','NameHasOwner',GLib.Variant('(s)',('org.freedesktop.NetworkManager',)))[0]:
                assert provider.poll() is None and time.monotonic()<deadline;time.sleep(.03)
            call('org.freedesktop.NetworkManager','/org/freedesktop','org.freedesktop.DBus.Mock','SetGlobalConnectionState',GLib.Variant('(u)',(70,)))
            network_state(70)
            restart_ms.append((time.monotonic_ns()-t)/1e6)
        finally:
            provider.terminate();provider.wait(timeout=4)
        network_state(255)
    time.sleep(2)
    before={k:sample(pid) for k,pid in processes.items()}
    t=time.monotonic(); time.sleep(int(sys.argv[1])); elapsed=time.monotonic()-t
    session_samples['idle']=session_pss()
    report={'first_desktop_frame_ms':first_frame_ms,'session_pss_kib':session_samples,'read_samples_ms':profile_times,'notify_samples_ms':durations,'schema':4,'source_revision':os.environ['AURORA_SAMPLE_REVISION'], 'service_variant':variant,'initial_pss_kib':first_pss,'after_churn_pss_kib':churn_pss,'network_provider_ready_ms':restart_ms,'read_median_ms':median(profile_times),'read_p95_ms':sorted(profile_times)[94], 'environment':'Xvfb/llvmpipe synthetic desktop', 'kernel':platform.release(),
            'copy_batch_us':batches, 'shell_restarts':3, 'compositor_to_control_ms':ready_ms,'idle_seconds':elapsed,'notify_count':len(durations),
            'notify_median_ms':median(durations),'notify_p95_ms':sorted(durations)[121],'processes':{}}
    for k,pid in processes.items():
        pss,cpu,wake=sample(pid); prev=before[k]
        report['processes'][k]={'pss_kib':pss,'start_pss_kib':prev[0], 'cpu_percent':100*(cpu-prev[1])/elapsed,
                                'wakeups':wake-prev[2] if wake is not None and prev[2] is not None else None}
        print(f'::notice::{k}: {pss} KiB PSS, {100*(cpu-prev[1])/elapsed:.2f}% CPU over {elapsed:.1f}s; '
              f'wakeups={wake-prev[2] if wake is not None and prev[2] is not None else "unavailable"}')
    call(names[0],'/org/freedesktop/Notifications',names[0],'GetCapabilities')
    report['sampled_total_pss_kib']=sum(p['pss_kib'] for p in report['processes'].values())
    report['sampled_total_cpu_percent']=sum(p['cpu_percent'] for p in report['processes'].values())
    print(f"::notice::Sum of the measured process PSS samples: {report['sampled_total_pss_kib']} KiB")
    comp.send_signal(signal.SIGINT)
    assert comp.wait(timeout=6)==0
    report.update(exit_status=0, distribution=platform.freedesktop_os_release()['PRETTY_NAME'],
                  resolution='1280x800x24', scenario='controlled service turnover, burst and idle',
                  idle_sampling='begin/end of measured idle interval', limitations='No native scanout or energy measurement.')
    if output := os.environ.get('AURORA_SOAK_RESULT'):
        Path(output).write_text(json.dumps(report, indent=2)+'\n')
