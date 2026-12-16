"""Independent X11 startup notification recipient and wire observer. Private X only."""
import os
from pathlib import Path
import re
import select
import socket
import subprocess as sp
import sys
import time
from Xlib import X, display


def client():
    # Capture the launch data before GDK consumes it. This fixture tests the
    # launcher's own completion signal, not GTK's automatic completion message.
    seq = os.environ.pop('DESKTOP_STARTUP_ID')
    assert re.fullmatch(r'aurora-[0-9a-f]{16}_TIME[0-9]+', seq)
    assert seq != os.environ.get('XDG_ACTIVATION_TOKEN')
    import gi
    gi.require_version('Gtk', '3.0')
    gi.require_version('GdkX11', '3.0')
    from gi.repository import GdkX11, GLib, Gtk
    Gtk.Window.set_auto_startup_notification(False)
    window = Gtk.Window(title='Startup fixture')
    window.set_wmclass('fixture-instance', 'AuroraStartupClass')
    window.set_default_size(160, 80)
    window.add(Gtk.Label(label='Startup notification recipient'))
    d = display.Display()
    def identify(widget, _event):
        xid = GdkX11.X11Window.get_xid(widget.get_window())
        x = d.create_resource_object('window', xid)
        assert x.get_wm_class() == ('fixture-instance', 'AuroraStartupClass')
        assert x.get_attributes().map_state == X.IsViewable
        x.change_property(d.intern_atom('_NET_STARTUP_ID'), d.intern_atom('UTF8_STRING'), 8, seq.encode())
        d.sync()
        return False
    window.connect('map-event', identify)
    window.show_all()
    # Run a rendering toolkit event loop: an X MapNotify is not proof of a
    # committed buffer on the XWM's corresponding Wayland toplevel.
    GLib.timeout_add(1600, lambda: Gtk.main_quit() or False)
    Gtk.main()
    window.destroy()
    d.close()


def drive(binary):
    runtime = Path(os.environ['XDG_RUNTIME_DIR'])
    ws = os.environ['WAYLAND_DISPLAY']
    root = runtime / 'startup-apps'
    apps = root / 'applications'
    apps.mkdir(parents=True)
    (apps / 'org.example.Startup.desktop').write_text('[Desktop Entry]\nType=Application\nName=Startup fixture\nStartupNotify=true\nStartupWMClass=AuroraStartupClass\nExec=/usr/bin/python3 '+str(Path(__file__).resolve())+' client\n')
    d = display.Display()
    first, more = [d.intern_atom(s) for s in ('_NET_STARTUP_INFO_BEGIN', '_NET_STARTUP_INFO')]
    d.screen().root.change_attributes(event_mask=X.PropertyChangeMask); d.sync()
    messages = []; chunks = {}; seen = False; snapshots = []
    tmp = runtime / (ws + '.shell.' + str(os.getpid()))
    with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as report:
        report.bind(str(tmp)); report.sendto(b'2 hello', str(runtime / ('aurora-control-'+ws)))
        report.settimeout(2)
        assert report.recv(16384).startswith(b'2 state '), 'missing compositor subscription'
        with sp.Popen([binary, '--launch-id', 'org.example.Startup.desktop'], env=dict(os.environ, XDG_DATA_HOME=str(root))) as p:
            try:
                end = time.monotonic()+3.5  # must complete on map, not expiry at four seconds
                while time.monotonic()<end and not (seen and len(messages)>=2):
                    ready, _, _ = select.select([report, d], [], [], .05)
                    if report in ready:
                        packet = report.recv(16384)
                        snapshots.append(packet[-240:])
                        seen |= b'\tAuroraStartupClass' in packet
                    while d.pending_events():
                        e = d.next_event()
                        if e.type!=X.ClientMessage or e.client_type not in (first,more): continue
                        sender = e.window.id
                        if e.client_type==first: chunks[sender] = bytearray()
                        if sender not in chunks: continue
                        chunks[sender].extend(bytes(e.data[1]))
                        if 0 in chunks[sender]: messages.append((sender, bytes(chunks.pop(sender)).split(b'\0')[0]))
                assert seen, f'WM_CLASS did not reach native task; wire messages={len(messages)}, launcher={p.poll()}, states={snapshots[-3:]!r}'
                assert len(messages)==2, f'expected new/remove before expiry; observed {len(messages)}, launcher={p.poll()}'
                seq = re.fullmatch(rb'new: ID=(aurora-[0-9a-f]{16}_TIME\d+) NAME=Aurora SCREEN=\d+',messages[0][1])
                assert seq and messages[1]==(messages[0][0], b'remove: ID='+seq[1]), 'startup sequence did not retire on mapped ID'
                assert p.wait(timeout=3)==0
            finally:
                if p.poll() is None: p.kill()
                tmp.unlink(missing_ok=True)
    d.close()


if sys.argv[1]=='client': client()
else: drive(sys.argv[1])
