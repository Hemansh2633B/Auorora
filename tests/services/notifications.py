"""Private session bus on the running Aurora test display. Real libnotify and GIO clients."""
import subprocess
import time
from gi.repository import Gio, GLib

name = 'org.freedesktop.Notifications'
path = '/org/freedesktop/Notifications'
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
proc = subprocess.Popen(['services/notifications/aurora-notifications'])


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
    ident = notify(0, 0)
    assert notify(ident, 150) == ident
    ctx = GLib.MainContext.default()
    end = time.monotonic() + 4
    while (ident, 1) not in signals and time.monotonic() < end:
        while ctx.pending():
            ctx.iteration(False)
        time.sleep(.02)
    assert (ident, 1) in signals
    invoke('Show', iface='org.aurora.NotificationCenter1')
    invoke('CloseNotification', GLib.Variant('(u)', (notify(0, 0),)))
    assert proc.poll() is None
finally:
    proc.terminate()
    proc.wait(timeout=3)
