"""Independent activated session owners contend for one disposable on-disk profile."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from pathlib import Path
import fcntl
import os
import signal
import subprocess
from gi.repository import Gio, GLib

name='org.aurora.Settings1'; path='/org/aurora/Settings1'
base=Path(os.environ['XDG_CONFIG_HOME']); assert not base.exists()
def call(conn,method,args=None):
    return conn.call_sync(name,path,name,method,args,None,Gio.DBusCallFlags.NONE,5000,None).unpack()
def stop(proc):
    proc.terminate();proc.wait(timeout=4)
with ExitStack() as stack:
    conns=[]
    for _ in range(2):
        d=subprocess.Popen(['/usr/bin/dbus-daemon','--session','--nofork','--print-address=1'],stdout=subprocess.PIPE,text=True)
        stack.callback(stop,d)
        conn=Gio.DBusConnection.new_for_address_sync(d.stdout.readline().strip(),
             Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT|Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,None,None)
        stack.callback(conn.close_sync,None);conns.append(conn)
    snapshots=[call(c,'Read') for c in conns]
    assert snapshots[0]==snapshots[1] and snapshots[0][0]=='absent'
    def compete(pair):
        i,c=pair
        try:return call(c,'Apply',GLib.Variant('(ss)',('absent',f'# independent session\nmax_windows = {7+i}\n')))[0]
        except GLib.Error as err:
            assert Gio.DBusError.get_remote_error(err)=='org.aurora.Settings1.Rejected';return None
    with ThreadPoolExecutor(2) as pool: commits=list(pool.map(compete,enumerate(conns)))
    assert sum(r is not None for r in commits)==1
    left,right=[call(c,'Read') for c in conns];assert left==right and left[0] in commits and left[2]
    with (base/'aurora/.profile.lock').open('rb') as lock:
        fcntl.flock(lock,fcntl.LOCK_EX)
        for c in conns:
            try:call(c,'Reset',GLib.Variant('(s)',(left[0],)))
            except GLib.Error as err:assert Gio.DBusError.get_remote_error(err)=='org.aurora.Settings1.Rejected'
            else:raise AssertionError('ignored independent writer')
    # Kill only the owner acquired on our private bus. The other login and
    # the reactivated owner must still agree on the exact bytes/revision.
    c=conns[0];pid,=c.call_sync('org.freedesktop.DBus','/org/freedesktop/DBus','org.freedesktop.DBus',
            'GetConnectionUnixProcessID',GLib.Variant('(s)',(name,)),None,Gio.DBusCallFlags.NONE,3000,None).unpack()
    os.kill(pid,signal.SIGKILL)
    import time
    for _ in range(100):
        if not c.call_sync('org.freedesktop.DBus','/org/freedesktop/DBus','org.freedesktop.DBus','NameHasOwner',
                  GLib.Variant('(s)',(name,)),None,Gio.DBusCallFlags.NONE,3000,None).unpack()[0]:break
        time.sleep(.02)
    assert call(c,'Read')==left
    updated=call(conns[1],'Reset',GLib.Variant('(s)',(left[0],)))[0]
    assert call(c,'RestoreBackup',GLib.Variant('(s)',(updated,)))[0]==left[0]
print('Two isolated login buses: single CAS winner, external flock and owner reactivation passed')
