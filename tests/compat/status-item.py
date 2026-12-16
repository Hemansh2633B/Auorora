"""An independent SNI and DBusMenu implementation for the GTK host integration test."""
import subprocess as sp
import sys
import time
from gi.repository import Gio, GLib

item_iface = 'org.kde.StatusNotifierItem'
menu_iface = 'com.canonical.dbusmenu'
watch_iface = 'org.kde.StatusNotifierWatcher'
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
xml = '''<node><interface name="org.kde.StatusNotifierItem">
<property name="Status" type="s" access="read"/><property name="Title" type="s" access="read"/>
<property name="IconPixmap" type="a(iiay)" access="read"/><property name="Menu" type="o" access="read"/>
<method name="Activate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<signal name="NewTitle"/></interface><interface name="com.canonical.dbusmenu">
<method name="AboutToShow"><arg type="i" direction="in"/><arg type="b" direction="out"/></method>
<method name="GetLayout"><arg type="i" direction="in"/><arg type="i" direction="in"/><arg type="as" direction="in"/>
<arg type="u" direction="out"/><arg type="(ia{sv}av)" direction="out"/></method>
<method name="Event"><arg type="i" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="in"/><arg type="u" direction="in"/></method>
</interface></node>'''
iface = Gio.DBusNodeInfo.new_for_xml(xml).interfaces
activated = False
clicked = False

def get_prop(_c, _s, _p, _i, key):
    return {'Status': GLib.Variant('s', 'NeedsAttention'), 'Title': GLib.Variant('s', 'Completed' if clicked else 'Updated' if activated else 'Fixture'),
            'IconPixmap': GLib.Variant('a(iiay)', [(1, 1, bytes([255, 8, 16, 32]))]), 'Menu': GLib.Variant('o', '/Menu')}[key]

def method(_c, _s, _p, _i, name, args, inv):
    global activated, clicked
    if name == 'Activate':
        activated = True
        inv.return_value(None)
        bus.emit_signal(None, '/Item', item_iface, 'NewTitle', None)
    elif name == 'AboutToShow':
        inv.return_value(GLib.Variant('(b)', (False,)))
    elif name == 'GetLayout':
        leaf = GLib.Variant('(ia{sv}av)', (17, {'label': GLib.Variant('s', 'Fixture action')}, []))
        inv.return_value(GLib.Variant('(u(ia{sv}av))', (1, (0, {}, [leaf]))))
    elif name == 'Event':
        clicked = args.unpack()[:2] == (17, 'clicked')
        inv.return_value(None)
        bus.emit_signal(None, '/Item', item_iface, 'NewTitle', None)

bus.register_object('/Item', iface[0], method, get_prop, None)
bus.register_object('/Menu', iface[1], method, None, None)
with sp.Popen([sys.argv[1], '--status-watcher']) as watcher:
    try:
        for _ in range(100):
            try:
                bus.call_sync(watch_iface, '/StatusNotifierWatcher', watch_iface, 'RegisterStatusNotifierItem', GLib.Variant('(s)', ('/Item',)), None, Gio.DBusCallFlags.NO_AUTO_START, 1000, None)
                break
            except GLib.Error:
                time.sleep(.04)
        else:
            raise AssertionError('watcher did not accept item')
        with sp.Popen([sys.argv[2], '--ignored', '--exact', 'tray::tests::host_ui']) as ui:
            end = time.monotonic() + 30
            while ui.poll() is None and time.monotonic() < end:
                GLib.MainContext.default().iteration(False)
                time.sleep(.005)
            if ui.poll() is None:
                ui.kill()
            assert ui.wait() == 0
        assert activated and clicked, 'item and menu must both receive the chosen action'
    finally:
        watcher.terminate()
        watcher.wait(timeout=5)
