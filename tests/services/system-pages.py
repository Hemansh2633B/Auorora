"""Private mock system bus; no real adapters/accounts and no power operations."""
import sys
from pathlib import Path
import time
import subprocess
import unittest

import dbus
import dbusmock
import gi

gi.require_version('Gtk', '3.0')
from gi.repository import GLib, Gtk
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'services/settings'))
import providers


class SystemPages(dbusmock.DBusTestCase):
    @classmethod
    def setUpClass(cls):
        cls.start_system_bus()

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
