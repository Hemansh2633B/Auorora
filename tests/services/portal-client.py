"""Public frontend integration. Only use inside test-portal.sh's isolated bus/X server."""
import os
import itertools
from pathlib import Path
import subprocess
import time

from gi.repository import Gio, GLib
import pyatspi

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


def window(title="Open file"):
    proc = subprocess.run(['xdotool', 'search', '--onlyvisible', '--name', '^Aurora — ' + title + '$'],
                          capture_output=True)
    return proc.stdout.decode().splitlines() if proc.returncode == 0 else []


def begin(method='OpenFile', title='Open file', **extra):
    options = {'handle_token': GLib.Variant('s', 'test' + str(next(tokens))),
               'current_folder': GLib.Variant('ay', os.fsencode(path.parent) + b'\x00'), **extra}
    handle, = outward(front, root, 'org.freedesktop.portal.FileChooser', method,
                      GLib.Variant('(ssa{sv})', ('', 'Synthetic file request', options))).unpack()
    return handle


def request(method='OpenFile', title='Open file', **extra):
    handle = begin(method, title, **extra)
    win = wait('user-visible chooser', lambda: window(title))[-1]
    subprocess.run(['xdotool', 'windowfocus', '--sync', win], check=True, timeout=5)
    return handle


path = Path(os.environ['HOME']) / 'fixture' / 'example.txt'
path.parent.mkdir()
path.write_text('public portal integration fixture')
scheme,=outward(front,root,'org.freedesktop.portal.Settings','Read',GLib.Variant('(ss)',('org.freedesktop.appearance','color-scheme'))).unpack()
assert scheme==1
# A repeated token is not authority over another live request. The real
# desktop frontend can disambiguate the path or reject the duplicate.
opts={'handle_token':GLib.Variant('s','same')}
first=begin(**opts); wait('first repeated-token chooser',window)
try:
    second=begin(**opts)
except GLib.Error as err:
    assert 'InvalidArgument' in str(err) or 'Exists' in str(err)
else:
    assert second!=first
    wait('independent duplicate-token chooser',lambda:len(window())==2)
    outward(front,second,'org.freedesktop.portal.Request','Close',None)
wait('first request still open',lambda:len(window())==1)
outward(front,first,'org.freedesktop.portal.Request','Close',None)
wait('duplicate-token cleanup',lambda:not window())
# Separate unique bus owner, not a simulated NameOwnerChanged signal.
peer=Gio.DBusConnection.new_for_address_sync(os.environ['DBUS_SESSION_BUS_ADDRESS'],
    Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT|Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,None,None)
peer.call_sync(front,root,'org.freedesktop.portal.FileChooser','OpenFile',
    GLib.Variant('(ssa{sv})',('','Ephemeral requester',{})),None,Gio.DBusCallFlags.NONE,5000,None)
wait('ephemeral requester dialog',window)
peer.close_sync(None);wait('requester loss removes dialog',lambda:not window())
# Four outstanding backend Request objects; rejecting a fifth must not close a sibling.
handles = [begin() for _ in range(4)]
wait('four distinct dialogs', lambda: len(window()) == 4)
overflow = begin()
assert wait('concurrency limit', lambda: responses.get(overflow))[0] != 0
for i, handle in enumerate(handles):
    outward(front, handle, 'org.freedesktop.portal.Request', 'Close', None)
    wait('only the selected request closed', lambda: len(window()) == 3-i)
    assert not responses.get(handle) or responses[handle][0] != 0
unsupported = begin(choices=GLib.Variant('a(ssa(ss)s)', [('enabled','Option',[],'false')]))
assert wait('unsupported choices rejected', lambda: responses.get(unsupported))[0] != 0
assert not window()
handle = request()
subprocess.run(['xdotool', 'key', 'Escape'], check=True)
assert wait('user cancelled', lambda: responses.get(handle))[0] == 1
handle = request()
outward(front, handle, 'org.freedesktop.portal.Request', 'Close', None)
wait('request closed and dialog removed', lambda: not window())
assert handle not in responses or responses[handle][0] == 1  # Never return a grant on Close.
handle = request()
# Select the actual displayed row rather than timing text entry against GTK's
# asynchronous folder completion. Full UI runs on the synthetic Xvfb display.
def visible_node(name):
    desktop = pyatspi.Registry.getDesktop(0)
    for app in desktop:
        try:
            cell = pyatspi.findDescendant(app, lambda node: node.name == name and
                                          node.getState().contains(pyatspi.STATE_SHOWING))
            if cell:
                rect = cell.queryComponent().getExtents(pyatspi.DESKTOP_COORDS)
                if rect.width > 0 and rect.height > 0:
                    return rect
        except (RuntimeError, LookupError, NotImplementedError):
            pass
rect = wait('file row visible in GTK chooser', lambda: visible_node(path.name))
subprocess.run(['xdotool', 'mousemove', str(rect.x + min(20, rect.width // 2)), str(rect.y + rect.height // 2),
                'click', '--repeat', '2', '1'], check=True)
code, values = wait('user-authorized local file', lambda: responses.get(handle))
assert code == 0 and values.get('uris') == [path.as_uri()], (code, values, path.as_uri())
# Accept the prefilled save name in the synthetic folder. Selection is not a write.
target = path.with_name('new-file.txt')
handle = request('SaveFile', 'Save file', current_name=GLib.Variant('s', target.name))
rect = wait('save accept button', lambda: visible_node('Save file'))
subprocess.run(['xdotool', 'mousemove', str(rect.x + rect.width // 2), str(rect.y + rect.height // 2),
                'click', '1'], check=True)
code, values = wait('user-authorized save destination', lambda: responses.get(handle))
assert code == 0 and values.get('uris') == [target.as_uri()] and not target.exists()
try:
    outward(backend, root, 'org.freedesktop.impl.portal.FileChooser', 'OpenFile',
            GLib.Variant('(osssa{sv})', (handle, 'forged.app', '', 'Fake', {})))
except GLib.Error as err:
    assert 'AccessDenied' in str(err)
else:
    raise AssertionError('backend accepted an application as portal frontend')
print('Frontend OpenFile and SaveFile, user cancel, Request.Close and direct call rejection passed')
