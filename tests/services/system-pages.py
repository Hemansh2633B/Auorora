"""Private mock system bus; no real adapters/accounts and no power operations."""
import sys
import os
from pathlib import Path
import time
import subprocess
import unittest

import dbus
import dbusmock
import gi

gi.require_version('Gtk', '3.0')
from gi.repository import Gio, GLib, Gtk
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'services/settings'))
import providers


class SystemPages(dbusmock.DBusTestCase):
    @classmethod
    def setUpClass(cls):
        cls.start_system_bus()

    def test_outstanding_replies_and_close(self):
        # An actual second D-Bus connection on this class's private system bus.
        # Keep an invocation alive across loss and reacquisition by the SAME owner.
        name='org.aurora.TestDevice'
        path='/org/aurora/TestDevice'
        service=Gio.DBusConnection.new_for_address_sync(os.environ['DBUS_SYSTEM_BUS_ADDRESS'],
            Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT|Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,None,None)
        self.addCleanup(service.close_sync,None)
        api=Gio.DBusNodeInfo.new_for_xml(f'<node><interface name="{name}"><method name="Wait"/><method name="Deny"/></interface></node>')
        held=[]; results=[]
        def dispatch(_,sender,p,i,method,params,call):
            if method=='Wait': held.append(call)
            else: call.return_dbus_error('org.freedesktop.DBus.Error.AccessDenied','fixture denial')
        reg=service.register_object(path,api.interfaces[0],dispatch,None,None)
        self.addCleanup(service.unregister_object,reg)
        box=Gtk.Box(); p=providers.Provider(box,name,lambda _,done:done(()),lambda p,_:p.label('ready'))
        self.addCleanup(p.close)
        def wait(predicate):
            end=time.monotonic()+7
            while time.monotonic()<end:
                while GLib.MainContext.default().iteration(False): pass
                if predicate():return
                time.sleep(.01)
            self.fail('private provider lifecycle timed out')
        def own():return Gio.bus_own_name_on_connection(service,name,Gio.BusNameOwnerFlags.DO_NOT_QUEUE,None,None)
        def ask(method):p.call(path,name,method,None,results.append)
        token=own();wait(lambda:p.body.get_children())
        ask('Deny');wait(lambda:results==[None]);self.assertIn('AccessDenied',p.note.get_text());results.clear()
        ask('Wait');wait(lambda:held);wait(lambda:results==[None]);held.pop().return_value(None);results.clear()
        ask('Wait');wait(lambda:held);Gio.bus_unown_name(token);wait(lambda:p.owner is None)
        token=own();self.addCleanup(Gio.bus_unown_name,token);wait(lambda:p.body.get_children())
        held.pop().return_value(None)
        ask('Wait');wait(lambda:held);self.assertEqual(results,[])
        p.close();held.pop().return_value(None)
        while GLib.MainContext.default().iteration(False):pass
        self.assertIsNone(p.owner);self.assertEqual(results,[])

    def test_services(self):
        pages = {name: Gtk.Box() for name in ('Network', 'Power', 'Bluetooth')}
        window = Gtk.Window()
        window.add(pages['Bluetooth'])
        network, blue, power, login = providers.attach(pages)
        ctx = GLib.MainContext.default()

        def expect(p, text):
            end = time.monotonic() + 6
            while time.monotonic() < end:
                while ctx.pending():
                    ctx.iteration(False)
                labels = [w.get_label() for w in p.body.get_children()] + [p.note.get_text()]
                if any(text in s for s in labels):
                    return
                time.sleep(.02)
            self.fail(f'Expected {text!r}, got {labels!r}')

        def mock(name, props=None):
            proc, obj = self.spawn_server_template(name, props or {}, stdout=subprocess.DEVNULL)
            self.addCleanup(proc.wait)
            self.addCleanup(proc.terminate)
            return proc, dbus.Interface(obj, 'org.bluez.Mock' if name == 'bluez5' else dbusmock.MOCK_IFACE)

        for p in [network, blue, power, login]:
            expect(p, 'unavailable')
        _, nm = mock('networkmanager')
        expect(network, 'No wired or Wi-Fi adapter')
        nm.AddEthernetDevice('dev1', 'eth0', 100)
        expect(network, 'Wired · Active')
        proc, bt = mock('bluez5')
        expect(blue, 'No Bluetooth adapter')
        bt.AddAdapter('hci0', 'Test adapter')
        expect(blue, 'Test adapter')
        addr = '02:00:00:00:00:01'
        bt.AddDevice('hci0', addr, 'Fixture device')
        bt.PairDevice('hci0', addr)
        expect(blue, 'Trust device')
        def choose(title, response):
            def answer():
                dialog = next(w for w in Gtk.Window.list_toplevels() if isinstance(w, Gtk.MessageDialog))
                self.assertEqual(dialog.get_property('secondary-text'), 'Fixture device')
                dialog.response(response)
                return False
            GLib.idle_add(answer)
            next(w for w in blue.body.get_children() if w.get_label() == title).clicked()
        choose('Trust device', Gtk.ResponseType.CANCEL)
        choose('Trust device', Gtk.ResponseType.OK)
        expect(blue, 'Stop trusting device')
        choose('Stop trusting device', Gtk.ResponseType.OK)
        expect(blue, 'Trust device')
        proc.terminate(); proc.wait(timeout=3)
        expect(blue, 'unavailable')
        mock('bluez5')
        expect(blue, 'No Bluetooth adapter')
        mock('upower', {'OnBattery': True})
        expect(power, 'On battery')


if __name__ == '__main__':
    unittest.main()
