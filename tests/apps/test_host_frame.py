import unittest
from PIL import Image
from host_frame import canvas


class HostCoordinates(unittest.TestCase):
    def test_translated_second_panel(self):
        root = Image.new("RGB", (1400, 900))
        root.putpixel((40 + 643, 80 + 12), (20, 40, 60))
        frame = canvas(root, (40, 80, 1280, 800))
        self.assertEqual(frame.getpixel((643, 12)), (20, 40, 60))
        self.assertEqual(frame.getpixel((3, 12)), (0, 0, 0))

    def test_never_pad_offscreen_head(self):
        root = Image.new("RGB", (800, 600))
        with self.assertRaisesRegex(AssertionError, "not entirely visible"):
            canvas(root, (0, 0, 1280, 800))
