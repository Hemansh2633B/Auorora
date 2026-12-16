"""Drive only the host chooser; the sandbox has no display, home or network grant."""
import os
from pathlib import Path
import re
import subprocess as sp
import sys
import time
from gi.repository import Gio, GLib
import pyatspi

path = Path(os.environ['HOME'], 'private-document.txt')
path.write_bytes(b'Aurora portal fixture\n')
app = sys.argv[1]
sandbox = ['flatpak', 'run', '--env=AURORA_DENIED_PATH='+str(path), app]
def focused(editable=False):
    end = time.monotonic() + 8
    while time.monotonic() < end:
        try:
            for app_node in pyatspi.Registry.getDesktop(0):
                for dialog in app_node:
                    if dialog.name != 'Aurora — Open file':
                        continue
                    node = pyatspi.findDescendant(dialog, lambda n:
                        n.getState().contains(pyatspi.STATE_FOCUSED) and
                        (not editable or n.getState().contains(pyatspi.STATE_EDITABLE)))
                    if node:
                        return node
        except (LookupError, RuntimeError, AttributeError):
            pass  # widget disappeared during a tree update
        time.sleep(.04)
    raise AssertionError('no focused ' + ('location entry' if editable else 'chooser widget'))

for mode in ('cancel', 'open'):
    with sp.Popen([*sandbox, mode], stdout=sp.PIPE, text=True) as p:
        try:
            end = time.monotonic() + 12
            while time.monotonic() < end and p.poll() is None:
                window = sp.run(['xdotool', 'search', '--onlyvisible', '--name', '^Aurora — Open file$'], capture_output=True)
                if window.returncode == 0:
                    break
                time.sleep(.05)
            else:
                raise AssertionError('sandbox did not open a mapped host chooser')
            def xd(*args):
                sp.run(['xdotool', *args], check=True, timeout=4)
            xd('windowfocus', '--sync', window.stdout.splitlines()[-1])
            focused()
            if mode == 'cancel':
                xd('key', 'Escape')
            else:
                xd('key', 'ctrl+l')
                assert focused(editable=True).queryEditableText().setTextContents(str(path))
                xd('key', 'Return')
            out, _ = p.communicate(timeout=15)
            assert p.returncode == 0, mode
        finally:
            if p.poll() is None:
                p.kill()

# Use the actual grant returned by the frontend, not a second host-created
# export. A fresh sandbox first proves the path works, then must lose access.
match = re.fullmatch(r'document-id=([a-f0-9]{1,64})\n', out)
assert match, 'missing document ID from the successful sandbox read'
doc = match[1]
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
service = 'org.freedesktop.portal.Documents'

def documents(method, args):
    return bus.call_sync(service, '/org/freedesktop/portal/documents', service, method,
                         args, None, Gio.DBusCallFlags.NONE, 5000, None).unpack()

def permissions():
    source, grants = documents('Info', GLib.Variant('(s)', (doc,)))
    assert bytes(source).rstrip(b'\0') == os.fsencode(path)
    return grants.get(app, [])

initial = permissions()
assert 'read' in initial and 'write' not in initial, initial
sp.run([*sandbox, 'granted', doc], timeout=15, check=True)
documents('RevokePermissions', GLib.Variant('(ssas)', (doc, app, initial)))
assert 'read' not in permissions()
sp.run([*sandbox, 'revoked', doc], timeout=15, check=True)
assert path.read_bytes() == b'Aurora portal fixture\n'
print('PASS: Flatpak cancelled, read the selected document, and lost access on revoke')
