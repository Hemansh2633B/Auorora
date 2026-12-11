"""Start and stop only test-owned subprocesses on test-portal.sh's second private bus."""
import os
from contextlib import ExitStack
from pathlib import Path
import subprocess as sp
import time
from gi.repository import Gio, GLib

bus=Gio.bus_get_sync(Gio.BusType.SESSION,None)
front='org.freedesktop.portal.Desktop'; back='org.freedesktop.impl.portal.desktop.aurora'
root='/org/freedesktop/portal/desktop'
def pid(name):
    try:
        return bus.call_sync('org.freedesktop.DBus','/org/freedesktop/DBus','org.freedesktop.DBus','GetConnectionUnixProcessID',GLib.Variant('(s)',(name,)),None,Gio.DBusCallFlags.NONE,2000,None).unpack()[0]
    except GLib.Error: return None

def wait(pred,desc):
    deadline=time.monotonic()+10
    while time.monotonic()<deadline:
        if pred():return
        time.sleep(.04)
    raise AssertionError(desc)

def visible():
    return sp.run(['xdotool','search','--onlyvisible','--name','^Aurora — Open file$'],capture_output=True,timeout=2).returncode==0

def request():
    return bus.call_sync(front,root,'org.freedesktop.portal.FileChooser','OpenFile',GLib.Variant('(ssa{sv})',('','Recovery fixture',{})),None,Gio.DBusCallFlags.NO_AUTO_START,5000,None).unpack()[0]

def stop(p):
    if p.poll() is None:
        p.terminate()
        try:p.wait(timeout=4)
        except sp.TimeoutExpired:p.kill();p.wait()

with ExitStack() as stack:
    def start(name,exe):
        p=sp.Popen([exe],stdin=sp.DEVNULL);stack.callback(stop,p)
        wait(lambda:pid(name)==p.pid,'test child did not acquire name');return p
    assert pid(front) is None and pid(back) is None
    b=start(back,'services/portal/aurora-portal');f=start(front,'/usr/libexec/xdg-desktop-portal')
    request();wait(visible,'first chooser')
    stop(f);wait(lambda:not visible(),'frontend loss must dismiss chooser')
    f=start(front,'/usr/libexec/xdg-desktop-portal');request();wait(visible,'new frontend chooser')
    stop(b);wait(lambda:not visible(),'backend loss must destroy chooser')
    # A new backend retains no old dialogs. A new public request must be closable.
    b=start(back,'services/portal/aurora-portal');handle=request();wait(visible,'backend recovery')
    bus.call_sync(front,handle,'org.freedesktop.portal.Request','Close',None,None,Gio.DBusCallFlags.NO_AUTO_START,5000,None)
    wait(lambda:not visible(),'Close after restart')
print('Private FileChooser frontend and backend process loss/restart passed')
