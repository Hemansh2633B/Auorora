"""Nonblocking system bus views. All operations target the owner that supplied the row."""
import os
from gi.repository import Gio, GLib, Gtk
from pairing import Pairing

PROPS = 'org.freedesktop.DBus.Properties'
OM = 'org.freedesktop.DBus.ObjectManager'
NM = 'org.freedesktop.NetworkManager'
NMROOT = '/org/freedesktop/NetworkManager'
UP = 'org.freedesktop.UPower'
UPROOT = '/org/freedesktop/UPower'
BLUE = 'org.bluez'
LOGIN = 'org.freedesktop.login1'


class Provider:
    def __init__(self, box, name, snapshot, draw):
        self.box, self.name, self.snapshot, self.draw = box, name, snapshot, draw
        self.bus = self.owner = None
        self.subs = []
        self.cancel = None
        self.closed = False
        self.generation = 0
        self.pending = self.again = False
        self.wake = 0
        self.body = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        box.add(self.body)
        self.note = Gtk.Label(label='Connecting…', wrap=True, xalign=0)
        box.add(self.note)
        self.watch = Gio.bus_watch_name(Gio.BusType.SYSTEM, name, Gio.BusNameWatcherFlags.NONE,
                                        self.appear, self.vanish)

    def clear(self):
        for c in self.body.get_children():
            c.destroy()

    def close(self):
        if self.closed: return
        self.closed = True
        Gio.bus_unwatch_name(self.watch)
        self.vanish()

    def vanish(self, *_):
        self.generation += 1
        if self.cancel:
            self.cancel.cancel()
            self.cancel = None
        if self.wake:
            GLib.source_remove(self.wake)
            self.wake = 0
        if getattr(self, "agent", None):
            self.agent.destroy()
            self.agent = None
        if getattr(self, "inhibitor", None) is not None:
            os.close(self.inhibitor)
        self.inhibitor = None
        self.inhibit_pending = False
        self.owner = None
        for sub in self.subs:
            self.bus.signal_unsubscribe(sub)
        self.subs.clear()
        self.pending = self.again = False
        self.clear()
        self.note.set_text(self.name + ' unavailable')

    def appear(self, bus, _, owner):
        if self.closed: return
        self.vanish()
        self.cancel = Gio.Cancellable()
        self.bus, self.owner = bus, owner
        if self.name == BLUE:
            self.agent = Pairing(self)
        self.note.set_text('Loading…')
        for interface in (PROPS, OM):
            self.subs.append(bus.signal_subscribe(owner, interface, None, None, None, Gio.DBusSignalFlags.NONE,
                                                  lambda *_: self.schedule(), None))
        self.schedule()

    def schedule(self):
        if self.pending:
            self.again = True
        elif not self.wake and self.owner:
            self.wake = GLib.timeout_add(180, self.refresh)

    def refresh(self):
        self.wake = 0
        if not self.owner:
            return False
        self.pending = True
        def done(value):
            self.pending = False
            self.clear()
            if value is not None:
                self.note.set_text('')
                try:
                    self.draw(self, value)
                except (ValueError, KeyError, TypeError, IndexError):
                    self.clear()
                    self.note.set_text('Invalid service response')
                self.body.show_all()
            if self.again:
                self.again = False
                self.schedule()
        self.snapshot(self, done)
        return False

    def call(self, path, iface, method, params, finish, interactive=False):
        generation = self.generation
        owner = self.owner
        if not owner:
            return
        def reply(bus, result):
            if generation != self.generation or owner != self.owner:
                return
            value = None
            try:
                answer = bus.call_finish(result)
                if answer.get_size() <= 2097152:
                    value = answer.unpack()
                else:
                    self.note.set_text('Service response exceeds limit')
            except GLib.Error as err:
                # Error name only, not provider messages containing user/device data.
                self.note.set_text(Gio.DBusError.get_remote_error(err) or 'Service unavailable or timed out')
            finish(value)
        flags = Gio.DBusCallFlags.NO_AUTO_START
        if interactive:
            flags |= Gio.DBusCallFlags.ALLOW_INTERACTIVE_AUTHORIZATION
        self.bus.call(owner, path, iface, method, params, None, flags, 30000 if interactive else 4000,
                      self.cancel, reply)

    def label(self, text):
        self.body.add(Gtk.Label(label=text, xalign=0, wrap=True, selectable=True))

    def action(self, title, path, iface, method, params=None, confirm=False, detail=None):
        button = Gtk.Button(label=title)
        owner = self.owner
        def click(_):
            if owner != self.owner or button.get_parent() != self.body:
                return
            if confirm:
                dialog = Gtk.MessageDialog(transient_for=self.box.get_toplevel(), modal=True,
                                           message_type=Gtk.MessageType.QUESTION, text=title + '?')
                if detail:
                    dialog.format_secondary_text(detail)
                dialog.add_buttons('_Cancel', Gtk.ResponseType.CANCEL, title, Gtk.ResponseType.OK)
                dialog.set_default_response(Gtk.ResponseType.CANCEL)
                answer = dialog.run()
                dialog.destroy()
                if answer != Gtk.ResponseType.OK or owner != self.owner or button.get_parent() != self.body:
                    return
            button.set_sensitive(False)
            def done(value):
                if value is not None:
                    self.schedule()
                else:
                    button.set_sensitive(True)
            self.call(path, iface, method, params, done, True)
        button.connect('clicked', click)
        self.body.add(button)

    def toggle(self, title, path, iface, prop, current):
        if type(current) is bool:
            self.action(title, path, PROPS, 'Set', GLib.Variant('(ssv)', (iface, prop, GLib.Variant('b', not current))))


def objects(path):
    return lambda p, done: p.call(path, OM, 'GetManagedObjects', None, done)


def bluetooth(p, value):
    objs, = value
    adapters = {path: item['org.bluez.Adapter1'] for path, item in objs.items() if 'org.bluez.Adapter1' in item}
    if not adapters:
        p.label('No Bluetooth adapter')
    for path, props in list(adapters.items())[:8]:
        iface = 'org.bluez.Adapter1'
        on = props.get('Powered')
        p.label(props.get('Alias', 'Bluetooth adapter')[:96] + (' · On' if on else ' · Off'))
        p.toggle('Turn off' if on else 'Turn on', path, iface, 'Powered', on)
        if on:
            p.action('Stop discovery' if props.get('Discovering') else 'Discover devices', path, iface,
                     'StopDiscovery' if props.get('Discovering') else 'StartDiscovery')
        for dev, item in list(objs.items())[:512]:
            d = item.get('org.bluez.Device1', {})
            if d.get('Adapter') != path:
                continue
            states = ['Paired' if d.get('Paired') else 'Not paired', 'Connected' if d.get('Connected') else 'Disconnected']
            if d.get('Trusted'): states.append('Trusted')
            p.label(' · '.join([d.get('Alias', 'Device')[:96], *states]))
            if not d.get('Paired'):
                p.agent.button(dev, d.get('Alias', 'Device')[:96])
            else:
                p.action('Disconnect' if d.get('Connected') else 'Connect', dev, 'org.bluez.Device1',
                         'Disconnect' if d.get('Connected') else 'Connect')
                alias = d.get('Alias', 'Device')[:96]
                trusted = d.get('Trusted')
                if type(trusted) is bool:
                    p.action('Stop trusting device' if trusted else 'Trust device', dev, PROPS, 'Set',
                             GLib.Variant('(ssv)', ('org.bluez.Device1', 'Trusted', GLib.Variant('b', not trusted))),
                             True, alias)
                p.action('Forget device', path, iface, 'RemoveDevice', GLib.Variant('(o)', (dev,)), True, alias)


def network(p, value):
    objs, = value
    m = objs.get(NMROOT, {}).get(NM, {})
    state = {10: 'Asleep', 20: 'Disconnected', 30: 'Disconnecting', 40: 'Connecting',
             50: 'Local connection', 60: 'Site connection', 70: 'Connected'}.get(m.get('State'), 'Unknown')
    p.label(state)
    wireless = m.get('WirelessEnabled')
    p.toggle('Disable Wi-Fi' if wireless else 'Enable Wi-Fi', NMROOT, NM, 'WirelessEnabled', wireless)
    found = False
    for dev, item in list(objs.items())[:512]:
        d = item.get(NM + '.Device', {})
        kind = d.get('DeviceType')
        if kind not in (1, 2):
            continue
        found = True
        status = {10:'Unmanaged',20:'Unavailable',30:'Disconnected',100:'Active',110:'Disconnecting',120:'Failed'}.get(d.get('State'), 'Connecting' if d.get('State') in (40,50,60,70,80,90) else 'Unknown')
        p.label(('Wired' if kind == 1 else 'Wi-Fi') + ' · ' + status)
        if d.get('State') == 100:
            p.action('Disconnect', dev, NM + '.Device', 'Disconnect')
        elif kind == 1 and d.get('AvailableConnections'):
            p.action('Connect wired network', NMROOT, NM, 'ActivateConnection', GLib.Variant('(ooo)', ('/', dev, '/')))
        wifi = item.get(NM + '.Device.Wireless', {})
        if kind == 2 and wireless:
            p.action('Scan', dev, NM + '.Device.Wireless', 'RequestScan', GLib.Variant('(a{sv})', ({},)))
            for ap in wifi.get('AccessPoints', [])[:64]:
                props = objs.get(ap, {}).get(NM + '.AccessPoint', {})
                ssid = bytes(props.get('Ssid', []))[:32].decode('utf8', 'replace')
                caption = ''.join(c for c in ssid if c.isprintable()) or 'Hidden network'
                strength = props.get('Strength')
                if type(strength) is int and 0 <= strength <= 100:
                    caption += f' · {strength}%'
                if ap == wifi.get('ActiveAccessPoint'):
                    p.label(caption + ' · Connected')
                else:
                    # Let NM pick the applicable existing profile. Never request secrets.
                    p.action(caption, NMROOT, NM, 'ActivateConnection', GLib.Variant('(ooo)', ('/', dev, ap)))
    if not found:
        p.label('No wired or Wi-Fi adapter')


def power_snapshot(p, done):
    def root(value):
        if value is None:
            done(None)
        else:
            p.call(UPROOT + '/devices/DisplayDevice', PROPS, 'GetAll', GLib.Variant('(s)', (UP + '.Device',)),
                   lambda batt: done((value[0], batt[0])) if batt is not None else done(None))
    p.call(UPROOT, PROPS, 'GetAll', GLib.Variant('(s)', (UP,)), root)


def power(p, value):
    root, d = value
    if 'OnBattery' in root:
        p.label('On battery' if root['OnBattery'] else 'External power')
    if root.get('LidIsPresent') and 'LidIsClosed' in root:
        p.label('Lid closed' if root['LidIsClosed'] else 'Lid open')
    if not d.get('IsPresent'):
        return p.label('No battery reported')
    state = d.get('State')
    p.label({1: 'Charging', 2: 'Discharging', 3: 'Empty', 4: 'Fully charged'}.get(state, 'Status unknown'))
    percent = d.get('Percentage')
    if isinstance(percent, (float, int)) and 0 <= percent <= 100:
        p.label(f'{percent:.0f}%')
    seconds = d.get('TimeToFull' if state == 1 else 'TimeToEmpty')
    if state in (1, 2) and isinstance(seconds, int) and seconds > 0:
        p.label(f'Provider estimate: {seconds // 60} min')


def session_actions(p, _):
    button = Gtk.CheckButton(label='Inhibit idle sleep while Settings is open')
    button.set_active(p.inhibitor is not None)
    button.set_sensitive(not p.inhibit_pending)
    owner = p.owner
    def toggle(widget):
        if p.owner != owner or p.inhibit_pending:
            return
        if not widget.get_active():
            if p.inhibitor is not None:
                os.close(p.inhibitor)
                p.inhibitor = None
            return
        p.inhibit_pending = True
        widget.set_sensitive(False)
        def reply(bus, result):
            try:
                value, fds = bus.call_with_unix_fd_list_finish(result)
                if owner != p.owner:
                    return
                if p.inhibitor is None:
                    p.inhibitor = fds.get(value.unpack()[0])
            except GLib.Error:
                if owner != p.owner:
                    return
                p.note.set_text('Idle inhibition denied or unavailable')
                p.inhibit_pending = False
                p.clear()
                session_actions(p, ())
                p.body.show_all()
                return
            p.inhibit_pending = False
            p.schedule()
        p.bus.call_with_unix_fd_list(owner, '/org/freedesktop/login1', LOGIN+'.Manager', 'Inhibit',
            GLib.Variant('(ssss)', ('idle', 'Aurora Settings', 'User requested idle inhibition', 'block')),
            GLib.VariantType.new('(h)'), Gio.DBusCallFlags.ALLOW_INTERACTIVE_AUTHORIZATION, 10000, None, p.cancel, reply)
    button.connect('toggled', toggle)
    p.body.add(button)
    for label, method in [('Suspend', 'Suspend'), ('Restart', 'Reboot'), ('Shut down', 'PowerOff')]:
        p.action(label, '/org/freedesktop/login1', LOGIN + '.Manager', method, GLib.Variant('(b)', (True,)), True)


def attach(pages):
    return [Provider(pages['Network'], NM, objects('/org/freedesktop'), network),
            Provider(pages['Bluetooth'], BLUE, objects('/'), bluetooth),
            Provider(pages['Power'], UP, power_snapshot, power),
            Provider(pages['Power'], LOGIN, lambda p, done: done(()), session_actions)]
