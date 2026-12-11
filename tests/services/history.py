"""Exercise the real history window and GDK MIME negotiation on a disposable X server."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'services/settings'))
from clipboard_history import Gdk, GLib, History, TEXT


def until(check):
    end = time.monotonic() + 5
    ctx = GLib.MainContext.default()
    while time.monotonic() < end:
        for _ in range(32):
            if not ctx.iteration(False):
                break
        if check():
            return
        time.sleep(.01)
    raise AssertionError('History did not reach the expected state')


def offer(data, sensitive=False):
    providers = [Gdk.ContentProvider.new_for_bytes(TEXT[0], GLib.Bytes.new(data))]
    if sensitive:
        providers.append(Gdk.ContentProvider.new_for_bytes('application/x-kde-passwordmanagerhint', GLib.Bytes.new(b'1')))
    assert app.clip.set_content(Gdk.ContentProvider.new_union(providers))
    app.keep()


with tempfile.TemporaryDirectory() as folder:
    os.environ['XDG_STATE_HOME'] = folder
    app = History()
    assert app.register(None)
    app.activate()
    until(lambda: app.win.get_mapped() and app.preferences.generation > 0)
    subprocess.run(['xdotool', 'search', '--sync', '--onlyvisible', '--name', '^Clipboard history$', 'windowfocus'], check=True, timeout=4)
    until(app.win.is_active)
    cfg = {'privacy': {'clipboard_entries': 2, 'clipboard_max_bytes': 256}}
    app.configure(cfg)
    assert app.clip.set_content(None)
    app.keep(); assert app.note.get_text() == 'No eligible plain text selection'
    for raw in (b'', b'\0', b'\xff'):
        offer(raw); until(lambda:app.cancel is None); assert not app.entries
    offer(b'fixture'); until(lambda: len(app.entries) == 1)
    assert not app.path.exists()
    offer(b'not retained', True); assert app.note.get_text() == 'No eligible plain text selection'
    offer(b'x' * 257); until(lambda: app.note.get_text() == 'Too large to keep')
    for value in (b'second', b'fixture', b'third'):
        offer(value); until(lambda: app.entries[0][1] == value.decode())
    assert [v for _, v in app.entries] == ['third', 'fixture']
    cfg['privacy']['clipboard_persist'] = True
    app.configure(cfg)
    assert app.path.stat().st_mode & 0o777 == 0o600
    app.configure(None)  # service loss is not permission to rewrite the file
    app.entries.clear(); app.configure(cfg)
    assert [v for _, v in app.entries] == ['third', 'fixture']
    app.clear(); assert not app.entries and not app.path.exists()
    offer(b'last'); until(lambda: app.path.exists())
    cfg['privacy']['clipboard_persist'] = False
    app.configure(cfg); assert not app.path.exists()
    app.win.destroy()
print('History MIME filtering, byte/count bounds, deduplication, opt-in restore and erase passed')
