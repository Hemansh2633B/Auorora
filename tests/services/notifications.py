"""Private session bus on the running Aurora test display. Real libnotify and GIO clients."""
import subprocess
import time
import sys
import os
import tempfile
import re
from gi.repository import Gio, GLib

name = 'org.freedesktop.Notifications'
path = '/org/freedesktop/Notifications'
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
wire=tempfile.TemporaryFile()
proc = subprocess.Popen([sys.argv[1]],stderr=wire, env=dict(os.environ,WAYLAND_DEBUG='client'))


def invoke(method, params=None, iface=name):
    return bus.call_sync(name, path, iface, method, params, None, Gio.DBusCallFlags.NO_AUTO_START,
                         2000, None).unpack()


def notify(replace, delay):
    return invoke('Notify', GLib.Variant('(susssasa{sv}i)', (
        'Fixture', replace, '', 'Synthetic alert', '<b>plain text</b>', ['default', 'Open'],
        {'urgency': GLib.Variant('y', 2)}, delay)))[0]


try:
    end = time.monotonic() + 6
    while True:
        try:
            assert invoke('GetServerInformation')[0] == 'Aurora'
            break
        except GLib.Error:
            if time.monotonic() > end or proc.poll() is not None:
                raise
            time.sleep(.1)
    subprocess.run(['notify-send', '-t', '100', 'Aurora synthetic notification'], check=True, timeout=3)
    signals = []
    bus.signal_subscribe(name, name, 'NotificationClosed', path, None, Gio.DBusSignalFlags.NONE,
                         lambda *args: signals.append(args[5].unpack()), None)
    assert set(invoke('GetCapabilities')[0])=={'body','actions'}
    try:
        invoke('Notify',GLib.Variant('(susssasa{sv}i)',('Fixture',0,'','','x'*70000,[],{},50)))
    except GLib.Error as err: assert Gio.DBusError.get_remote_error(err)=='org.freedesktop.DBus.Error.LimitsExceeded'
    else: raise AssertionError('oversized notification accepted')
    ident = notify(0, 0)
    # A second unique name cannot take over or close another client's entry.
    peer=Gio.DBusConnection.new_for_address_sync(os.environ['DBUS_SESSION_BUS_ADDRESS'],
        Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT|Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,None,None)
    def other(method,args):
        return peer.call_sync(name,path,name,method,args,None,Gio.DBusCallFlags.NO_AUTO_START,2000,None).unpack()
    foreign,=other('Notify', GLib.Variant('(susssasa{sv}i)',('Fixture',ident,'/tmp/no-file','Other','',[],{},0)))
    assert foreign != ident
    other('CloseNotification',GLib.Variant('(u)',(ident,)))
    try:
        other('Notify',GLib.Variant('(susssasa{sv}i)',('Fixture',0,'','','',['unpaired'],{},0)))
    except GLib.Error as err:
        assert 'InvalidArgs' in str(err)
    else:
        raise AssertionError('odd action list accepted')
    other('CloseNotification',GLib.Variant('(u)',(foreign,)))
    unexpected=[]
    peer.signal_subscribe(name,name,'ActionInvoked',path,None,Gio.DBusSignalFlags.NONE,lambda *a:unexpected.append(a[5].unpack()),None)
    assert notify(ident, 150) == ident
    ctx = GLib.MainContext.default()
    end = time.monotonic() + 4
    while (ident, 1) not in signals and time.monotonic() < end:
        while ctx.pending():
            ctx.iteration(False)
        time.sleep(.02)
    assert (ident, 1) in signals
    if os.environ.get('AURORA_TEST_NOTIFY_A11Y')=='1':
        import pyatspi
        listened=[]
        bus.signal_subscribe(name,name,'ActionInvoked',path,None,Gio.DBusSignalFlags.NONE,
                             lambda *a:listened.append(a[5].unpack()),None)
        actionable=notify(0,0)
        deadline=time.monotonic()+6
        while time.monotonic()<deadline:
            button=None
            for app in pyatspi.Registry.getDesktop(0):
                button=pyatspi.findDescendant(app,lambda n:n.name=='Open' and n.getRole()==pyatspi.ROLE_PUSH_BUTTON)
                if button:break
            if button and button.queryAction().doAction(0):break
            time.sleep(.05)
        assert button is not None, 'no Open action in the external accessibility tree'
        deadline=time.monotonic()+4
        while time.monotonic()<deadline and (actionable,'default') not in listened:
            while ctx.iteration(False):pass
            time.sleep(.03)
        assert (actionable,'default') in listened, 'action not delivered to originating connection'
    assert not unexpected, 'action broadcast to a different unique peer'
    peer.close_sync(None)
    invoke('Show', iface='org.aurora.NotificationCenter1')
    invoke('CloseNotification', GLib.Variant('(u)', (notify(0, 0),)))
    assert proc.poll() is None
except BaseException:
    wire.seek(0);lines=wire.read().decode(errors='replace').splitlines()
    # Only protocol errors and operation names from the isolated synthetic client.
    for line in [s for s in lines if re.search(r'zwlr_layer_(?:shell|surface)_v1[@#]|wl_surface[@#]\d+\.(?:commit|destroy)\(',s)][-32:]:
        print(line[-225:],file=sys.stderr)
    print('Notification fixture:',sys.argv[1], 'pid exit:',proc.poll(),
          [s[-350:] for s in lines if re.search(r'wl_display[@#]1\.error|protocol error|Broken pipe|panicked',s)][-6:],file=sys.stderr)
    raise
finally:
    proc.terminate()
    proc.wait(timeout=3)
