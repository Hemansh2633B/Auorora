"""Independent clients: no Aurora parser, library, PID discovery or launcher."""
import json
import os
from pathlib import Path
import sys
import time

kind = sys.argv[1]
def record():
    with (Path.home()/'events').open('a') as f:
        print(json.dumps(dict(kind=kind,pid=os.getpid(),args=sys.argv[2:],cwd=os.getcwd(),desktop=os.getenv('XDG_CURRENT_DESKTOP'),at=time.monotonic_ns())),file=f)

if kind=='bus':
    from gi.repository import Gio
    a=Gio.Application(application_id='org.example.AuroraStart',flags=Gio.ApplicationFlags.IS_SERVICE)
    a.connect('activate',lambda app:record());sys.exit(a.run([]))
elif kind=='tray':
    from gi.repository import Gio,GLib
    conn=Gio.bus_get_sync(Gio.BusType.SESSION,None)
    # The watcher must accept an actual independent SNI registration.
    iface='org.kde.StatusNotifierItem';xml='<node><interface name="'+iface+'"><method name="Activate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method></interface></node>'
    conn.register_object('/StatusNotifierItem',Gio.DBusNodeInfo.new_for_xml(xml).interfaces[0],lambda *a:a[-1].return_value(None),None,None)
    conn.call_sync('org.kde.StatusNotifierWatcher','/StatusNotifierWatcher','org.kde.StatusNotifierWatcher','RegisterStatusNotifierItem',GLib.Variant('(s)',('/StatusNotifierItem',)),None,Gio.DBusCallFlags.NONE,2000,None);record();GLib.MainLoop().run()
elif kind=='gtk':
    import gi
    gi.require_version('Gtk','3.0')
    from gi.repository import Gtk
    w=Gtk.Window();w.connect('map',lambda *_:record());w.show();Gtk.main()
elif kind=='qt':
    from PyQt5.QtWidgets import QApplication,QWidget
    a=QApplication([]);w=QWidget();w.show();a.processEvents();record();a.exec_()
else:
    record()
    if kind=='long':time.sleep(30)
    if kind=='exit':sys.exit(9)
