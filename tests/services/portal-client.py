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


# On the installed nested display, the chooser itself is Wayland-native.
# Observe it via AT-SPI; inject test keystrokes only at the enclosing Xvfb.
wayland = os.environ.get('AURORA_TEST_NESTED_PORTAL') == '1'
xdotool = '/usr/bin/xdotool'

def accessibles():
    # Fedora's pyatspi.findAllDescendants recursively iterates a NULL child
    # when GTK destroys a dialog between GetChildCount and GetChildAtIndex.
    # Examine the live tree, not a stale child array; bound work per poll.
    pending = [pyatspi.Registry.getDesktop(0)]
    visited = 0
    while pending:
        node = pending.pop()
        if node is None:
            continue
        visited += 1
        if visited > 8192:
            raise AssertionError('synthetic accessibility tree exceeds test limit')
        try:
            yield node
            for index in reversed(range(node.childCount)):
                child = node.getChildAtIndex(index)
                if child is not None:
                    pending.append(child)
        except (LookupError, RuntimeError):
            continue  # this accessible was destroyed while being inspected


def window(title="Open file"):
    if wayland:
        found = []
        for node in accessibles():
            try:
                if (node.name == 'Aurora — ' + title and node.getRole() in
                    (pyatspi.ROLE_DIALOG, pyatspi.ROLE_FILE_CHOOSER, pyatspi.ROLE_FRAME)
                    and node.getState().contains(pyatspi.STATE_SHOWING)):
                    found.append(node)
            except (LookupError, RuntimeError):
                continue
        return found
    proc = subprocess.run([xdotool, 'search', '--onlyvisible', '--name', '^Aurora — ' + title + '$'],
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
    if not wayland: subprocess.run([xdotool, 'windowfocus', '--sync', win], check=True, timeout=5)
    return handle


if wayland:
    subprocess.run([xdotool,'search','--onlyvisible','--name','^Smithay$','windowfocus','--sync'],check=True,timeout=5)

path = Path(os.environ['HOME']) / 'fixture' / 'example.txt'
path.parent.mkdir()
path.write_text('public portal integration fixture')
scheme,=outward(front,root,'org.freedesktop.portal.Settings','Read',GLib.Variant('(ss)',('org.freedesktop.appearance','color-scheme'))).unpack()
assert scheme==1
# A repeated token is not authority over another live request. The real
# desktop frontend can disambiguate the path or reject the duplicate.
opts={'handle_token':GLib.Variant('s','same')}
start=time.monotonic_ns();first=begin(**opts); wait('first repeated-token chooser',window)
print('::notice::%s first public OpenFile to mapped chooser %.1f ms (backend already activated)' % (os.environ['AURORA_PORTAL_TEST_BACKEND'],(time.monotonic_ns()-start)/1e6))
try:
    outward(backend,first,'org.freedesktop.impl.portal.Request','Close',None)
except GLib.Error as err:
    assert Gio.DBusError.get_remote_error(err)=='org.freedesktop.DBus.Error.AccessDenied'
else:
    raise AssertionError('backend accepted a direct application Close')
assert window(), 'denied Close retired a valid frontend request'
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
subprocess.run([xdotool, 'key', 'Escape'], check=True)
assert wait('user cancelled', lambda: responses.get(handle))[0] == 1
handle = request()
outward(front, handle, 'org.freedesktop.portal.Request', 'Close', None)
wait('request closed and dialog removed', lambda: not window())
assert handle not in responses or responses[handle][0] == 1  # Never return a grant on Close.
handle = request()
# Drive keyboard location entry, then the chooser's affirmative action. Do not
# assume GTK3 and GTK4 export identical screen coordinates for row labels.
def visible_node(check):
    for n in accessibles():
        try:
            if n.getState().contains(pyatspi.STATE_SHOWING) and check(n):return n
        except (RuntimeError, LookupError, NotImplementedError): pass
wait('file row visible', lambda:visible_node(lambda n:n.name==path.name))
subprocess.run([xdotool,'key','ctrl+l'],check=True)
entry=wait('location entry',lambda:visible_node(lambda n:n.getState().contains(pyatspi.STATE_FOCUSED) and
                                               n.getState().contains(pyatspi.STATE_EDITABLE)))
assert entry.queryEditableText().setTextContents(str(path))
subprocess.run([xdotool,'key','Return'],check=True)
code, values = wait('user-authorized local file', lambda: responses.get(handle))
assert code == 0 and values.get('uris') == [path.as_uri()], (code, values, path.as_uri())
# Accept the prefilled save name in the synthetic folder. Selection is not a write.
target = path.with_name('new-file.txt')
handle = request('SaveFile', 'Save file', current_name=GLib.Variant('s', target.name))
button = wait('save accept button', lambda: visible_node(lambda n:n.name=='Save file' and
              n.getRole()==pyatspi.ROLE_PUSH_BUTTON))
assert button.queryAction().doAction(0)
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
