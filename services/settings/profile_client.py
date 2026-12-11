"""Observe validated preferences from the sole profile writer without blocking GTK."""
import tomllib
from gi.repository import Gio, GLib

NAME = 'org.aurora.Settings1'
PATH = '/org/aurora/Settings1'


class Preferences:
    def __init__(self, callback):
        self.update = callback
        self.generation = 0
        self.owner = None
        self.watch = Gio.bus_watch_name(Gio.BusType.SESSION, NAME, Gio.BusNameWatcherFlags.AUTO_START,
                                        self.appear, self.gone)
        self.sub = None

    def appear(self, bus, _, owner):
        self.bus, self.owner = bus, owner
        self.sub = bus.signal_subscribe(owner, NAME, 'Changed', PATH, None, Gio.DBusSignalFlags.NONE,
                                        lambda *_: self.read(), None)
        self.read()

    def gone(self, *_):
        self.generation += 1
        self.owner = None
        if self.sub:
            self.bus.signal_unsubscribe(self.sub)
            self.sub = None
        self.update(None)

    def read(self):
        self.generation += 1
        gen = self.generation
        def received(bus, result):
            if self.generation != gen:
                return
            try:
                _, text, ok = bus.call_finish(result).unpack()
                self.update(tomllib.loads(text) if ok else None)
            except (GLib.Error, ValueError):
                self.update(None)
        self.bus.call(self.owner, PATH, NAME, 'Read', None, None, Gio.DBusCallFlags.NONE, 4000, None, received)
