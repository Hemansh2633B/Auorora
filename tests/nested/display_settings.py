"""The editor gets an unnamed socket only from the real compositor shortcut."""
import os
import signal
import subprocess as sp
import time


def run(stack, work, binary, runtime, start, until):
    comp, log = start(stack, 'display-preview', [binary], os.environ.copy())
    ws = until('compositor socket for display preview', lambda: next((p for p in runtime.glob('wayland-*') if p.is_socket()), None),comp)
    sp.run(['xdotool','search','--onlyvisible','--name','^Smithay$','windowfocus','--sync'],check=True,timeout=3)
    client, events = start(stack,'output-observer',[work/'pattern'],dict(os.environ,WAYLAND_DISPLAY=ws.name))
    until('observer mapped',lambda: b'frame\n' in events.read_bytes(),client)
    def key(s):sp.run(['xdotool','key',s],check=True,timeout=3)
    key('Super_L+Shift_L+d')
    until('display editor focused and populated',lambda: all(v in log.read_text() for v in ('editor focused','editor inventory ready')),comp)
    key('Up');key('alt+p')
    until('scale preview advertised on wl_output',lambda: 'output scale 2' in events.read_text(),client)
    at=events.stat().st_size
    # Nothing is confirmed. Deadline lives in calloop, not a GTK timer.
    time.sleep(6)
    until('unconfirmed mode automatically rolled back',lambda:b'output scale 1' in events.read_bytes()[at:],client)
    comp.send_signal(signal.SIGINT)
    assert comp.wait(timeout=6)==0
