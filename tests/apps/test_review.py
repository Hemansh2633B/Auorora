import base64
import io
import tempfile
import unittest
from pathlib import Path

from PIL import Image
from review import CHUNK, NOTICE_LIMIT, thumbnail


class Review(unittest.TestCase):
    def test_noisy_frame_fits_and_original_survives(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "system-monitor.png"
            Image.effect_noise((1280, 800), 100).save(path)
            original = path.read_bytes()
            data = thumbnail(path)
            self.assertLessEqual(len(data), CHUNK * NOTICE_LIMIT)
            with Image.open(io.BytesIO(base64.b64decode(data))) as im:
                self.assertEqual(im.format, "JPEG")
                self.assertGreaterEqual(im.width, 320)
            self.assertEqual(path.read_bytes(), original)

    def test_no_substitute_for_missing_or_damaged_capture(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "files.png"
            with self.assertRaises(FileNotFoundError):
                thumbnail(path)
            Image.new("RGB", (32, 32)).save(path)
            with self.assertRaisesRegex(ValueError, "unexpected capture dimensions"):
                thumbnail(path)
            path.write_bytes(b"not a PNG")
            with self.assertRaises(OSError):
                thumbnail(path)


if __name__ == "__main__":
    unittest.main()
