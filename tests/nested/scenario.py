"""Run under a private Xvfb. Protocol progress and host framebuffer checks are independent."""
from contextlib import ExitStack
import os
from pathlib import Path
import re
import platform
import signal
import subprocess as sp
import sys
import time

import interaction
import workspaces
import drag_scenario
import display_settings
import desktop_session
import x11
from statistics import median

from PIL import Image, ImageGrab

work, binary = Path(sys.argv[1]), sys.argv[2]
runtime = Path(os.environ['XDG_RUNTIME_DIR'])
logs = []


def until(description, condition, process):
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError(f'{description}: process exited ({process.returncode})')
        result = condition()
        if result:
            return result
        time.sleep(.05)
    raise TimeoutError(description)


def acknowledged_frame(trace):
    data = trace.read_bytes()
    for frame in re.finditer(rb'wl_surface[@#]\d+\.frame\(new id (wl_callback[@#]\d+)\)', data):
        if frame[1] + b'.done(' in data[frame.end():]:
            return True
    return False


def start(stack, name, args, env):
    log = work / f'{len(logs)}-{name}.log'
    logs.append(log)
    f = stack.enter_context(log.open('wb'))
    proc = sp.Popen(args, stdout=f, stderr=f, stdin=sp.PIPE, env=env, start_new_session=True)

    def stop():
        if proc.poll() is None:
            os.killpg(proc.pid, signal.SIGKILL)
        proc.wait()
        proc.stdin.close()
    stack.callback(stop)
    return proc, log


def assert_quiescent(log):
    time.sleep(.35)  # Allow configuration and submission to settle on software EGL.
    frames = log.read_text().count('nested frame submitted')
    assert frames, 'frame instrumentation disabled'
    time.sleep(.25)
    assert log.read_text().count('nested frame submitted') == frames, 'static scene redrew'


def scenario(stack, restart):
    config = work/'aurora.toml'
    config.write_text('max_windows = 2\n')
    aurora, server_log = start(stack, 'aurora', [binary, '--config', config], os.environ.copy())
    socket = until('socket', lambda: next((p for p in runtime.glob('wayland-*') if p.is_socket()), None), aurora)
    # Xvfb has no window manager to assign host keyboard focus on startup.
    sp.run(['xdotool', 'search', '--onlyvisible', '--name', '^Smithay$', 'windowfocus', '--sync'],
           check=True, timeout=5)
    client = dict(os.environ, WAYLAND_DISPLAY=socket.name)
    until('first real host submission', lambda: 'nested frame submitted' in server_log.read_text(), aurora)
    assert_quiescent(server_log)
    interaction.record('idle_pss_kib', interaction.pss(aurora.pid))
    pattern, log = start(stack, 'pattern', [work/'pattern'], client)

    def command(c):
        pattern.stdin.write(c.encode())
        pattern.stdin.flush()

    def pixels(x, y, rgb):
        return ImageGrab.grab().convert('RGB').getpixel((x, y)) == rgb

    pink = (222, 49, 114)
    green = (33, 179, 84)
    until('mapped pattern and submitted frame', lambda: b'frame\n' in log.read_bytes() and
          pixels(45, 45, pink) and pixels(45, 115, green), pattern)
    if not restart:
        command('r')
        until('wider SHM commit', lambda: pixels(230, 45, pink), pattern)
        command('u')
        until('null-buffer unmap', lambda: not pixels(45, 45, pink), pattern)
        command('m')
        until('reconfigure and remap', lambda: pixels(45, 45, pink), pattern)
        Image.new('RGB', (180, 160), (28, 62, 156)).save(work/'test.png')
        for argv in (['weston-image', work/'test.png'], ['weston-simple-shm']):
            ordinary, trace = start(stack, argv[0], argv, dict(client, WAYLAND_DEBUG='client'))
            until('ordinary client frame callback', lambda: acknowledged_frame(trace), ordinary)
            until('ordinary window covers overlapping content', lambda: not pixels(100, 90, green), ordinary)
            interaction.record('two_windows_pss_kib', argv[0], interaction.pss(aurora.pid))
            # Click the exposed strip of the lower window. Its content must now occlude the client.
            before = log.stat().st_size
            sp.run(['xdotool', 'mousemove', '45', '45', 'click', '1'], check=True, timeout=5)
            until('click raises lower window', lambda: pixels(100, 90, green), pattern)
            until('activation and button routed to exposed client',
                  lambda: all(token in b'\n' + log.read_bytes()[before:] for token in
                              [b'\nactive\n', b'keyboard enter', b'button 272 1', b'button 272 0']), pattern)
            ordinary.kill()  # disconnect without role destruction requests
            ordinary.wait(timeout=5)
        sp.run(['xdotool', 'key', 'a', 'ctrl+q'], check=True, timeout=5)
        until('keyboard shortcut delivered close to focused role',
              lambda: b'close requested' in log.read_bytes(), pattern)
        events = log.read_text().splitlines()
        assert 'enter 13 13' in events or 'motion 13 13' in events
        assert 'key 30 1' in events and 'key 30 0' in events  # KEY_A
        assert 'key 16 1' not in events and 'key 16 0' not in events  # intercepted KEY_Q
        terminal, trace = start(stack, 'weston-terminal', ['weston-terminal', '--maximized', '--shell=/bin/cat'],
                                dict(client, WAYLAND_DEBUG='client'))
        until('maximized native terminal mapped', lambda: acknowledged_frame(trace), terminal)
        before = log.stat().st_size
        sp.run(['xdotool', 'key', 'ctrl+q'], check=True, timeout=5)
        assert terminal.wait(timeout=5) == 0 and b'.close()' in trace.read_bytes()
        until('keyboard focus restored after terminal close',
              lambda: b'keyboard enter' in log.read_bytes()[before:], pattern)
    else:
        interaction.run(aurora.pid, command, pixels, log, lambda desc, check: until(desc, check, pattern),
                        lambda: assert_quiescent(server_log))
    command('q')
    status = pattern.wait(timeout=5)
    if status != 0:
        raise RuntimeError(f'pattern exit {status}: {log.read_text()[-1000:]}')
    until('destroyed window erased', lambda: not pixels(45, 45, pink), aurora)
    if not restart and os.getenv('AURORA_TEST_QT'):
        samples=[]
        for n in range(3):
            qt, trace=start(stack,'qt-widget',[sys.executable,Path(__file__).with_name('qt_window.py')],dict(client,QT_QPA_PLATFORM='wayland',WAYLAND_DEBUG='client'))
            until('Qt widget presented',lambda:acknowledged_frame(trace),qt)
            sp.run(['xdotool','key','a'],check=True,timeout=4)
            until('Qt native keyboard focus',lambda:b'Qt received key' in trace.read_bytes(),qt)
            sp.run(['xdotool','key','ctrl+q'],check=True,timeout=4)
            assert qt.wait(timeout=5)==0 and b'Qt received close' in trace.read_bytes()
            samples.append(interaction.pss(aurora.pid))
        interaction.record(f'Qt widget launch/close compositor PSS KiB {samples}')
    if not restart and os.getenv('AURORA_ACTIVATION_PROBE'):
        env = dict(client, AURORA_ACTIVATION_FILE=str(work/'gesture-token'))
        dest, dest_log = start(stack, 'activation-dest', [work/'pattern'], env)
        until('activation destination mapped', lambda: b'frame\n' in dest_log.read_bytes(), dest)
        src, src_log = start(stack, 'activation-source', [work/'pattern'], env)
        until('activation origin has input', lambda: b'keyboard enter' in src_log.read_bytes(), src)
        token = Path(env['AURORA_ACTIVATION_FILE'])

        def completed(proc, log, cmd, message):
            pos = log.stat().st_size
            proc.stdin.write(cmd)
            proc.stdin.flush()
            until(message.decode(), lambda: message in log.read_bytes()[pos:], proc)

        def real_token():
            completed(src, src_log, b'T', b'armed activation')
            pos = src_log.stat().st_size
            sp.run(['xdotool', 'key', 'a'], check=True, timeout=4)
            until('real input dispatched token', lambda: b'gesture token delivered' in src_log.read_bytes()[pos:], src)

        def assert_receiver(proc, log):
            pos = log.stat().st_size
            sp.run(['xdotool', 'key', 'b'], check=True, timeout=4)
            until('activation policy routes keyboard input', lambda: b'key 48 1' in log.read_bytes()[pos:], proc)

        import socket as ipc
        report = runtime / f'{socket.name}.shell.{os.getpid()}'
        def accepted():
            with ipc.socket(ipc.AF_UNIX, ipc.SOCK_DGRAM) as query:
                query.settimeout(2)
                query.bind(str(report))
                try:
                    query.sendto(b'2 info', str(runtime / ('aurora-control-' + socket.name)))
                    return int(re.search(rb'xdg_activations=(\d+)', query.recv(65536))[1])
                finally:
                    report.unlink()

        baseline = accepted()
        # The protocol returns an opaque string even when issuance was denied.
        # Test keyboard delivery after a server roundtrip, not string content.
        completed(src, src_log, b'N', b'gesture token delivered')
        completed(dest, dest_log, b'B', b'activation processed')
        assert_receiver(src, src_log)
        token.unlink()
        real_token()
        time.sleep(5.1)  # exceeds the server's five-second grant lifetime
        completed(dest, dest_log, b'B', b'activation processed')
        assert_receiver(src, src_log)
        token.unlink()
        real_token()
        before = dest_log.stat().st_size
        completed(dest, dest_log, b'B', b'activation processed')
        until('transferred token focused destination', lambda: b'keyboard enter' in dest_log.read_bytes()[before:], dest)
        # Replay to the original client before sending any fresh input. A new
        # keypress would invalidate the grant and hide a one-shot policy bug.
        completed(src, src_log, b'B', b'activation processed')
        assert_receiver(dest, dest_log)
        token.unlink()
        # A toolkit may redeem before first buffer commit. Distinguish startup
        # correlation from ordinary new-window map focus via the passive count.
        assert accepted() == baseline + 1
        pos = src_log.stat().st_size
        completed(dest, dest_log, b'u', b'unmapped')
        until('unmap returned keyboard to source', lambda: b'keyboard enter' in src_log.read_bytes()[pos:], src)
        real_token()
        completed(dest, dest_log, b'B', b'activation processed')
        assert accepted() == baseline + 1
        completed(dest, dest_log, b'm', b'frame\n')
        until('startup correlated to exact mapped surface', lambda: accepted() == baseline + 2, dest)
        assert_receiver(dest, dest_log)
        token.unlink()
        for p in (src,dest):
            p.stdin.write(b'q'); p.stdin.flush(); assert p.wait(timeout=5)==0
    if not restart and os.getenv('AURORA_TEST_KDE'):
        # A distribution KF application, not another toolkit demo. No X11
        # fallback or host bus. Exercise a real map and compositor-initiated close.
        env = dict(client, QT_QPA_PLATFORM='wayland', WAYLAND_DEBUG='client',
                   HOME=str(work), XDG_CURRENT_DESKTOP='Aurora:X-Aurora')
        env.pop('DISPLAY', None)
        proc, trace = start(stack, 'kcalc', ['dbus-run-session', '--', 'kcalc'], env)
        until('KCalc native frame and app identity', lambda: acknowledged_frame(trace) and
              re.search(rb'set_app_id\("[^"\n]*kcalc[^"\n]*"\)', trace.read_bytes(), re.I), proc)
        sp.run(['xdotool', 'key', 'ctrl+q'], check=True, timeout=4)
        assert proc.wait(timeout=8) == 0 and b'.close()' in trace.read_bytes()
        interaction.record('packaged KCalc native Wayland frame, identity and close')
    if not restart:
        env = dict(client, GDK_BACKEND='wayland', GTK_A11Y='none')
        probe = Path(__file__).with_name('gtk_selection.py')
        t0 = time.monotonic()
        owner, owner_log = start(stack, 'gtk3-copy', [sys.executable, probe, 'owner'], env)
        until('GTK3 owner has keyboard focus', lambda: 'owner focused' in owner_log.read_text(), owner)
        interaction.record(f'GTK3 spawn to observed focus {(time.monotonic()-t0)*1000:.1f}ms')
        sp.run(['xdotool', 'key', 'a'], check=True, timeout=5)
        until('GTK3 published both selections', lambda: 'published' in owner_log.read_text(), owner)
        reader, reader_log = start(stack, 'gtk4-paste', [sys.executable, probe, 'reader'], env)
        until('GTK4 reader has keyboard focus', lambda: 'reader focused' in reader_log.read_text(), reader)
        # Sample the compositor separately; this is not buffer allocation tracing or
        # a peak from the client processes. Report the interval rather than infer zero copy cost.
        start_pss = interaction.pss(aurora.pid)
        samples = [start_pss]
        sp.run(['xdotool', 'key', 'a'], check=True, timeout=5)
        deadline = time.monotonic() + 12
        while reader.poll() is None and time.monotonic() < deadline:
            samples.append(interaction.pss(aurora.pid))
            time.sleep(.01)
        interaction.record(f'Wayland paste compositor PSS base={start_pss} sampled_max={max(samples)} KiB n={len(samples)} (includes reader exit)')
        assert reader.wait(timeout=12) == 0 and 'both verified' in reader_log.read_text()
        owner.terminate()
        owner.wait(timeout=5)
        for daemon in ['services/notifications/aurora-notifications', str(Path(os.environ.get('CARGO_TARGET_DIR','target')).resolve()/'debug/aurora-notifications')]:
            daemon_test, daemon_log = start(stack, 'notification-client', ['dbus-run-session', '--', sys.executable, 'tests/services/notifications.py', daemon], env)
            assert daemon_test.wait(timeout=25) == 0, (daemon_log.read_text()[-1600:],server_log.read_text()[-1600:])
    if restart:
        ephemeral, transient_log = start(stack, 'disconnect', [work/'pattern'], client)
        until('ephemeral client frame', lambda: b'frame\n' in transient_log.read_bytes(), ephemeral)
        interaction.mouse('mousemove', 45, 45, 'keydown', 'Super_L', 'mousedown', 1,
                          'sleep', '.05', 'mousemove', 245, 245)
        until('active drag before disconnect', lambda: pixels(245, 245, pink), ephemeral)
        ephemeral.kill()
        ephemeral.wait(timeout=5)
        until('disconnect cancels grab and erases contents', lambda: not pixels(245, 245, pink), aurora)
        interaction.mouse('mouseup', 1, 'keyup', 'Super_L')
    aurora.send_signal(signal.SIGINT)
    assert aurora.wait(timeout=5) == 0 and not socket.exists() and not socket.with_suffix('.lock').exists()
    timings = sorted(map(int, re.findall(r'render_us=(\d+)', re.sub(r'\x1b\[[0-9;]*m', '', server_log.read_text()))))
    if timings:
        interaction.record(f'render_submit_us n={len(timings)} median={median(timings)} p95={timings[(len(timings)-1)*95//100]}')
    print('::notice::'+'; '.join(interaction.samples), flush=True)
    interaction.samples.clear()
    if restart:
        model = next(line.split(':', 1)[1].strip() for line in Path('/proc/cpuinfo').read_text().splitlines() if line.startswith('model name'))
        mem = Path('/proc/meminfo').read_text().splitlines()[0]
        renderer = re.search(r'GL Renderer: \"([^\"]+)\"', server_log.read_text())
        print(f'::notice::{model}; {len(os.sched_getaffinity(0))} vCPUs; {mem}; {platform.release()}; {renderer[1] if renderer else "software EGL"}', flush=True)
    print('PASS:', 'restart' if restart else 'map, frame, resize, unmap/remap, concurrent native clients, reconnect',
          'and clean teardown', flush=True)


def terminate(signum, frame):
    raise SystemExit(128 + signum)


signal.signal(signal.SIGTERM, terminate)
try:
    rounds = int(os.environ.get('AURORA_SMOKE_ROUNDS', 1))
    if not 1 <= rounds <= 20:
        raise ValueError('AURORA_SMOKE_ROUNDS must be between 1 and 20')
    import function_row
    for layout in ("us", "de"):
        with ExitStack() as stack:
            function_row.run(stack,work,binary,start,until,layout)
    for _ in range(rounds):
        for restart in (False, True):
            with ExitStack() as stack:
                scenario(stack, restart)
    with ExitStack() as stack:
        drag_scenario.run(stack, work, binary, runtime, start, until)
    with ExitStack() as stack:
        display_settings.run(stack, work, binary, runtime, start, until)
    if os.environ.get("AURORA_TEST_X11"):
        with ExitStack() as stack:
            x11.run(stack, work, binary, runtime, start, until)
    with ExitStack() as stack:
        workspaces.run(stack, work, binary, runtime, start, until, assert_quiescent)
    with ExitStack() as stack:
        desktop_session.run(stack, work, binary, runtime, start, until, assert_quiescent)
except BaseException:
    for log in logs:
        print(log.name, log.read_bytes()[-1500:].decode(errors='replace'), file=sys.stderr)
    raise
