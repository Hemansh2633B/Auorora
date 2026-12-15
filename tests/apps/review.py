"""Publish a bounded preview of this capture; leave its original in the artifact."""

import base64
import io
import sys
from pathlib import Path

from PIL import Image

# Checks limits both per-step notices and total job annotations. Six images
# at seven chunks each leave room for metrics within the 50-annotation cap.
CHUNK = 3500
NOTICE_LIMIT = 7


def thumbnail(path):
    if path.stat().st_size > 64 * 1024 * 1024:
        raise ValueError("capture exceeds 64 MiB input limit")
    with Image.open(path, formats=["PNG"]) as image:
        # All six CI captures come from the same configured Xvfb screen.
        # A tiny placeholder or an accidental crop is not visual evidence.
        if image.size != (1280, 800):
            raise ValueError(f"unexpected capture dimensions {image.size}")
        original = image.convert("RGB")  # decode now, including truncated-file checks
    for width in (800, 640, 512, 400, 320):
        im = original.copy()
        im.thumbnail((width, width * 5 // 8), Image.Resampling.LANCZOS)
        for quality in (80, 65, 50, 35):
            buf = io.BytesIO()
            im.save(buf, format="JPEG", quality=quality, optimize=True)
            data = base64.b64encode(buf.getvalue()).decode("ascii")
            if len(data) <= CHUNK * NOTICE_LIMIT:
                return data
    raise ValueError("cannot fit a legible preview in the checks annotation budget")


def main(path):
    try:
        data = thumbnail(path)
    except (OSError, ValueError, Image.DecompressionBombError) as error:
        sys.exit(f"Visual review failed for {path}: {error}")
    chunks = [data[i : i + CHUNK] for i in range(0, len(data), CHUNK)]
    for i, chunk in enumerate(chunks, 1):
        print(f"::notice title=Review-{path.stem}-{i}-{len(chunks)}::{chunk}")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
