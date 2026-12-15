"""A real host FUSE grant. Never substitute frontend name ownership for this check."""

import os, tempfile
from pathlib import Path
from gi.repository import Gio, GLib

assert Path("/dev/fuse").is_char_device(), "dedicated VM must expose FUSE"
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
name = "org.freedesktop.portal.Documents"
path = "/org/freedesktop/portal/documents"


def call(method, args=None):
    return bus.call_sync(
        name, path, name, method, args, None, Gio.DBusCallFlags.NONE, 5000, None
    ).unpack()


root = Path(os.fsdecode(bytes(call("GetMountPoint")[0]).rstrip(b"\0")))
assert root.is_mount(), root
with tempfile.TemporaryDirectory() as tmp:
    file = Path(tmp) / "grant.txt"
    file.write_bytes(b"Aurora synthetic grant")
    fd = os.open(file, os.O_PATH | os.O_CLOEXEC)
    fds = Gio.UnixFDList.new()
    try:
        idx = fds.append(fd)
    finally:
        os.close(fd)
    result, _ = bus.call_with_unix_fd_list_sync(
        name,
        path,
        name,
        "Add",
        GLib.Variant("(hbb)", (idx, False, False)),
        None,
        Gio.DBusCallFlags.NONE,
        5000,
        fds,
        None,
    )
    (doc,) = result.unpack()
    app = "org.aurora.GrantFixture"
    try:
        call("GrantPermissions", GLib.Variant("(ssas)", (doc, app, ["read"])))
        assert "read" in call("Info", GLib.Variant("(s)", (doc,)))[1][app]
        # The host-wide export is not evidence of the app's read grant.
        view = root / "by-app" / app / doc / file.name
        assert view.read_bytes() == file.read_bytes()
        assert (root / doc / file.name).read_bytes() == file.read_bytes()
        call("RevokePermissions", GLib.Variant("(ssas)", (doc, app, ["read"])))
        assert "read" not in call("Info", GLib.Variant("(s)", (doc,)))[1].get(app, [])
        assert not view.exists(), "revoked app still sees exported file"
    finally:
        call("Delete", GLib.Variant("(s)", (doc,)))
    assert not (root / doc / file.name).exists()
print("Mounted document export, read grant, revoke and delete passed")
