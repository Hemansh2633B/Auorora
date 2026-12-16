"""Mock ONLY the systemd manager on the lab's private bus, not the app launcher."""
from gi.repository import Gio, GLib
import os
from pathlib import Path
import sys

root=Path.home();bus=Gio.bus_get_sync(Gio.BusType.SESSION,None)
manager='org.freedesktop.systemd1.Manager'; unit='org.freedesktop.systemd1.Unit'; prefix='/org/freedesktop/systemd1'
xml=f'''<node><interface name="{manager}"><method name="LoadUnit"><arg type="s" direction="in"/><arg type="o" direction="out"/></method><method name="StartUnit"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="o" direction="out"/></method><method name="StopUnit"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="o" direction="out"/></method><method name="SetEnvironment"><arg type="as" direction="in"/></method></interface></node>'''
keys={'ActiveState':'s','LoadState':'s','SourcePath':'s','FragmentPath':'s','NeedDaemonReload':'b','InactiveExitTimestampMonotonic':'t'}
unit_xml=f'<node><interface name="{unit}">'+''.join(f'<property name="{k}" type="{t}" access="read"/>' for k,t in keys.items())+'</interface></node>'

def get_property(conn,sender,path,iface,key):
    id_=path.rsplit('/',1)[1];name=f'app-{id_}@autostart.service';default='inactive'
    if id_=='generated' and (root/'units').is_file():default='active'
    if id_=='target' and (root/'external').exists():default='active'
    values=dict(ActiveState=default,LoadState='loaded',SourcePath=str(root/'system/autostart'/f'{id_}.desktop'),FragmentPath=str(root/'runtime/systemd/generator'/name),NeedDaemonReload=False,InactiveExitTimestampMonotonic=1 if id_=='old' else 0)
    return GLib.Variant(keys[key],values[key])

def method(conn,sender,path,iface,key,args,reply):
    a=args.unpack(); unitname=a[0]
    if key=='SetEnvironment':reply.return_value(None);return
    id_=unitname.removeprefix('app-').removesuffix('@autostart.service')
    if key=='LoadUnit':
        if unitname=='xdg-desktop-autostart.target':id_='target'
        if id_ in ['generated','old','failure','target']:
            reply.return_value(GLib.Variant('(o)',(prefix+'/unit/'+id_,)));return
        reply.return_dbus_error('org.freedesktop.systemd1.NoSuchUnit','fixture');return
    if unitname.startswith('aurora-login@'):
        with (root/'targets').open('a') as f:print(key,unitname,file=f)
        reply.return_value(GLib.Variant('(o)',(prefix+'/job/2',)));return
    with (root/'units').open('a') as f:print(id_,file=f)
    if id_=='failure':reply.return_dbus_error('org.freedesktop.systemd1.JobFailed','fixture');return
    reply.return_value(GLib.Variant('(o)',(prefix+'/job/1',)))

bus.register_object(prefix,Gio.DBusNodeInfo.new_for_xml(xml).interfaces[0],method,None,None)
for id_ in ['generated','old','failure','target']:
    bus.register_object(prefix+'/unit/'+id_,Gio.DBusNodeInfo.new_for_xml(unit_xml).interfaces[0],None,get_property,None)
owner=Gio.bus_own_name_on_connection(bus,'org.freedesktop.systemd1',Gio.BusNameOwnerFlags.NONE,lambda *_:(root/'manager-ready').touch(),None)
GLib.MainLoop().run()
