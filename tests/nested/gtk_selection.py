"""Two processes on the nested Wayland display, not the host clipboard."""
import os
import sys
import time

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
if os.environ.get('AURORA_REVERSE_INCR'):
    text='Z' * (20*1024*1024)
window = Gtk.Window()
window.set_default_size(180, 80)
loop = GLib.MainLoop()
verified = set()

if os.environ.get('AURORA_INCR_FIXTURE'):
    text='0123456789abcdef' * 65536

if owner:
    if os.environ.get('GDK_BACKEND')=='wayland' and os.environ.get('AURORA_X11_FIXTURE'):
        import signal
        def sync_display():
            window.get_display().sync();print('native sync complete',flush=True);return True
        GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGUSR1, sync_display)
    def publish(_,event):
        if os.environ.get('AURORA_X11_FIXTURE') and event.keyval==Gdk.KEY_t:
            dialog=Gtk.Dialog(title='Aurora transient fixture', transient_for=window, modal=True)
            dialog.add_button('Dismiss',Gtk.ResponseType.CLOSE)
            dialog.connect('response',lambda *_:dialog.destroy())
            dialog.connect('key-press-event',lambda _,e: dialog.response(Gtk.ResponseType.CLOSE) or True if e.keyval==Gdk.KEY_Escape else False)
            dialog.connect('focus-in-event',lambda *_:print('dialog focused',flush=True) or False)
            dialog.connect('destroy',lambda *_:print('dialog destroyed',flush=True))
            dialog.show_all();return True
        for selection, value in [(Gdk.SELECTION_CLIPBOARD, text), (Gdk.SELECTION_PRIMARY, primary)]:
            Gtk.Clipboard.get(selection).set_text(value, -1)
        window.get_display().sync()  # ensure both set_selection requests have reached the server
        print('published', flush=True)
        return True
    if os.environ.get('AURORA_X11_FIXTURE'):
        window.connect('size-allocate', lambda _, a: print('owner size', a.width, a.height, flush=True))
    window.connect('key-press-event', publish)
    window.connect('focus-in-event', lambda *_: print('owner focused', flush=True) or False)
    window.show_all()
else:
    rounds = 1 if os.environ.get('AURORA_X11_FIXTURE') else 4
    clip_only = bool(os.environ.get('AURORA_INCR_FIXTURE'))
    start_ns = 0
    def receive(clipboard, result, name):
        try:
            value = clipboard.read_text_finish(result)
        except GLib.Error:
            print('selection read failed:', name, flush=True)
            loop.quit()
            return
        if value != (text if name == 'clipboard' else primary):
            print('selection mismatch:', name, 'length', len(value) if value is not None else None, flush=True)
            loop.quit()
            return
        verified.add(name)
        if len(verified) == (1 if clip_only else 2):
            global rounds
            rounds -= 1
            if rounds:
                verified.clear(); GLib.idle_add(request); return
            print(f'transfer batch us={(time.monotonic_ns()-start_ns)//1000}', flush=True)
            print('both verified', flush=True)
            loop.quit()

    def request():
        display = window.get_display()
        for name, clipboard in [('clipboard', display.get_clipboard()), ('primary', display.get_primary_clipboard())]:
            if not clip_only or name=='clipboard': clipboard.read_text_async(None, receive, name)
        return False
    def read(*_):
        global start_ns
        if not start_ns:
            start_ns=time.monotonic_ns(); request()
        return True
    keys = Gtk.EventControllerKey.new()
    keys.connect('key-pressed', read)
    window.add_controller(keys)
    window.connect('notify::is-active', lambda *_: window.is_active() and print('reader focused', flush=True))
    if os.environ.get('AURORA_WAIT_SELECTION'):
        # XDG activation and wl_data_device.selection are distinct events. An
        # active GTK window alone does not mean its MIME offer has arrived.
        display=window.get_display()
        selections=(display.get_clipboard(),display.get_primary_clipboard())
        def offered(*_):
            if window.is_active() and all(any(m.startswith('text/plain') for m in clip.get_formats().get_mime_types()) for clip in selections):
                print('both text offers ready',flush=True)
        for clip in selections: clip.connect('changed',offered)
        window.connect('notify::is-active',offered)
    window.present()
loop.run()
sys.exit(0 if not owner and rounds == 0 else 1)
