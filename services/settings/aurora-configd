#!/usr/bin/python3
"""Serialized per-user TOML transactions; no device, power or process-control methods."""
from concurrent.futures import ThreadPoolExecutor
import fcntl
import hashlib
import os
from pathlib import Path
import stat
import subprocess
import tomllib


NAME = 'org.aurora.Settings1'
PATH = '/org/aurora/Settings1'
DEFAULT = b'schema_version = 1\n'
LIMIT = 65536
XML = '''<node><interface name="org.aurora.Settings1">
<method name="Read"><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="b" direction="out"/></method>
<method name="Apply"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="out"/></method>
<method name="RestoreBackup"><arg type="s" direction="in"/><arg type="s" direction="out"/></method>
<method name="Reset"><arg type="s" direction="in"/><arg type="s" direction="out"/></method>
<signal name="Changed"><arg type="s"/></signal></interface></node>'''


class Store:
    def __init__(self, directory, checker):
        self.directory = directory
        self.path = directory / 'config.toml'
        self.checker = checker

    def load(self, path=None):
        try:
            fd = os.open(self.path if path is None else path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
        except FileNotFoundError:
            return None
        with os.fdopen(fd, 'rb') as f:
            st = os.fstat(fd)
            if not stat.S_ISREG(st.st_mode) or st.st_uid != os.getuid() or st.st_mode & 0o022:
                raise ValueError('Profile must be an owned regular file without group/other write access')
            data = f.read(LIMIT + 1)
            if len(data) > LIMIT:
                raise ValueError('Oversized file: move it aside before editing')
            return data

    def valid(self, data):
        return subprocess.run([self.checker], input=data, timeout=3, stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL, check=False).returncode == 0

    @staticmethod
    def revision(data):
        return hashlib.sha256(data).hexdigest() if data is not None else 'absent'

    def write(self, path, data):
        self.directory.mkdir(mode=0o700, parents=True, exist_ok=True)
        # One reserved staging name under the profile lock. A killed writer
        # cannot leave an accumulating set of temporary files. Never follow it.
        tmp = self.directory / '.aurora-profile.pending'
        tmp.unlink(missing_ok=True)
        fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
        try:
            with os.fdopen(fd, 'wb') as f:
                f.write(data)
                f.flush()
                os.fsync(f.fileno())
            os.replace(tmp, path)
            d = os.open(self.directory, os.O_DIRECTORY | os.O_RDONLY)
            try:
                os.fsync(d)
            finally:
                os.close(d)
        finally:
            Path(tmp).unlink(missing_ok=True)

    def transaction(self, method, args):
        if method == 'Read':  # atomic rename permits lock-free reads, including first boot
            return self.checked_transaction(method, args)
        self.directory.mkdir(mode=0o700, parents=True, exist_ok=True)
        st = self.directory.lstat()
        if not stat.S_ISDIR(st.st_mode) or st.st_uid != os.getuid() or st.st_mode & 0o022:
            raise ValueError('Configuration directory is not privately controlled')
        # Separate logins may have different session buses but share this profile.
        # Never unlink the lock (that could allow locks on two different inodes).
        flags = os.O_RDWR | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CREAT
        fd = os.open(self.directory / '.profile.lock', flags, 0o600)
        try:
            st = os.fstat(fd)
            if not stat.S_ISREG(st.st_mode) or st.st_uid != os.getuid() or st.st_mode & 0o077:
                raise ValueError('Invalid profile lock')
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                raise ValueError('Profile busy in another session: reload before saving') from None
            return self.checked_transaction(method, args)
        finally:
            os.close(fd)

    def checked_transaction(self, method, args):
        old = self.load()
        rev = self.revision(old)
        if method == 'Read':
            ok = old is None or self.valid(old)
            return '(ssb)', (rev, (old if old is not None and ok else DEFAULT).decode(), ok)
        if rev != args[0]:
            raise ValueError('Configuration changed: reload before saving')
        if method == 'RestoreBackup':
            backup = self.load(self.directory / 'config.toml.bak')
            if backup is None or not self.valid(backup):
                raise ValueError('No valid profile backup to restore')
            if old != backup:
                if old is not None:
                    self.write(self.directory / 'config.toml.before-restore', old)
                self.write(self.path, backup)
            return '(s)', (self.revision(backup),)
        proposal = DEFAULT if method == 'Reset' else args[1].encode()
        if len(proposal) > LIMIT or not self.valid(proposal):
            raise ValueError('Configuration rejected by Aurora schema')
        if method != 'Reset' and old is not None and not self.valid(old):
            raise ValueError('Stored file is invalid: reset explicitly to recover')
        if 'schema_version' not in tomllib.loads(proposal.decode()):
            proposal = DEFAULT + proposal
            if len(proposal) > LIMIT or not self.valid(proposal):
                raise ValueError('Cannot migrate proposal')
        if old != proposal:
            if old is not None:
                self.write(self.directory / 'config.toml.bak', old)
            self.write(self.path, proposal)
        return '(s)', (self.revision(proposal),)


class Service:
    def __init__(self, bus, store):
        self.bus = bus
        self.store = store
        self.queue = ThreadPoolExecutor(max_workers=1)
        self.pending = 0
        bus.register_object(PATH, API.interfaces[0], self.call, None, None)

    def call(self, bus, sender, path, iface, method, params, call):
        if params.get_size() > LIMIT + 128 or self.pending >= 8:
            return call.return_dbus_error('org.freedesktop.DBus.Error.LimitsExceeded', 'Queue or payload limit')
        self.pending += 1
        future = self.queue.submit(self.store.transaction, method, params.unpack())

        def answer():
            self.pending -= 1
            try:
                fmt, values = future.result()
            except ValueError as e:
                call.return_dbus_error(NAME + '.Rejected', str(e))
            except (OSError, subprocess.SubprocessError):
                call.return_dbus_error(NAME + '.Unavailable', 'Could not safely read, validate or save configuration')
            else:
                call.return_value(GLib.Variant(fmt, values))
                if method != 'Read':
                    bus.emit_signal(None, PATH, NAME, 'Changed', GLib.Variant('(s)', values))
            return False
        future.add_done_callback(lambda _: GLib.idle_add(answer))


if __name__ == '__main__':
    from gi.repository import Gio, GLib
    API = Gio.DBusNodeInfo.new_for_xml(XML)
    os.umask(0o077)
    home = Path(os.environ.get('XDG_CONFIG_HOME') or Path.home() / '.config')
    if not home.is_absolute():
        raise SystemExit('Absolute XDG_CONFIG_HOME required')
    loop = GLib.MainLoop()
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    checker = Path(__file__).with_name('aurora-config-check')
    service = Service(bus, Store(home / 'aurora', checker))
    owner = Gio.bus_own_name_on_connection(bus, NAME, Gio.BusNameOwnerFlags.DO_NOT_QUEUE,
                                           None, lambda *_: loop.quit())
    loop.run()
