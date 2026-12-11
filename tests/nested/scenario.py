"""Run under a private Xvfb. Protocol progress and host framebuffer checks are independent."""
from contextlib import ExitStack
import os
from pathlib import Path
import signal
import subprocess as sp
import sys
import time

from PIL import ImageGrab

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


def scenario(stack, restart):
    aurora, _ = start(stack, 'aurora', [binary], os.environ.copy())
    socket = until('socket', lambda: next((p for p in runtime.glob('wayland-*') if p.is_socket()), None), aurora)
    client = dict(os.environ, WAYLAND_DISPLAY=socket.name)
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
        for _ in range(2):
            ordinary, trace = start(stack, 'weston-simple-shm', ['weston-simple-shm'],
                                    dict(client, WAYLAND_DEBUG='client'))
            until('ordinary client frame callback', lambda: b'.done(' in trace.read_bytes().split(b'.attach(')[-1]
                  or b'.done(' in trace.read_bytes().partition(b'.attach(')[2], ordinary)
            ordinary.kill()  # exercise disconnect without role destruction requests
            ordinary.wait(timeout=5)
    command('q')
    assert pattern.wait(timeout=5) == 0
    until('destroyed window erased', lambda: not pixels(45, 45, pink), aurora)
    aurora.send_signal(signal.SIGINT)
    assert aurora.wait(timeout=5) == 0 and not socket.exists() and not socket.with_suffix('.lock').exists()
    print('PASS:', 'restart' if restart else 'map, frame, resize, unmap/remap, concurrent native clients, reconnect',
          'and clean teardown', flush=True)


try:
    for restart in (False, True):
        with ExitStack() as stack:
            scenario(stack, restart)
except BaseException:
    for log in logs:
        print(log.name, log.read_bytes()[-6000:].decode(errors='replace'), file=sys.stderr)
    raise
