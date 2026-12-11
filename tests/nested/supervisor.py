"""Run the real source preview launcher, not a stand-in process supervisor."""
import os
from pathlib import Path
import signal
import subprocess as sp
import tempfile
import time


def until(check, desc, timeout=15):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        val=check()
        if val:return val
        if preview.poll() is not None: raise AssertionError('preview exited early')
        time.sleep(.03)
    raise TimeoutError(desc)

def descendants(pid):
    children=Path(f'/proc/{pid}/task/{pid}/children')
    try: direct=list(map(int,children.read_text().split()))
    except FileNotFoundError:return []
    return direct+[child for p in direct for child in descendants(p)]

def shellpid():
    for p in descendants(preview.pid):
        try:
            if Path(f'/proc/{p}/exe').readlink().name=='aurora-shell':return p
        except FileNotFoundError: pass

with tempfile.TemporaryDirectory() as d:
    base=Path(d)
    env=dict(os.environ,XDG_RUNTIME_DIR=d,LIBGL_ALWAYS_SOFTWARE='1',DBUS_SESSION_BUS_ADDRESS='unix:path=/nonexistent',GTK_A11Y='none')
    preview=sp.Popen(['scripts/run-integrated-preview.sh'],env=env,start_new_session=True)
    try:
        old=until(shellpid,'supervised shell',90)
        sock,=base.glob('*/runtime/*/aurora-control-wayland-*'); runtime=sock.parent
        # Query this bus only. An activated backend must connect to Aurora even after a crash.
        ownenv=dict(env,XDG_RUNTIME_DIR=str(runtime),WAYLAND_DISPLAY=sock.name.removeprefix('aurora-control-'),DBUS_SESSION_BUS_ADDRESS='unix:path='+str(runtime/'bus'))
        def dbus(name,path,method,*args):
            return sp.check_output(['gdbus','call','--session','--timeout','5','--dest',name,'--object-path',path,'--method',method,*args],env=ownenv,text=True,timeout=7)
        settings='org.aurora.Settings1'
        assert 'true' in dbus(settings,'/org/aurora/Settings1',settings+'.Read')
        for _ in range(2):
            os.kill(old,signal.SIGKILL)
            old=until(lambda:(p if (p:=shellpid()) and p!=old else None),'bounded supervisor restart')
        assert sock.is_socket()
        preview.terminate(); assert preview.wait(timeout=15)==143
        assert not list(base.iterdir()), 'private session directory not cleaned'
        assert not Path(f'/proc/{old}').exists(), 'orphaned supervised shell'
    finally:
        if preview.poll() is None:
            os.killpg(preview.pid,signal.SIGTERM)
            try: preview.wait(timeout=6)
            except sp.TimeoutExpired: os.killpg(preview.pid,signal.SIGKILL);preview.wait()
print('Private preview activation, double shell crash and supervisor SIGTERM cleanup passed')
