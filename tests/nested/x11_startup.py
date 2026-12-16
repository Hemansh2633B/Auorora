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
    d = display.Display()
    x = d.screen().root.create_window(10, 10, 96, 64, 0, X.CopyFromParent)
    x.set_wm_class('fixture-instance', 'AuroraStartupClass')
    x.set_wm_name('Startup fixture')
    seq = os.environ['DESKTOP_STARTUP_ID']
    assert re.fullmatch(r'aurora-[0-9a-f]{16}_TIME[0-9]+', seq)
    assert seq != os.environ.get('XDG_ACTIVATION_TOKEN')
    x.change_property(d.intern_atom('_NET_STARTUP_ID'), d.intern_atom('UTF8_STRING'), 8, seq.encode())
    x.map(); d.sync()
    time.sleep(1.25)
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
    messages = []; chunks = {}; seen = False
    tmp = runtime / (ws + '.shell.' + str(os.getpid()))
    with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as report:
        report.bind(str(tmp)); report.sendto(b'2 hello', str(runtime / ('aurora-control-'+ws)))
        with sp.Popen([binary, '--launch-id', 'org.example.Startup.desktop'], env=dict(os.environ, XDG_DATA_HOME=str(root))) as p:
            try:
                end = time.monotonic()+3.5  # must complete on map, not expiry at four seconds
                while time.monotonic()<end and not (seen and len(messages)>=2):
                    ready, _, _ = select.select([report, d], [], [], .05)
                    if report in ready:
                        seen |= b'\tAuroraStartupClass' in report.recv(16384)
                    while d.pending_events():
                        e = d.next_event()
                        if e.type!=X.ClientMessage or e.client_type not in (first,more): continue
                        sender = e.window.id
                        if e.client_type==first: chunks[sender] = bytearray()
                        if sender not in chunks: continue
                        chunks[sender].extend(bytes(e.data[1]))
                        if 0 in chunks[sender]: messages.append(bytes(chunks.pop(sender)).split(b'\0')[0])
                assert seen, f'WM_CLASS did not reach native task; wire messages={len(messages)}, launcher={p.poll()}'
                assert len(messages)==2, f'expected new/remove before expiry; observed {len(messages)}'
                seq = re.fullmatch(rb'new: ID=(aurora-[0-9a-f]{16}_TIME\d+) NAME=Aurora SCREEN=\d+',messages[0])
                assert seq and messages[1]==b'remove: ID='+seq[1], 'startup sequence did not retire on mapped ID'
                assert p.wait(timeout=3)==0
            finally:
                if p.poll() is None: p.kill()
                tmp.unlink(missing_ok=True)
    d.close()


if sys.argv[1]=='client': client()
else: drive(sys.argv[1])
