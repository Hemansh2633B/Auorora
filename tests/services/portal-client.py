"""Public frontend integration. Only use inside test-portal.sh's isolated bus/X server."""
import os
import itertools
import xml.etree.ElementTree as ET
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
duplicates = set()
tokens = itertools.count()


def response(bus, sender, path, interface, member, params, _):
    if path in responses:
        duplicates.add(path)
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

def accessibles(max_depth=None, subtree=None):
    # Fedora's pyatspi.findAllDescendants recursively iterates a NULL child
    # when GTK destroys a dialog between GetChildCount and GetChildAtIndex.
    # Examine the live tree, not a stale child array; bound work per poll.
    pending = [(subtree if subtree is not None else pyatspi.Registry.getDesktop(0), 0)]
    visited = 0
    while pending:
        node, depth = pending.pop()
        if node is None:
            continue
        visited += 1
        if visited > 8192:
            raise AssertionError('synthetic accessibility tree exceeds test limit')
        try:
            yield node
            if max_depth is not None and depth >= max_depth:
                continue
            for index in reversed(range(node.childCount)):
                child = node.getChildAtIndex(index)
                if child is not None:
                    pending.append((child, depth + 1))
        except (LookupError, RuntimeError):
            continue  # this accessible was destroyed while being inspected


def window(title="Open file"):
    if wayland:
        found = []
        for node in accessibles(max_depth=2):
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
ephemeral, = peer.call_sync(front,root,'org.freedesktop.portal.FileChooser','OpenFile',
    GLib.Variant('(ssa{sv})',('','Ephemeral requester',{})),None,Gio.DBusCallFlags.NONE,5000,None).unpack()
wait('ephemeral requester dialog',window)
peer.close_sync(None);wait('requester loss removes dialog',lambda:not window())
# A closed GTK window is not an acknowledgement that its request has left
# the backend object server. Introspect *that interface*, not just its parent
# path (GDBus can return an empty node for an unregistered object).
def registered(handle):
    try:
        xml, = outward(backend, handle, 'org.freedesktop.DBus.Introspectable',
                       'Introspect', None).unpack()
    except GLib.Error as err:
        if Gio.DBusError.get_remote_error(err) in (
                'org.freedesktop.DBus.Error.UnknownObject',
                'org.freedesktop.DBus.Error.UnknownMethod'):
            return False
        raise
    return any(i.get('name') == 'org.freedesktop.impl.portal.Request'
               for i in ET.fromstring(xml).findall('interface'))


def visible_ids():
    return {w.path if wayland else w for w in window()}


wait('requester-loss unregister', lambda: not registered(ephemeral))
for cycle in range(2):
    # Establish four simultaneous requests and associate each public handle
    # with its one newly mapped XID / accessible path. Never trust title order.
    live = {}
    for count in range(1, 5):
        handle = begin()
        before = set(live.values())
        def mapped():
            assert handle not in responses, (handle, responses.get(handle))
            now = visible_ids()
            if registered(handle) and len(now) == count and before <= now:
                return now - before
        new, = wait(f'mapped request {handle} at occupancy {count}', mapped)
        live[handle] = new
    assert len(live) == 4 and len(visible_ids()) == 4
    overflow = begin()
    code, fields = wait('concurrency limit', lambda: responses.get(overflow))
    assert code != 0 and not fields.get('uris') and not registered(overflow)
    # Close out of insertion order. Counts alone cannot detect closing the
    # wrong sibling. Every remaining request must retain its original UI.
    order = list(live)
    for handle in (order[2], order[0], order[3], order[1]):
        del live[handle]
        outward(front, handle, 'org.freedesktop.portal.Request', 'Close', None)
        wait(f'unmap and unregister {handle}', lambda:
             visible_ids() == set(live.values()) and not registered(handle))
        assert all(registered(sibling) and sibling not in responses for sibling in live)
        assert handle not in responses or responses[handle][0] != 0
assert not duplicates, duplicates
# Some frontend versions reject malformed values before allocating a Request.
# Require that specific protocol error, not just any D-Bus failure.
try:
    malformed = begin(choices=GLib.Variant('a(ssa(ss)s)', [('enabled','Option',[],'not-a-boolean')]))
except GLib.Error as err:
    assert Gio.DBusError.get_remote_error(err) == 'org.freedesktop.portal.Error.InvalidArgument', err
else:
    code, fields = wait('invalid boolean selection rejected', lambda: responses.get(malformed))
    assert code != 0 and not fields.get('uris') and not fields.get('choices') and not registered(malformed)
assert not window()
# These values are individually valid to the frontend. The Aurora backend's
# independent per-request bound must reject them without presenting a dialog.
excess = begin(choices=GLib.Variant('a(ssa(ss)s)', [
    (f'option{i}', 'Option', [], 'false') for i in range(17)]))
code, fields = wait('backend choice bound', lambda: responses.get(excess))
assert code != 0 and not fields.get('uris') and not fields.get('choices') and not window() and not registered(excess), (code,fields)
handle = request()
if wayland:
    # STATE_SHOWING is published before the compositor necessarily delivers
    # wl_keyboard.enter. An XTEST Escape at that point goes to the old client.
    def chooser_focus():
        for dialog in window():
            try:
                if any(n.getState().contains(pyatspi.STATE_FOCUSED) for n in accessibles(subtree=dialog)):
                    return True
            except (LookupError, RuntimeError):
                pass
    wait('mapped chooser has keyboard focus before Escape', chooser_focus)
subprocess.run([xdotool, 'key', 'Escape'], check=True)
code, fields = wait('user cancelled', lambda: responses.get(handle))
assert code == 1 and not fields.get('uris') and handle not in duplicates
wait('cancelled chooser retired', lambda: not window() and not registered(handle))
handle = request()
outward(front, handle, 'org.freedesktop.portal.Request', 'Close', None)
wait('request closed and dialog removed', lambda: not window())
assert handle not in responses or responses[handle][0] == 1  # Never return a grant on Close.
rust_choices = '/services/portal/' not in os.environ['AURORA_PORTAL_TEST_BACKEND']
choices = GLib.Variant('a(ssa(ss)s)', [('extra', 'Include extras', [], 'false'),
    ('encoding', 'Encoding', [('ascii','ASCII'), ('unicode','Unicode')], 'unicode')])
handle = request(**({'choices': choices} if rust_choices else {}))
# Drive keyboard location entry, then the chooser's affirmative action. Do not
# assume GTK3 and GTK4 export identical screen coordinates for row labels.
def visible_node(check):
    for n in accessibles():
        try:
            if n.getState().contains(pyatspi.STATE_SHOWING) and check(n):return n
        except (RuntimeError, LookupError, NotImplementedError): pass
wait('file row visible', lambda:visible_node(lambda n:n.name==path.name))
if rust_choices:
    check = wait('boolean application choice', lambda:visible_node(lambda n:n.name=='Include extras' and n.getRole()==pyatspi.ROLE_CHECK_BOX))
    # GTK4 exposes this checkbox's role/state but not an AT-SPI Action.
    # Exercise actual keyboard navigation in the focused host/Wayland chooser.
    assert not check.getState().contains(pyatspi.STATE_CHECKED)
    for _ in range(48):
        if check.getState().contains(pyatspi.STATE_FOCUSED):
            break
        subprocess.run([xdotool, 'key', 'Tab'], check=True, timeout=2)
        time.sleep(.04)
    assert check.getState().contains(pyatspi.STATE_FOCUSED), 'choice unreachable using Tab'
    subprocess.run([xdotool, 'key', 'space'], check=True, timeout=2)
    wait('choice visibly enabled', lambda:check.getState().contains(pyatspi.STATE_CHECKED))
subprocess.run([xdotool,'key','ctrl+l'],check=True)
entry=wait('location entry',lambda:visible_node(lambda n:n.getState().contains(pyatspi.STATE_FOCUSED) and
                                               n.getState().contains(pyatspi.STATE_EDITABLE)))
assert entry.queryEditableText().setTextContents(str(path))
subprocess.run([xdotool,'key','Return'],check=True)
code, values = wait('user-authorized local file', lambda: responses.get(handle))
assert code == 0 and values.get('uris') == [path.as_uri()], (code, values, path.as_uri())
if rust_choices: assert dict(values['choices']) == {'extra':'true', 'encoding':'unicode'}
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

if os.environ.get('AURORA_TEST_OPEN_URI') == '1':
    uri = 'aurora-fixture://sample/resource'
    marker = Path.home() / 'received-uri'
    for accept in (False, True):
        options = {'ask': GLib.Variant('b', True),
                   'handle_token': GLib.Variant('s', 'app' + str(next(tokens)))}
        handle, = outward(front, root, 'org.freedesktop.portal.OpenURI', 'OpenURI',
                          GLib.Variant('(ssa{sv})', ('', uri, options))).unpack()
        wait('OpenURI application chooser', lambda: window('Open with'))
        label = 'Open' if accept else 'Cancel'
        button = wait('application decision', lambda: visible_node(
            lambda n: n.name == label and n.getRole() == pyatspi.ROLE_PUSH_BUTTON
            and n.getState().contains(pyatspi.STATE_SENSITIVE)))
        assert button.queryAction().doAction(0)
        code, _ = wait('OpenURI response', lambda: responses.get(handle))
        assert code == (0 if accept else 1), code
        wait('retired application chooser', lambda: not window('Open with'))
        if accept:
            wait('frontend dispatched selected handler', lambda: marker.exists() and marker.read_text().splitlines() == [uri])
        else:
            assert not marker.exists()
