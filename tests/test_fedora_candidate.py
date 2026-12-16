import importlib.util
from pathlib import Path
import tempfile
import unittest

script = Path(__file__).resolve().parents[1] / 'scripts/fedora-candidate.py'
spec = importlib.util.spec_from_file_location('fedora_candidate', script)
candidate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(candidate)


class CandidateTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        for name in candidate.PACKAGES:
            (self.root / f'{name}.rpm').write_bytes(b'fixture')

    def identify(self, query=lambda p: (p.stem, '0:1-1', 'test')):
        return candidate.identify(self.root, 'revision', 'lock', query)

    def test_changed_bytes_are_visible_even_with_same_size_and_header(self):
        original = self.identify()
        (self.root / 'aurora-desktop.rpm').write_bytes(b'altered')
        self.assertNotEqual(original, self.identify())

    def test_mixed_build_and_incomplete_sets_fail(self):
        with self.assertRaises(ValueError):
            self.identify(lambda p: (p.stem, p.name, 'test'))
        (self.root / 'aurora-desktop.rpm').unlink()
        with self.assertRaises(ValueError):
            self.identify()
