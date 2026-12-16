"""Anonymous worker channel and fake providers on a fresh private bus. No device access."""

import os
import socket
import subprocess
import sys
import time
import tempfile
from pathlib import Path
from contextlib import ExitStack
from gi.repository import Gio, GLib

assert os.environ["DBUS_SYSTEM_BUS_ADDRESS"] == os.environ["DBUS_SESSION_BUS_ADDRESS"]
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
ctx = GLib.MainContext.default()
level = 1
stall = False
release_during_write = False
late = []
writes = []
notices = []
media_calls = []


def wait(pred, timeout=6):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        while ctx.iteration(False):
            pass
        if pred():
            return
        time.sleep(0.005)
    raise AssertionError("hotkey worker timed out")


def registration(stack, path, xml, handler, properties=None, connection=bus):
    properties = properties or {}
    xml = xml.replace(
        "</interface>",
        "".join(
            f'<property name="{name}" type="{value.get_type_string()}" access="read"/>'
            for name, value in properties.items()
        )
        + "</interface>",
    )
    info = Gio.DBusNodeInfo.new_for_xml("<node>" + xml + "</node>")
    token = connection.register_object(
        path, info.interfaces[0], handler, lambda c, s, p, i, k: properties[k], None
    )
    stack.callback(connection.unregister_object, token)


def own(name, connection=bus):
    # Synchronous RequestName makes the test's ownership boundary explicit.
    assert daemon("RequestName", "(su)", (name, 4), connection).unpack() == (1,)


def daemon(method, sig, args, connection=bus):
    return connection.call_sync(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        method,
        GLib.Variant(sig, args),
        None,
        Gio.DBusCallFlags.NONE,
        1000,
        None,
    )


def keyboard(conn, sender, path, iface, method, args, inv):
    global level
    if stall:
        late.append(inv)  # retain without fulfilling: exercise worker timeout
        return
    if method == "SetBrightness":
        (target,) = args.unpack()
        writes.append(target)
        if release_during_write:
            daemon("ReleaseName", "(s)", (up,))
        # Simulate a provider that clamps requests; OSD must use readback.
        level = min(2, target)
        inv.return_value(GLib.Variant("()", ()))
    else:
        inv.return_value(
            GLib.Variant("(i)", (4 if method == "GetMaxBrightness" else level,))
        )


def notify(conn, sender, path, iface, method, args, inv):
    notices.append(args.unpack())
    inv.return_value(GLib.Variant("(u)", (73,)))


def interface(name, methods):
    return (
        '<interface name="'
        + name
        + '">'
        + "".join(
            '<method name="'
            + method
            + '">'
            + "".join('<arg type="' + t + '" direction="in"/>' for t in ins)
            + "".join('<arg type="' + t + '" direction="out"/>' for t in outs)
            + "</method>"
            for method, ins, outs in methods
        )
        + "</interface>"
    )


with ExitStack() as stack:
    kb = "org.freedesktop.UPower.KbdBacklight"
    up = "org.freedesktop.UPower"
    ni = "org.freedesktop.Notifications"
    registration(
        stack,
        "/org/freedesktop/UPower/KbdBacklight",
        interface(
            kb,
            [
                ("GetBrightness", [], ["i"]),
                ("GetMaxBrightness", [], ["i"]),
                ("SetBrightness", ["i"], []),
            ],
        ),
        keyboard,
    )
    registration(
        stack,
        "/org/freedesktop/Notifications",
        interface(
            ni, [("Notify", ["s", "u", "s", "s", "s", "as", "a{sv}", "i"], ["u"])]
        ),
        notify,
    )
    own(up)
    own(ni)
    player = "org.mpris.MediaPlayer2.Player"
    mp = "/org/mpris/MediaPlayer2"

    def play(conn, sender, path, iface, method, args, inv):
        media_calls.append(method)
        inv.return_value(GLib.Variant("()", ()))

    registration(
        stack,
        mp,
        interface(player, [("PlayPause", [], [])]),
        play,
        {
            "PlaybackStatus": GLib.Variant("s", "Playing"),
            "CanControl": GLib.Variant("b", True),
            "CanPause": GLib.Variant("b", True),
        },
    )
    # Sort by playing/capability before bus name; target the selected unique owner.
    idle = Gio.DBusConnection.new_for_address_sync(
        os.environ["DBUS_SESSION_BUS_ADDRESS"],
        Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT
        | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
        None,
        None,
    )
    stack.callback(idle.close_sync, None)
    idle_calls = []

    def idle_play(conn, sender, path, iface, method, args, inv):
        idle_calls.append(method)
        inv.return_value(GLib.Variant("()", ()))

    registration(
        stack,
        mp,
        interface(player, [("PlayPause", [], [])]),
        idle_play,
        {
            "PlaybackStatus": GLib.Variant("s", "Paused"),
            "CanControl": GLib.Variant("b", True),
            "CanPlay": GLib.Variant("b", True),
        },
        idle,
    )
    own("org.mpris.MediaPlayer2.aaa", idle)
    own("org.mpris.MediaPlayer2.fixture")
    root = Path(stack.enter_context(tempfile.TemporaryDirectory()))
    dev = root / "panel0"
    dev.mkdir()
    (dev / "actual_brightness").write_text("50")
    (dev / "max_brightness").write_text("100")
    login = "org.freedesktop.login1"
    manager = login + ".Manager"
    session = login + ".Session"
    lp = "/org/freedesktop/login1"
    path = lp + "/session/_1"
    requests = []

    def screen(conn, sender, p, i, m, args, inv):
        if m == "GetSessionByPID":
            inv.return_value(GLib.Variant("(o)", (path,)))
            return
        sub, device, target = args.unpack()
        requests.append((sub, device, target))
        if target == 55:
            (dev / "actual_brightness").write_text("54")
            inv.return_value(GLib.Variant("()", ()))
        else:
            inv.return_dbus_error(
                "org.freedesktop.DBus.Error.AccessDenied", "fixture denial"
            )

    registration(
        stack, lp, interface(manager, [("GetSessionByPID", ["u"], ["o"])]), screen
    )
    registration(
        stack,
        path,
        interface(session, [("SetBrightness", ["s", "s", "u"], [])]),
        screen,
        {"Active": GLib.Variant("b", True), "Remote": GLib.Variant("b", False)},
    )
    own(login)
    test = subprocess.Popen(
        [
            "cargo",
            "test",
            "--locked",
            "-p",
            "aurora-system-services",
            "--lib",
            "mock_login1_backlight",
            "--",
            "--ignored",
        ],
        env=dict(os.environ, AURORA_BACKLIGHT_FIXTURE=str(root)),
    )
    stack.callback(test.terminate)
    wait(lambda: test.poll() is not None, 90)
    assert test.returncode == 0 and requests == [
        ("backlight", "panel0", 55),
        ("backlight", "panel0", 49),
    ]
    local, remote = socket.socketpair()
    stack.callback(local.close)
    child = subprocess.Popen([sys.argv[1]], stdin=remote)
    remote.close()
    stack.callback(child.wait, 3)
    stack.callback(child.terminate)
    local.setblocking(False)

    def key(action):
        local.sendall((action + "\neDP-1").encode().ljust(96, b"\0"))

        def ack():
            assert child.poll() is None
            try:
                return local.recv(1) == b"\x01"
            except BlockingIOError:
                return False

        wait(ack)

    key("keyboard_light_up")
    key("keyboard_light_up")
    assert writes == [2, 3] and notices[-1][4] == "50% (2/4)" and notices[-1][1] == 73
    assert notices[-1][6]["x-aurora-output"] == "eDP-1"
    daemon("ReleaseName", "(s)", (up,))
    key("keyboard_light_down")
    assert notices[-1][4] == "NOT AVAILABLE" and writes == [2, 3]
    own(up)
    key("keyboard_light_toggle")
    assert writes[-1] == 0 and notices[-1][4] == "0% (0/4)"
    stall = True
    key("keyboard_light_up")
    assert notices[-1][4] == "NOT AVAILABLE" and writes[-1] == 0
    stall = False
    late.pop().return_dbus_error("org.freedesktop.DBus.Error.Failed", "late reply")
    key("keyboard_light_up")
    assert notices[-1][4] == "25% (1/4)"
    key("media_play")
    assert media_calls == ["PlayPause"] and not idle_calls
    daemon("ReleaseName", "(s)", ("org.mpris.MediaPlayer2.fixture",))
    key("media_play")
    assert idle_calls == ["PlayPause"]
    own("org.mpris.MediaPlayer2.fixture")
    key("media_play")
    assert media_calls == ["PlayPause", "PlayPause"] and idle_calls == ["PlayPause"]
    key("media_next")
    assert notices[-1][4] == "NOT AVAILABLE"
    # The old connection and object remain alive but lose the well-known name
    # during Set. Its delayed readback must not be reported for the new owner.
    release_during_write = True
    prior = len(writes)
    key("keyboard_light_up")
    assert len(writes) == prior+1 and notices[-1][4] == "NOT AVAILABLE"
    daemon("ReleaseName", "(s)", (ni,))
    registration(stack, "/org/freedesktop/Notifications", interface(
        ni, [("Notify", ["s", "u", "s", "s", "s", "as", "a{sv}", "i"], ["u"])]), notify, connection=idle)
    own(ni, idle)
    key("pad_on")
    assert notices[-1][1] == 0 and notices[-1][4] == "Enabled"
    key("pad_off")
    assert notices[-1][1] == 73 and notices[-1][4] == "Disabled"

print(
    "Confirmed backlight clamp/readback, absent/reacquired owner, OSD replacement and MPRIS dispatch"
)
