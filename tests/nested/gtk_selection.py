"""Two processes on the nested Wayland display, not the host clipboard."""
import os
import sys

import gi

owner = sys.argv[1] == 'owner'
gi.require_version('Gtk', '3.0' if owner else '4.0')
gi.require_version('Gdk', '3.0' if owner else '4.0')
from gi.repository import Gdk, GLib, Gtk

# Bigger than a pipe buffer, including multi-byte UTF-8. Never print the data.
text = 'Aurora λ\n' * 131072
primary = '別の選択'
if os.environ.get('AURORA_X11_FIXTURE'):
    text, primary = 'X11 clipboard fixture', 'X11 primary fixture'
window = Gtk.Window()
window.set_default_size(180, 80)
loop = GLib.MainLoop()
verified = set()

if owner:
    def publish(*_):
        for selection, value in [(Gdk.SELECTION_CLIPBOARD, text), (Gdk.SELECTION_PRIMARY, primary)]:
            Gtk.Clipboard.get(selection).set_text(value, -1)
        print('published', flush=True)
        return True
    if os.environ.get('AURORA_X11_FIXTURE'):
        window.connect('size-allocate', lambda _, a: print('owner size', a.width, a.height, flush=True))
    window.connect('key-press-event', publish)
    window.connect('focus-in-event', lambda *_: print('owner focused', flush=True) or False)
    window.show_all()
else:
    def receive(clipboard, result, name):
        value = clipboard.read_text_finish(result)
        if value != (text if name == 'clipboard' else primary):
            print('selection mismatch:', name, 'length', len(value) if value is not None else None, flush=True)
            loop.quit()
            return
        verified.add(name)
        if len(verified) == 2:
            print('both verified', flush=True)
            loop.quit()

    def read(*_):
        display = window.get_display()
        for name, clipboard in [('clipboard', display.get_clipboard()), ('primary', display.get_primary_clipboard())]:
            clipboard.read_text_async(None, receive, name)
        return True
    keys = Gtk.EventControllerKey.new()
    keys.connect('key-pressed', read)
    window.add_controller(keys)
    window.connect('notify::is-active', lambda *_: window.is_active() and print('reader focused', flush=True))
    window.present()
loop.run()
sys.exit(0 if len(verified) == 2 else 1)
