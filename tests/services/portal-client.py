"""Public frontend integration. Only use inside test-portal.sh's isolated bus/X server."""
import os
import itertools
from pathlib import Path
import subprocess
import time

from gi.repository import Gio, GLib

front = 'org.freedesktop.portal.Desktop'
backend = 'org.freedesktop.impl.portal.desktop.aurora'
root = '/org/freedesktop/portal/desktop'
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
ctx = GLib.MainContext.default()
responses = {}
tokens = itertools.count()


def response(bus, sender, path, interface, member, params, _):
    responses[path] = params.unpack()


bus.signal_subscribe(front, 'org.freedesktop.portal.Request', 'Response', None, None,
                     Gio.DBusSignalFlags.NONE, response, None)


def outward(destination, path, interface, method, params):
    return bus.call_sync(destination, path, interface, method, params, None,
                         Gio.DBusCallFlags.NONE, 10000, None)


def wait(message, check):
    end = time.monotonic() + 12
    while time.monotonic() < end:
        while ctx.pending():
            ctx.iteration(False)
        value = check()
        if value:
            return value
        time.sleep(0.04)
    raise TimeoutError(message)


def window():
    proc = subprocess.run(['xdotool', 'search', '--onlyvisible', '--name', '^Aurora — Open file$'],
                          capture_output=True)
    return proc.stdout.decode().splitlines() if proc.returncode == 0 else []


def request():
    handle, = outward(front, root, 'org.freedesktop.portal.FileChooser', 'OpenFile',
                      GLib.Variant('(ssa{sv})', ('', 'Select a test file', {'handle_token': GLib.Variant('s', 'test' + str(next(tokens)))}))).unpack()
    win = wait('user-visible chooser', window)[-1]
    subprocess.run(['xdotool', 'windowfocus', '--sync', win], check=True, timeout=5)
    return handle


path = Path(os.environ['XDG_RUNTIME_DIR']) / 'example.txt'
path.write_text('public portal integration fixture')
handle = request()
subprocess.run(['xdotool', 'key', 'Escape'], check=True)
assert wait('user cancelled', lambda: responses.get(handle))[0] == 1
handle = request()
outward(front, handle, 'org.freedesktop.portal.Request', 'Close', None)
wait('request closed and dialog removed', lambda: not window())
assert handle not in responses or responses[handle][0] == 1  # Never return a grant on Close.
handle = request()
subprocess.run(['xdotool', 'key', 'ctrl+l'], check=True)
subprocess.run(['xdotool', 'type', str(path)], check=True)
subprocess.run(['xdotool', 'key', 'Return'], check=True)
code, values = wait('user-authorized local file', lambda: responses.get(handle))
assert code == 0 and values.get('uris') == [path.as_uri()], (code, values, path.as_uri())
try:
    outward(backend, root, 'org.freedesktop.impl.portal.FileChooser', 'OpenFile',
            GLib.Variant('(osssa{sv})', (handle, 'forged.app', '', 'Fake', {})))
except GLib.Error as err:
    assert 'AccessDenied' in str(err)
else:
    raise AssertionError('backend accepted an application as portal frontend')
print('Frontend file selection, user cancel, Request.Close and direct call rejection passed')
