"""Fedora installed-only preview gate. This Python harness is *not* in the component PATH."""
from contextlib import ExitStack
from pathlib import Path
import os
import re
import shutil
import signal
import subprocess as sp
import tempfile
import time

assert os.geteuid()!=0, 'test requires an unprivileged graphical user'

def until(predicate, description, seconds=15):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        if preview.poll() is not None: raise AssertionError('installed supervisor exited')
        result=predicate()
        if result:return result
        time.sleep(.06)
    raise AssertionError(description)

def stop(proc):
    if proc.poll() is None:
        proc.terminate()
        try:proc.wait(timeout=8)
        except sp.TimeoutExpired: proc.kill();proc.wait()

def executable(pid):
    try:return Path('/proc',str(pid),'exe').readlink()
    except FileNotFoundError:return None

def child_pids(pid):
    try:kids=list(map(int,Path(f'/proc/{pid}/task/{pid}/children').read_text().split()))
    except FileNotFoundError:return []
    return kids+[n for k in kids for n in child_pids(k)]

with tempfile.TemporaryDirectory() as work, ExitStack() as cleanup:
    root=Path(work); bindir=root/'bin'; bindir.mkdir(); run=root/'runtime';run.mkdir(mode=0o700); home=root/'home';home.mkdir()
    for name in ('bash','dirname','stat','mktemp','mkdir','realpath','sleep','cat','rm','mountpoint','fusermount3',
                 'dbus-daemon','gdbus','xdg-open','pactl','xdpyinfo','Xwayland','xwayland-satellite','aurora-settings'):
        if exe:=shutil.which(name): (bindir/name).symlink_to(exe)
    assert not shutil.which('python3',path=str(bindir))
    env=dict(os.environ,PATH=str(bindir),HOME=str(home),XDG_RUNTIME_DIR=str(run),XDG_DATA_DIRS='/usr/share',
             XDG_CONFIG_DIRS='/etc/xdg',LIBGL_ALWAYS_SOFTWARE='1',GSK_RENDERER='cairo',GTK_A11Y='none',
             DBUS_SYSTEM_BUS_ADDRESS='unix:path='+str(root/'no-system-bus'),PULSE_SERVER='unix:'+str(root/'no-pulse'))
    for k in ('PYTHONHOME','PYTHONPATH','WAYLAND_DISPLAY','WAYLAND_SOCKET','DBUS_SESSION_BUS_ADDRESS'):env.pop(k,None)
    preview=sp.Popen(['/usr/bin/aurora-integrated-preview'],cwd=work,env=env,start_new_session=True);cleanup.callback(stop,preview)
    sock=until(lambda:next(run.glob('*/runtime/*/aurora-control-wayland-*'),None),'installed compositor',45); runtime=sock.parent
    outer=runtime.parent.parent
    client=dict(env,XDG_RUNTIME_DIR=str(runtime),WAYLAND_DISPLAY=sock.name.removeprefix('aurora-control-'),GDK_BACKEND='wayland',
                DBUS_SESSION_BUS_ADDRESS='unix:path='+str(runtime/'bus'),XDG_CONFIG_HOME=str(outer/'config'),XDG_STATE_HOME=str(outer/'state'),XDG_DATA_HOME=str(outer/'data'))
    def call(name,path,method,*args):
        return sp.check_output(['/usr/bin/gdbus','call','--session','--timeout','5','--dest',name,'--object-path',path,'--method',method,*args],env=client,text=True,timeout=8)
    until(lambda:(runtime/'bus').is_socket(),'private bus')
    name='org.aurora.Settings1';assert 'true' in call(name,'/org/aurora/Settings1',name+'.Read')
    def owner(name):
        try:
            reply=call('org.freedesktop.DBus','/org/freedesktop/DBus','org.freedesktop.DBus.GetConnectionUnixProcessID',name)
            return int(re.search(r'uint32 (\d+)',reply)[1])
        except sp.CalledProcessError:return None
    def require(name,path):
        pid=until(lambda:owner(name),name);assert executable(pid)==Path(path),(name,executable(pid));return pid
    require(name,'/usr/libexec/aurora-configd')
    require('org.freedesktop.Notifications','/usr/libexec/aurora-notifications')
    require('org.freedesktop.impl.portal.desktop.aurora','/usr/libexec/aurora-portal')
    front='org.freedesktop.portal.Desktop'
    assert 'uint32' in call(front,'/org/freedesktop/portal/desktop','org.freedesktop.portal.Settings.Read','org.freedesktop.appearance','color-scheme')
    clients=[]
    for exe,busname in [('/usr/bin/aurora-settings','org.aurora.Settings'),('/usr/libexec/aurora/aurora-clipboard','org.aurora.ClipboardHistory')]:
        proc=sp.Popen([exe],env=client,cwd=work);cleanup.callback(stop,proc);clients.append(proc);require(busname,str(Path(exe).resolve()))
    def child(name):return next((p for p in child_pids(preview.pid) if executable(p)==Path(name)),None)
    until(lambda:child('/usr/libexec/aurora/aurora-status'),'installed status stream')
    shell=until(lambda:child('/usr/bin/aurora-shell'),'installed shell');os.kill(shell,signal.SIGKILL)
    until(lambda:(p if (p:=child('/usr/bin/aurora-shell')) and p!=shell else None),'installed shell restart')
    for p in child_pids(preview.pid):
        if exe:=executable(p):assert 'python' not in exe.name.lower(),exe
    for proc in clients:stop(proc)
    preview.terminate();assert preview.wait(timeout=20)==143
    assert not list(run.iterdir()),'private runtime leaked'
print('Installed GTK4 apps, service activation and shell restart/teardown with interpreter-free component PATH passed')
