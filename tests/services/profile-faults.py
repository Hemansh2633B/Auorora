"""Filesystem transaction tests without a D-Bus/GTK dependency. The schema is tested separately."""
import fcntl
import os
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch

module = runpy.run_path(str(Path(__file__).resolve().parents[2]/'services/settings/aurora-configd'))


class Faults(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(); self.addCleanup(tmp.cleanup)
        self.store = module['Store'](Path(tmp.name), None)
        self.store.valid = lambda data: True  # isolate filesystem and post-migration byte accounting
        self.old = b'max_windows=12\n'
        self.store.path.write_bytes(self.old)
        self.rev = self.store.revision(self.old)

    def test_write_failure(self):
        replace = os.replace
        def fail(src, dst):
            if dst == self.store.path:
                raise OSError('injected rename failure')
            replace(src, dst)
        for target, effects in [('os.replace', fail), ('os.fsync', OSError('injected sync failure'))]:
            with self.subTest(target=target), patch(target, side_effect=effects), self.assertRaises(OSError):
                self.store.transaction('Reset', (self.rev,))
            self.assertEqual(self.store.path.read_bytes(), self.old)
            self.assertFalse(list(self.store.directory.glob('.aurora-*')))

    def test_migration_limit(self):
        with self.assertRaises(ValueError):
            self.store.transaction('Apply', (self.rev, '#' * module['LIMIT']))
        self.assertEqual(self.store.path.read_bytes(), self.old)

    def test_independent_writer(self):
        lock=self.store.directory/'.profile.lock';lock.touch(mode=0o600)
        with lock.open('r+b') as held:
            fcntl.flock(held,fcntl.LOCK_EX)
            with self.assertRaisesRegex(ValueError,'busy'):
                self.store.transaction('Reset',(self.rev,))
            self.assertEqual(self.store.load(),self.old)
        self.store.transaction('Reset',(self.rev,))
        with self.assertRaisesRegex(ValueError,'changed'):
            self.store.transaction('Reset',(self.rev,))

    def test_untrusted_file(self):
        self.store.path.chmod(0o666)
        with self.assertRaises(ValueError): self.store.load()
        self.store.path.unlink(); os.mkfifo(self.store.path, 0o600)
        with self.assertRaises(ValueError): self.store.load()
        self.store.path.unlink(); self.store.path.symlink_to('/dev/null')
        with self.assertRaises(OSError): self.store.load()


if __name__ == '__main__': unittest.main()
