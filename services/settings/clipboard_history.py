#!/usr/bin/python3
"""User-invoked text history. No background data-control or shell-wide read access."""
import json
import os
from pathlib import Path
import tempfile
import stat

import gi
gi.require_version('Gtk', '4.0')
gi.require_version('Gdk', '4.0')
os.environ.setdefault("GSK_RENDERER", "cairo")  # plain text list; avoid a GPU renderer per history window
from gi.repository import Gdk, Gio, GLib, Gtk
from profile_client import Preferences

TEXT = ('text/plain;charset=utf-8', 'text/plain')
SENSITIVE = ('x-kde-passwordmanagerhint', 'application/x-kde-passwordmanagerhint', 'x-kde-onlyreplaceempty',
             'application/x-keepassxc', 'application/x-kde-passwordmanager')


class History(Gtk.Application):
    def __init__(self):
        super().__init__(application_id='org.aurora.ClipboardHistory')
        self.entries = []
        self.limit, self.size, self.persist = 16, 16384, False
        self.cancel = None
        self.deadline = 0
        state = Path(os.environ.get('XDG_STATE_HOME') or Path.home()/'.local/state')
        self.path = state / 'aurora/clipboard.json' if state.is_absolute() else None

    def do_activate(self):
        win = self.get_active_window()
        if win:
            return win.present()
        self.win = Gtk.ApplicationWindow(application=self, title='Clipboard history')
        self.win.set_default_size(380, 340)
        self.clip = self.win.get_display().get_clipboard()
        self.clip.connect('changed', lambda *_: self.stop_read())
        self.win.connect('notify::is-active', lambda *_: not self.win.is_active() and self.stop_read())
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, margin_top=12, margin_bottom=12,
                      margin_start=12, margin_end=12)
        bar = Gtk.Box(spacing=8)
        for title, cb in [('Keep current text', self.keep), ('Clear history', self.clear)]:
            b = Gtk.Button(label=title)
            b.connect('clicked', lambda _, fn=cb: fn())
            bar.append(b)
        box.append(bar)
        self.note = Gtk.Label(label='Nothing saved automatically. Choose text to keep.', wrap=True)
        box.append(self.note)
        scroll = Gtk.ScrolledWindow(vexpand=True)
        self.listing = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        scroll.set_child(self.listing)
        box.append(scroll)
        self.win.set_child(box)
        self.preferences = Preferences(self.configure)
        self.win.present()

    def stop_read(self):
        if self.deadline:
            GLib.source_remove(self.deadline)
            self.deadline = 0
        if self.cancel:
            self.cancel.cancel()
            self.cancel = None

    def clear(self):
        self.stop_read()
        self.entries.clear()
        self.remove_file()
        self.refresh()

    def remove_file(self):
        if self.path:
            try:
                self.path.unlink(missing_ok=True)
            except OSError:
                self.note.set_text('Could not remove the private history file')

    def configure(self, profile):
        self.stop_read()
        prefs = (profile or {}).get('privacy', {})
        self.limit, self.size = prefs.get('clipboard_entries', 16), prefs.get('clipboard_max_bytes', 16384)
        persist = bool(prefs.get('clipboard_persist')) and self.path is not None
        if persist and not self.persist:
            try:
                fd = os.open(self.path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
                with os.fdopen(fd, 'rb') as f:
                    st = os.fstat(fd)
                    if stat.S_ISREG(st.st_mode) and st.st_uid == os.getuid() and st.st_mode & 0o777 == 0o600:
                        data = f.read(4194305)
                        if len(data) <= 4194304:
                            values = json.loads(data)
                            if isinstance(values, list):
                                self.entries.extend(tuple(v) for v in values[:self.limit] if isinstance(v,list) and
                                    len(v)==2 and v[0] in TEXT and isinstance(v[1],str) and len(v[1].encode())<=self.size)
            except (OSError, ValueError, RecursionError):
                pass
        if not persist and profile is not None:
            self.remove_file()
        self.persist = persist
        self.entries = [v for v in dict.fromkeys(self.entries) if len(v[1].encode())<=self.size][:self.limit]
        self.refresh()

    def refresh(self):
        while child := self.listing.get_first_child():
            self.listing.remove(child)
        for mime, text in self.entries:
            b = Gtk.Button(label=text.replace('\n', ' ')[:42] + ' · ' + mime)
            b.connect('clicked', lambda _, value=text: self.clip.set(value))
            self.listing.append(b)
        if not self.entries:
            self.listing.append(Gtk.Label(label='History is empty'))
        if self.persist:
            if not self.entries:
                self.remove_file()
                return
            try:
                self.save()
            except OSError:
                self.note.set_text('Kept in memory; private storage unavailable')

    def save(self):
        # Escaping control characters in JSON can expand bounded UTF-8 entries.
        # Limit the on-disk representation too, never write a file we cannot load.
        parts = []
        total = 2
        for entry in self.entries:
            chunk = json.dumps(entry, ensure_ascii=False).encode('utf8')
            total += len(chunk) + bool(parts)
            if total > 4194304:
                break
            parts.append(chunk)
        self.path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        fd, tmp = tempfile.mkstemp(dir=self.path.parent)
        try:
            with os.fdopen(fd, 'wb') as f:
                f.write(b'[' + b','.join(parts) + b']')
            os.replace(tmp, self.path)
        finally:
            Path(tmp).unlink(missing_ok=True)

    def keep(self):
        self.stop_read()
        formats = self.clip.get_formats().get_mime_types()
        if not self.win.is_active() or any(f.lower() in SENSITIVE for f in formats) or not set(formats).intersection(TEXT):
            self.note.set_text('No eligible plain text selection')
            return
        cancel = self.cancel = Gio.Cancellable()
        data = bytearray()
        def timeout():
            self.deadline = 0
            self.stop_read()
            self.note.set_text('Selection timed out')
            return False
        self.deadline = GLib.timeout_add_seconds(5, timeout)
        def finish(message=None):
            if self.cancel is cancel:
                self.stop_read()
                if message: self.note.set_text(message)
        def opened(clip, result):
            try:
                stream, mime = clip.read_finish(result)
            except GLib.Error:
                finish('Selection unavailable')
                return
            def chunk(_, res):
                try:
                    part = stream.read_bytes_finish(res).get_data()
                    if self.cancel is not cancel:
                        pass
                    elif part:
                        data.extend(part)
                        if len(data) <= self.size:
                            stream.read_bytes_async(min(4096,self.size + 1 - len(data)),0,cancel,chunk)
                            return
                        finish('Too large to keep')
                    else:
                        value = data.decode('utf8')
                        if value and '\0' not in value:
                            self.entries = ([(mime,value)] + [e for e in self.entries if e[1] != value])[:self.limit]
                            finish('Kept in history')
                            self.refresh()
                        else: finish('Empty or invalid plain text')
                except (GLib.Error, UnicodeError, OSError):
                    finish('Could not keep selection')
                stream.close_async(0,None,None)
            stream.read_bytes_async(min(self.size+1,4096),0,cancel,chunk)
        self.clip.read_async(TEXT, 0, cancel, opened)


if __name__ == '__main__':
    import sys
    sys.exit(History().run(sys.argv))
