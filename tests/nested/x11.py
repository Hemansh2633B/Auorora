"""An authenticated X server distinct from Xvfb, with a real translated GTK window."""
import os
from pathlib import Path
import signal
import subprocess as sp
import sys


def run(stack, work, binary, runtime, start, until):
    config = work / 'x11.toml'
    config.write_text('xwayland = true\n[outputs]\nvirtual_pair=true\n')
    comp, log = start(stack, 'compat', [binary, '--config', config], os.environ.copy())
    marker = until('authenticated X server and XWM', lambda: next(runtime.glob('aurora-x11-*/display'), None), comp)
    ws = marker.parent.name.removeprefix('aurora-x11-')
    env = dict(os.environ, DISPLAY=':' + marker.read_text(), XAUTHORITY=str(marker.parent/'authority'),
               WAYLAND_DISPLAY=ws, GDK_BACKEND='x11', AURORA_X11_FIXTURE='1')
    assert env['DISPLAY'] != os.environ['DISPLAY']
    assert sp.run(['xdpyinfo'], env=dict(env, XAUTHORITY='/dev/null'), stdout=sp.DEVNULL,
                  stderr=sp.DEVNULL, timeout=3).returncode != 0
    sp.run(['xdotool','search','--onlyvisible','--name','^Smithay$','windowfocus','--sync'], check=True, timeout=3)
    startup = sp.run([sys.executable, Path(__file__).with_name('x11_startup.py'),
                      Path(binary).resolve().with_name('aurora-shell')], env=env,
                     timeout=10, capture_output=True, text=True)
    assert startup.returncode == 0, 'X11 startup probe: ' + startup.stderr[-1400:]
    probe = Path(__file__).with_name('gtk_selection.py')
    source, output = start(stack, 'x11-owner', [sys.executable, probe, 'owner'], env)
    until('rootless GTK3 X11 window mapped and activated', lambda: 'owner focused' in output.read_text(), source)
    def key(keys):
        sp.run(['xdotool', 'key', keys], check=True, timeout=4)
    key('t')
    until('GTK X11 transient focused',lambda:'dialog focused' in output.read_text(),source)
    dialog,=sp.check_output(['xdotool','search','--onlyvisible','--name','^Aurora transient fixture$'],env=env,text=True).splitlines()
    assert 'window id #' in sp.check_output(['xprop','-id',dialog,'WM_TRANSIENT_FOR'],env=env,text=True)
    key('Escape');until('transient destroyed',lambda:'dialog destroyed' in output.read_text(),source)
    key('Super_L+2'); key('Super_L+1')
    until('translated X11 window refocused on its workspace', lambda: output.read_text().count('owner focused') >= 2, source)
    key('Super_L+f')
    until('X11 fullscreen geometry matches first logical output', lambda: 'owner size 640 800' in output.read_text(), source)
    key('Super_L+o'); key('Super_L+f')
    sp.run(['xdotool','key','a'], check=True, timeout=3)
    until('X client received physical host key', lambda: 'published' in output.read_text(), source)
    # A native client must not silently depend on the X display under test
    # via an input method or an X11 accessibility-bus address lookup.
    way = dict(env, GDK_BACKEND='wayland', GTK_IM_MODULE='simple', NO_AT_BRIDGE='1')
    way.pop('DISPLAY'); way.pop('XAUTHORITY')
    reader, result = start(stack, 'wayland-paste-x', [sys.executable, probe, 'reader'], way)
    until('native destination focus', lambda: 'reader focused' in result.read_text(), reader)
    sp.run(['xdotool','key','a'], check=True, timeout=3)
    assert reader.wait(timeout=15) == 0 and 'both verified' in result.read_text()
    owner2, o2 = start(stack, 'wayland-copy-x', [sys.executable, probe, 'owner'], way)
    until('Wayland owner focused', lambda: 'owner focused' in o2.read_text(), owner2)
    key('a')
    until('Wayland published', lambda: 'published' in o2.read_text(), owner2)
    reader2, r2 = start(stack, 'x11-paste', [sys.executable, probe, 'reader'], env)
    until('X11 destination focus', lambda: 'reader focused' in r2.read_text(), reader2)
    key('a')
    assert reader2.wait(timeout=15) == 0 and 'both verified' in r2.read_text()
    # Focus the X client before publishing (selection writes need an actual seat serial).
    foc, focuslog=start(stack,'x11-focus',[sys.executable,probe,'owner'],env)
    until('new X client focused',lambda:'owner focused' in focuslog.read_text(),foc)
    key('a');until('X input serial arrived',lambda:'published' in focuslog.read_text(),foc)
    incr, chunks = start(stack,'x11-incr',[sys.executable,Path(__file__).with_name('x11_incr.py')],env)
    until('INCR owner ready',lambda:'owner ready' in chunks.read_text(),incr)
    reader3,r3=start(stack,'incr-paste',[sys.executable,probe,'reader'],dict(way,AURORA_INCR_FIXTURE='1'))
    until('INCR destination focused',lambda:'reader focused' in r3.read_text(),reader3)
    key('a');assert reader3.wait(timeout=15)==0, r3.read_text()
    assert 'completed 64 chunks' in chunks.read_text()
    # The private Xwayland's maximum request size is below 20 MiB. Check the
    # INCR atom on the wire instead of inferring it from the payload size.
    large, published=start(stack,'large-wayland-owner',[sys.executable,probe,'owner'],dict(way,AURORA_REVERSE_INCR='1'))
    until('large source focused',lambda:'owner focused' in published.read_text(),large)
    key('a');until('large source published',lambda:'published' in published.read_text(),large)
    focus, got=start(stack,'x11-destination-focus',[sys.executable,probe,'reader'],env)
    until('XWM owns destination focus',lambda:'reader focused' in got.read_text(),focus)
    for how in ('disconnect','complete'):
        rx, transfer=start(stack,'x11-incr-'+how,[sys.executable,Path(__file__).with_name('x11_receive.py'),how],env)
        assert rx.wait(timeout=15)==0,transfer.read_text()
    # Signal exactly the X server for the display allocated to this test session.
    xpid, = sp.check_output(['pgrep','-f','^Xwayland ' + env['DISPLAY'] + ' '], text=True).splitlines()
    assert owner2.poll() is None, ('before X restart', owner2.returncode, o2.read_text()[-320:])
    os.kill(int(xpid), signal.SIGKILL)
    source.wait(timeout=8)
    until('bounded X server restart', lambda: log.read_text().count('Authenticated XWayland ready') >= 2, comp)
    # The restarted X server is a child of our private adapter (not Xvfb).
    server,=sp.check_output(['pgrep','-f','^Xwayland '+env['DISPLAY']+' '],text=True).splitlines()
    parent=int(Path(f'/proc/{server}/stat').read_text().rsplit(')',1)[1].split()[1])
    assert Path(f'/proc/{parent}/exe').readlink().name=='xwayland-satellite'
    assert owner2.poll() is None, ('after X restart', owner2.returncode, o2.read_text()[-320:])
    os.kill(parent,signal.SIGKILL)
    until('XWM crash recovered',lambda:log.read_text().count('Authenticated XWayland ready')>=3,comp)
    sp.run(['xdpyinfo'],env=env,stdout=sp.DEVNULL,check=True,timeout=3)
    assert owner2.poll() is None, ('after XWM restart', owner2.returncode, o2.read_text()[-320:])
    # Liveness isn't responsiveness: force a synchronous Wayland round trip
    # on the *same* GDK display connection used for copy before the crashes.
    os.kill(owner2.pid,signal.SIGUSR1)
    until('independent Wayland display round trip after XWM restart', lambda:'native sync complete' in o2.read_text(), owner2)
    comp.send_signal(signal.SIGINT)
    assert comp.wait(timeout=8) == 0 and not marker.parent.exists()
