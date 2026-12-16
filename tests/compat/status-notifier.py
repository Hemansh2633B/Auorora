"""Private bus: independent item and host connections, no Aurora private protocol."""
import os
import subprocess as sp
import sys
import time
from gi.repository import Gio, GLib

watch = 'org.kde.StatusNotifierWatcher'
path = '/StatusNotifierWatcher'


def connect():
    return Gio.DBusConnection.new_for_address_sync(os.environ['DBUS_SESSION_BUS_ADDRESS'],
        Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)


def call(conn, iface, method, sig, args):
    return conn.call_sync(watch, path, iface, method, GLib.Variant(sig, args), None, Gio.DBusCallFlags.NO_AUTO_START, 1500, None).unpack()


def prop(name):
    return call(host, 'org.freedesktop.DBus.Properties', 'Get', '(ss)', (watch, name))[0]


def until(f):
    end = time.monotonic() + 5
    while time.monotonic() < end:
        try:
            if f():
                return
        except GLib.Error:
            pass
        time.sleep(.025)
    raise AssertionError('watcher state did not converge')


def register(conn, method, name):
    return call(conn, watch, 'RegisterStatusNotifier' + method, '(s)', (name,))


with sp.Popen([sys.argv[1], '--status-watcher']) as daemon:
    try:
        host, item = connect(), connect()
        until(lambda: prop('ProtocolVersion') == 0)
        assert prop('RegisteredStatusNotifierItems') == [] and not prop('IsStatusNotifierHostRegistered')
        register(host, 'Host', host.get_unique_name())
        assert prop('IsStatusNotifierHostRegistered')
        try:
            register(host, 'Item', item.get_unique_name())
        except GLib.Error as error:
            assert Gio.DBusError.get_remote_error(error) == 'org.freedesktop.DBus.Error.AccessDenied'
        else:
            raise AssertionError('foreign owner accepted')
        register(item, 'Item', '/Probe')
        register(item, 'Item', '/Probe')
        assert prop('RegisteredStatusNotifierItems') == [item.get_unique_name()+'/Probe']
        item.close_sync(None)
        until(lambda: prop('RegisteredStatusNotifierItems') == [])
        host.close_sync(None)
        host = connect()
        until(lambda: not prop('IsStatusNotifierHostRegistered'))
        print('PASS: SNI host/item registration, owner validation, duplicate and disconnect')
    finally:
        daemon.terminate()
        daemon.wait(timeout=5)
