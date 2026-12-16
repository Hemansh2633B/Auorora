"""Check that the GTK menu never sends a stale action to a replacement player."""
import os
import subprocess
import sys
import time

from gi.repository import Gio, GLib

DB = 'org.freedesktop.DBus'
NAME = 'org.mpris.MediaPlayer2.fixture'
PATH = '/org/mpris/MediaPlayer2'
iface = Gio.DBusNodeInfo.new_for_xml('''<node><interface name="org.mpris.MediaPlayer2.Player">
<property name="PlaybackStatus" type="s" access="read"/>
<property name="CanControl" type="b" access="read"/>
<property name="CanPause" type="b" access="read"/>
<method name="PlayPause"/></interface></node>''').interfaces[0]
old = Gio.bus_get_sync(Gio.BusType.SESSION, None)
new = Gio.DBusConnection.new_for_address_sync(
    os.environ['DBUS_SESSION_BUS_ADDRESS'],
    Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
    None, None)


def request(conn, flags):
    reply = conn.call_sync(DB, '/org/freedesktop/DBus', DB, 'RequestName',
                           GLib.Variant('(su)', (NAME, flags)), None, Gio.DBusCallFlags.NONE, 1000, None)
    assert reply.unpack() == (1,)


def prop(_c, _s, _p, _i, key):
    return GLib.Variant('s', 'Playing') if key == 'PlaybackStatus' else GLib.Variant('b', True)


calls = []


def play(conn, _s, _p, _i, method, _args, invocation):
    calls.append((conn.get_unique_name(), method))
    if len(calls) == 1:
        request(new, 2)  # REPLACE_EXISTING; original unique owner stays connected
    invocation.return_value(None)


for conn in (old, new):
    conn.register_object(PATH, iface, play, prop, None)
request(old, 1)  # ALLOW_REPLACEMENT
with subprocess.Popen([sys.argv[1], '--ignored', '--exact', 'media::tests::stale_row']) as probe:
    try:
        deadline = time.monotonic() + 25
        while probe.poll() is None and time.monotonic() < deadline:
            GLib.MainContext.default().iteration(False)
            time.sleep(.005)
        assert probe.poll() == 0, 'media controls did not complete'
        assert calls == [(old.get_unique_name(), 'PlayPause')], calls
    finally:
        if probe.poll() is None:
            probe.kill()
