"""External GTK4 Settings client against disposable system services (no host devices)."""
import os
import subprocess
import time
import unittest
import dbus
import dbusmock
import pyatspi

class Devices(dbusmock.DBusTestCase):
    @classmethod
    def setUpClass(cls): cls.start_system_bus()

    def test_bluetooth_owner_and_confirmation(self):
        child=subprocess.Popen([os.environ['TEST_SETTINGS_BIN']],stdin=subprocess.DEVNULL)
        self.addCleanup(child.wait,4); self.addCleanup(child.terminate)
        def find(text):
            for app in pyatspi.Registry.getDesktop(0):
                try:
                    n=pyatspi.findDescendant(app,lambda n:n.name==text and n.getState().contains(pyatspi.STATE_SHOWING))
                    if n:return n
                except (LookupError,RuntimeError): pass
        def expect(text):
            end=time.monotonic()+8
            while time.monotonic()<end:
                self.assertIsNone(child.poll());n=find(text)
                if n:return n
                time.sleep(.05)
            names=[]
            for app in pyatspi.Registry.getDesktop(0):
                names.extend(n.name for n in pyatspi.findAllDescendants(app,lambda n:n.name and n.getState().contains(pyatspi.STATE_SHOWING)))
            offscreen=any(pyatspi.findDescendant(app,lambda n:n.name==text) for app in pyatspi.Registry.getDesktop(0))
            self.fail(f'missing visible accessible {text!r} (in tree: {offscreen}); showing: {names[-50:]}')
        def press(text):
            # The dialog response completes on a later GLib turn. Its parent
            # button may still be insensitive when the AT-SPI action returns.
            end=time.monotonic()+8
            while time.monotonic()<end:
                n=find(text)
                for _ in range(4):
                    if not n:break
                    try:
                        action=n.queryAction()
                        if n.getState().contains(pyatspi.STATE_SENSITIVE) and action.nActions and action.doAction(0):return
                    except (RuntimeError,NotImplementedError):pass
                    n=n.parent
                time.sleep(.05)
            self.fail('missing activation action: '+text)
        def bluez():
            p,obj=self.spawn_server_template('bluez5',{},stdout=None)
            self.addCleanup(p.wait,4);self.addCleanup(p.terminate)
            return p, dbus.Interface(obj,'org.bluez.Mock')
        press('Bluetooth');expect('org.bluez unavailable')
        old,bt=bluez();expect('No Bluetooth adapter')
        bt.AddAdapter('hci0','Test adapter');expect('Test adapter')
        addr='02:00:00:00:00:01';bt.AddDevice('hci0',addr,'Fixture device')
        expect('Pair')
        # Bus knows which unique connection belongs to the test process; a
        # different client may not cancel another device's confirmation.
        bus=dbus.SystemBus();daemon=dbus.Interface(bus.get_object('org.freedesktop.DBus','/org/freedesktop/DBus'),'org.freedesktop.DBus')
        owner=next(n for n in daemon.ListNames() if n.startswith(':') and daemon.GetConnectionUnixProcessID(n)==child.pid)
        agent=dbus.Interface(bus.get_object(owner,'/org/aurora/Settings/Pairing'),'org.bluez.Agent1')
        with self.assertRaises(dbus.DBusException) as err: agent.Cancel()
        self.assertEqual(err.exception.get_dbus_name(),'org.freedesktop.DBus.Error.AccessDenied')
        press('Pair');press('Cancel');expect('Pair')
        # Activate the affirmative control *inside the modal dialog*, not
        # the device row that happens to have the same label.
        def confirm(title):
            end=time.monotonic()+6
            while time.monotonic()<end:
                for app in pyatspi.Registry.getDesktop(0):
                    dialog=pyatspi.findDescendant(app,lambda n:n.getRole() in (pyatspi.ROLE_DIALOG,pyatspi.ROLE_ALERT) and n.getState().contains(pyatspi.STATE_SHOWING))
                    if dialog:
                        b=pyatspi.findDescendant(dialog,lambda n:n.name==title and n.getRole()==pyatspi.ROLE_PUSH_BUTTON)
                        if b and b.queryAction().doAction(0):return
                time.sleep(.05)
            self.fail('missing confirmation action: '+title)
        # dbusmock's stock Pair skips Agent1. Make the mock BlueZ owner
        # request numeric confirmation on its *own connection* before it
        # updates the fake Device1. No pairing call reaches host hardware.
        dev='/org/bluez/hci0/dev_'+addr.replace(':','_')
        obj=bus.get_object('org.bluez',dev)
        control=dbus.Interface(obj,dbusmock.MOCK_IFACE)
        control.AddMethod('org.bluez.Device1','Pair','','',
            f"self.connection.call_blocking({str(owner)!r}, '/org/aurora/Settings/Pairing', "
            f"'org.bluez.Agent1','RequestConfirmation','ou',({dev!r},246801),timeout=10)\n"
            "self.UpdateProperties('org.bluez.Device1',{'Paired': dbus.Boolean(True)})")
        props=dbus.Interface(obj,'org.freedesktop.DBus.Properties')
        for answer in ('Reject','Confirm'):
            previous=expect('Pair');press('Pair');confirm('Pair')
            expect('Does Fixture device show the code 246801?');confirm(answer)
            if answer=='Reject':
                self.assertFalse(props.Get('org.bluez.Device1','Paired'))
                end=time.monotonic()+5
                while find('Pair')==previous and time.monotonic()<end:time.sleep(.05)
                self.assertNotEqual(expect('Pair'),previous)
        press('Trust device');press('Cancel');expect('Trust device')
        press('Trust device');confirm('Trust device');expect('Stop trusting device')
        # Verify the action reached Device1, then publish the property transition
        # (some dbusmock releases only emit the signal in Connect()).
        press('Connect');prop_iface='org.bluez.Device1'
        end=time.monotonic()+5
        while not control.GetMethodCalls('Connect') and time.monotonic()<end:time.sleep(.05)
        self.assertTrue(control.GetMethodCalls('Connect'));control.UpdateProperties(prop_iface,{'Connected':dbus.Boolean(True)})
        press('Disconnect')
        end=time.monotonic()+5
        while not control.GetMethodCalls('Disconnect') and time.monotonic()<end:time.sleep(.05)
        self.assertTrue(control.GetMethodCalls('Disconnect'))
        old.terminate();old.wait(timeout=4);expect('org.bluez unavailable')
        bluez();expect('No Bluetooth adapter')
        # Same fake devices and states used by the GTK3 system-pages oracle.
        press('Network');expect('org.freedesktop.NetworkManager unavailable')
        proc,obj=self.spawn_server_template('networkmanager',{},stdout=subprocess.DEVNULL)
        self.addCleanup(proc.wait,4);self.addCleanup(proc.terminate)
        nm=dbus.Interface(obj,dbusmock.MOCK_IFACE);expect('No wired or Wi-Fi adapter')
        nm.AddEthernetDevice('dev1','eth0',100);expect('Wired · Active')
        proc.terminate();proc.wait(timeout=4);expect('org.freedesktop.NetworkManager unavailable')
        press('Power');expect('org.freedesktop.UPower unavailable')
        proc,obj=self.spawn_server_template('upower',{'OnBattery':dbus.Boolean(True)},stdout=subprocess.DEVNULL)
        self.addCleanup(proc.wait,4);self.addCleanup(proc.terminate)
        power='org.freedesktop.UPower'
        # Check the fixture has actually exported the typed provider property.
        on_battery=dbus.Interface(obj,dbus.PROPERTIES_IFACE).Get(power,'OnBattery')
        self.assertIsInstance(on_battery,dbus.Boolean);self.assertTrue(on_battery);expect('On battery')
        dbus.Interface(obj,dbusmock.MOCK_IFACE).UpdateProperties(power,{'OnBattery':dbus.Boolean(False)})
        expect('External power')

if __name__=='__main__':unittest.main()
