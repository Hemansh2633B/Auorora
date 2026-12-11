"""An authenticated X server distinct from Xvfb, with a real translated GTK window."""
import os
from pathlib import Path
import signal
import subprocess as sp
import sys


def run(stack, work, binary, runtime, start, until):
    config = work / 'x11.toml'
    config.write_text('xwayland = true\n')
    comp, log = start(stack, 'compat', [binary, '--config', config], os.environ.copy())
    marker = until('authenticated X server and XWM', lambda: next(runtime.glob('aurora-x11-*/display'), None), comp)
    ws = marker.parent.name.removeprefix('aurora-x11-')
    env = dict(os.environ, DISPLAY=':' + marker.read_text(), XAUTHORITY=str(marker.parent/'authority'),
               WAYLAND_DISPLAY=ws, GDK_BACKEND='x11', AURORA_X11_FIXTURE='1')
    assert env['DISPLAY'] != os.environ['DISPLAY']
    assert sp.run(['xdpyinfo'], env=dict(env, XAUTHORITY='/dev/null'), stdout=sp.DEVNULL,
                  stderr=sp.DEVNULL, timeout=3).returncode != 0
    sp.run(['xdotool','search','--onlyvisible','--name','^Smithay$','windowfocus','--sync'], check=True, timeout=3)
    probe = Path(__file__).with_name('gtk_selection.py')
    source, output = start(stack, 'x11-owner', [sys.executable, probe, 'owner'], env)
    until('rootless GTK3 X11 window mapped and activated', lambda: 'owner focused' in output.read_text(), source)
    sp.run(['xdotool','key','a'], check=True, timeout=3)
    until('X client received physical host key', lambda: 'published' in output.read_text(), source)
    reader, result = start(stack, 'wayland-paste-x', [sys.executable, probe, 'reader'], dict(env, GDK_BACKEND='wayland'))
    until('native destination focus', lambda: 'reader focused' in result.read_text(), reader)
    sp.run(['xdotool','key','a'], check=True, timeout=3)
    assert reader.wait(timeout=15) == 0 and 'both verified' in result.read_text()
    # Signal exactly the X server for the display allocated to this test session.
    xpid, = sp.check_output(['pgrep','-f','^Xwayland ' + env['DISPLAY'] + ' '], text=True).splitlines()
    os.kill(int(xpid), signal.SIGKILL)
    source.wait(timeout=8)
    until('bounded X server restart', lambda: log.read_text().count('Authenticated XWayland ready') >= 2, comp)
    comp.send_signal(signal.SIGINT)
    assert comp.wait(timeout=8) == 0 and not marker.parent.exists()
