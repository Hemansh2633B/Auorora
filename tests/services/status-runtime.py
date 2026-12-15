"""Observe only the shell's real four-byte stream on a private mock system bus."""

import os
import socket
import subprocess
import time
import unittest
import dbus
import dbusmock


class Status(dbusmock.DBusTestCase):
    @classmethod
    def setUpClass(cls):
        cls.start_system_bus()

    @unittest.skipUnless(
        os.environ["TEST_STATUS_BIN"].endswith("/target/debug/aurora-status"),
        "native regression",
    )
    def test_missing_bus_is_an_unavailable_state(self):
        reader, writer = socket.socketpair()
        with reader, writer:
            proc = subprocess.Popen(
                [os.environ["TEST_STATUS_BIN"]],
                stdout=writer,
                env=dict(
                    os.environ,
                    DBUS_SYSTEM_BUS_ADDRESS="unix:path=/nonexistent/aurora-private-bus",
                    PULSE_SERVER="unix:/nonexistent/aurora-private-pulse",
                ),
            )
            try:
                writer.close()
                reader.settimeout(4)
                self.assertEqual(
                    reader.recv(4, socket.MSG_WAITALL), bytes([255, 255, 0, 255])
                )
                # Dispatch async system-bus failure, then hang up normally.
                time.sleep(0.5)
                self.assertIsNone(proc.poll())
                reader.close()
                self.assertEqual(proc.wait(4), 0)
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(4)

    def test_helper(self):
        reader, writer = socket.socketpair()
        self.addCleanup(reader.close)
        p = subprocess.Popen(
            [os.environ["TEST_STATUS_BIN"]],
            stdout=writer,
            env=dict(os.environ, PULSE_SERVER="unix:/nonexistent/aurora-private-pulse"),
        )
        writer.close()
        self.addCleanup(p.wait, 4)
        self.addCleanup(p.terminate)

        def wait(expected):
            end = time.monotonic() + 8
            while time.monotonic() < end:
                reader.settimeout(max(0.01, end - time.monotonic()))
                frame = reader.recv(4, socket.MSG_WAITALL)
                self.assertEqual(len(frame), 4)
                if frame[0] == expected:
                    self.assertEqual(frame[3], 255)
                    return
            self.fail("missing expected network transition")

        wait(255)
        for _ in range(2):
            service, obj = self.spawn_server_template(
                "networkmanager", {}, stdout=subprocess.DEVNULL
            )
            try:
                api = dbus.Interface(obj, dbusmock.MOCK_IFACE)
                api.SetGlobalConnectionState(dbus.UInt32(70))
                wait(70)
            finally:
                service.terminate()
                service.wait(timeout=4)
            wait(255)
        reader.close()
        self.assertEqual(p.wait(timeout=4), 0)


if __name__ == "__main__":
    unittest.main()
