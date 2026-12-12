"""Filesystem transaction tests without a D-Bus/GTK dependency. The schema is tested separately."""
import fcntl
import os
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch

module = runpy.run_path(str(Path(__file__).resolve().parents[2]/'tests/reference/aurora-configd-031.py'))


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

    def test_process_loss_before_replace(self):
        # Exit after staging and its file fsync; no Python finally/cleanup runs.
        pid=os.fork()
        if pid==0:
            rename=os.replace
            def interrupt(src,dst):
                if dst==self.store.path: os._exit(73)
                rename(src,dst)
            with patch('os.replace',side_effect=interrupt):
                self.store.transaction('Reset',(self.rev,))
            os._exit(1)
        self.assertEqual(os.waitstatus_to_exitcode(os.waitpid(pid,0)[1]),73)
        self.assertEqual(self.store.load(),self.old)
        self.assertEqual(self.store.path.with_suffix('.toml.bak').read_bytes(),self.old)
        self.store.transaction('Reset',(self.rev,))
        self.assertFalse((self.store.directory/'.aurora-profile.pending').exists())
        self.store.transaction('RestoreBackup',(self.store.revision(self.store.load()),))
        self.assertEqual(self.store.load(),self.old)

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
