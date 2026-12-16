"""Fake login1 on a dedicated bus: no real suspend, power operation, or idle inhibitor."""
import json
import os
import select
import subprocess as sp
import time
from contextlib import ExitStack
from gi.repository import Gio,GLib
import pyatspi

# test-device-pages.sh makes this the new dbus-run-session bus, not a host bus.
assert os.environ['DBUS_SYSTEM_BUS_ADDRESS']==os.environ['DBUS_SESSION_BUS_ADDRESS']
name='org.freedesktop.login1';iface=name+'.Manager';path='/org/freedesktop/login1'
xml=f'''<node><interface name="{iface}"><method name="Suspend"><arg type="b" direction="in"/></method>
<method name="CanSuspend"><arg type="s" direction="out"/></method><method name="CanPowerOff"><arg type="s" direction="out"/></method><method name="Inhibit"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="h" direction="out"/></method></interface></node>'''
ctx=GLib.MainContext.default();attempts=[];pipes=[]

def dispatch(_,sender,p,i,method,args,inv):
    assert sender.startswith(':') and p==path and i==iface
    if method.startswith('Can'):
        inv.return_value(GLib.Variant('(s)',('challenge' if method=='CanSuspend' else 'no',)));return
    if method=='Suspend':
        attempts.append(args.unpack());inv.return_dbus_error('org.freedesktop.DBus.Error.AccessDenied','fixture');return
    what,_,_,mode=args.unpack();assert what=='idle' and mode=='block'
    r,w=os.pipe();pipes.append(r);fds=Gio.UnixFDList.new();index=fds.append(w);os.close(w)
    inv.return_value_with_unix_fd_list(GLib.Variant('(h)',(index,)),fds)

def wait(message,test):
    end=time.monotonic()+8
    while time.monotonic()<end:
        while ctx.iteration(False):pass
        assert child.poll() is None
        if value:=test():return value
        time.sleep(.025)
    raise AssertionError(message)

def node(text,modal=False):
    for app in pyatspi.Registry.getDesktop(0):
        try:
            root=pyatspi.findDescendant(app,lambda n:n.getRole() in (pyatspi.ROLE_ALERT,pyatspi.ROLE_DIALOG)) if modal else app
            if root:
                value=pyatspi.findDescendant(root,lambda n:n.name==text and n.getState().contains(pyatspi.STATE_SHOWING) and n.getRole() in (pyatspi.ROLE_PUSH_BUTTON,pyatspi.ROLE_TOGGLE_BUTTON))
                if value:return value
        except (RuntimeError,LookupError):pass

def click(label,modal=False):
    def activate():
        n=node(label,modal)
        return n and n.getState().contains(pyatspi.STATE_SENSITIVE) and n.queryAction().doAction(0)
    wait('activate '+label,activate)
with ExitStack() as stack:
    conn=Gio.bus_get_sync(Gio.BusType.SYSTEM,None)
    info=Gio.DBusNodeInfo.new_for_xml(xml)
    stack.callback(conn.unregister_object,conn.register_object(path,info.interfaces[0],dispatch,None,None))
    def own():return Gio.bus_own_name_on_connection(conn,name,Gio.BusNameOwnerFlags.DO_NOT_QUEUE,None,None)
    token=own();child=sp.Popen([*json.loads(os.environ.get('AURORA_TEST_EXEC_PREFIX','[]')),os.environ['TEST_SETTINGS_BIN']],stdin=sp.DEVNULL);stack.callback(child.wait,4);stack.callback(child.terminate)
    click('Session');click('Suspend');click('Cancel',True);assert not attempts and not node('Shut down') and not node('Restart')
    click('Suspend');click('Suspend',True);wait('interactive denial',lambda:attempts==[(True,)])
    click('Inhibit idle sleep while Settings is open');wait('returned fd',lambda:len(pipes)==1)
    wait('received inhibitor',lambda:node('Release idle sleep inhibitor'));assert not select.select(pipes,[],[],0)[0]
    Gio.bus_unown_name(token)
    wait('fd closed on owner loss',lambda:select.select(pipes,[],[],0)[0]);assert os.read(pipes[0],1)==b''
    os.close(pipes.pop());token=own();stack.callback(Gio.bus_unown_name,token)
    click('Inhibit idle sleep while Settings is open');wait('re-acquired inhibitor',lambda:pipes)
    click('Release idle sleep inhibitor');wait('fd closed on explicit release',lambda:select.select(pipes,[],[],0)[0]);os.close(pipes.pop())
print('Confirmed-only login1 denial and inhibitor descriptor ownership/restart passed')
