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
        proc.terminate(); proc.wait(timeout=3)
        expect(blue, 'unavailable')
        mock('bluez5')
        expect(blue, 'No Bluetooth adapter')
        mock('upower', {'OnBattery': True})
        expect(power, 'On battery')


if __name__ == '__main__':
    unittest.main()
