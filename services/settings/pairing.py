"""Scoped BlueZ DisplayYesNo agent. Never ask to become the system default."""
from gi.repository import Gio, GLib, Gtk

PATH = '/org/aurora/Settings/Pairing'
IFACE = 'org.bluez.Agent1'
API = Gio.DBusNodeInfo.new_for_xml('''<node><interface name="org.bluez.Agent1">
<method name="Release"/><method name="Cancel"/>
<method name="RequestConfirmation"><arg type="o" direction="in"/><arg type="u" direction="in"/></method>
<method name="RequestAuthorization"><arg type="o" direction="in"/></method>
<method name="AuthorizeService"><arg type="o" direction="in"/><arg type="s" direction="in"/></method>
<method name="RequestPinCode"><arg type="o" direction="in"/><arg type="s" direction="out"/></method>
<method name="RequestPasskey"><arg type="o" direction="in"/><arg type="u" direction="out"/></method>
<method name="DisplayPinCode"><arg type="o" direction="in"/><arg type="s" direction="in"/></method>
<method name="DisplayPasskey"><arg type="o" direction="in"/><arg type="u" direction="in"/><arg type="q" direction="in"/></method>
</interface></node>''')


class Pairing:
    def __init__(self, provider):
        self.provider = provider
        self.ready = False
        self.target = None
        self.pending = None
        self.reg = provider.bus.register_object(PATH, API.interfaces[0], self.dispatch, None, None)
        provider.call('/org/bluez', 'org.bluez.AgentManager1', 'RegisterAgent',
                      GLib.Variant('(os)', (PATH, 'DisplayYesNo')), self.registered)

    def registered(self, value):
        self.ready = value is not None
        self.provider.schedule()

    def destroy(self):
        self.ready = False
        self.target = None
        self.answer(False)
        self.provider.bus.unregister_object(self.reg)

    def answer(self, ok):
        if self.pending:
            call, dialog, timer = self.pending
            self.pending = None
            GLib.source_remove(timer)
            dialog.destroy()
            if ok:
                call.return_value(None)
            else:
                call.return_dbus_error('org.bluez.Error.Rejected', 'Pairing not approved')
        return False

    def dispatch(self, bus, sender, path, iface, method, args, call):
        if sender != self.provider.owner:
            return call.return_dbus_error('org.freedesktop.DBus.Error.AccessDenied', 'BlueZ required')
        if method in ('Release', 'Cancel'):
            self.answer(False)
            if method == 'Release':
                self.ready = False
                self.target = None
            return call.return_value(None)
        params = args.unpack()
        if (not self.target or params[0] != self.target[0] or self.pending or
                method not in ('RequestConfirmation', 'RequestAuthorization', 'AuthorizeService')):
            return call.return_dbus_error('org.bluez.Error.Rejected', 'No matching interactive pairing')
        text = 'Authorize pairing with ' + self.target[1] + '?'
        if method == 'RequestConfirmation':
            text = f'Does {self.target[1]} show the code {params[1]:06d}?'
        elif method == 'AuthorizeService':
            text = f'Allow service {params[1][:48]} on {self.target[1]}?'
        dialog = Gtk.MessageDialog(transient_for=self.provider.box.get_toplevel(), modal=True,
                                   message_type=Gtk.MessageType.QUESTION, text=text)
        dialog.add_buttons('_Reject', Gtk.ResponseType.CANCEL, '_Confirm', Gtk.ResponseType.OK)
        dialog.set_default_response(Gtk.ResponseType.CANCEL)
        self.pending = (call, dialog, GLib.timeout_add_seconds(25, self.answer, False))
        dialog.connect('response', lambda _, response: self.answer(response == Gtk.ResponseType.OK))
        dialog.show()

    def button(self, path, alias):
        button = Gtk.Button(label='Pair')
        button.set_sensitive(self.ready and self.target is None)
        self.provider.body.add(button)
        def click(_):
            if not self.ready or self.target:
                return
            self.target = (path, alias)
            button.set_sensitive(False)
            def done(value):
                self.answer(False)
                self.target = None
                if value is not None:
                    self.provider.schedule()
                else:
                    button.set_sensitive(True)
            self.provider.call(path, 'org.bluez.Device1', 'Pair', None, done, True)
        button.connect('clicked', click)
