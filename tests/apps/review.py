"""Publish a bounded preview of this capture; leave its original in the artifact."""

import argparse
import base64
import io
import sys
from pathlib import Path

from PIL import Image

# Seven independent reviews share the 50-annotation job limit; leave
# eight slots for the measured summaries and runner diagnostics.
CHUNK = 3500
NOTICE_LIMIT = 6


def thumbnail(path):
    if path.stat().st_size > 64 * 1024 * 1024:
        raise ValueError("capture exceeds 64 MiB input limit")
    with Image.open(path, formats=["PNG"]) as image:
        # All CI captures come from the same configured Xvfb screen.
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


def main(path, supplemental=False, save_jpeg=False):
    try:
        data = thumbnail(path)
    except (OSError, ValueError, Image.DecompressionBombError) as error:
        sys.exit(f"::error title=Visual review rejected::{path.name}: {error}")
    if save_jpeg:
        # Never replace an earlier result or use it as a fallback. The source
        # PNG remains the only input, independently of the annotation budget.
        with path.with_suffix(".review.jpg").open("xb") as dest:
            dest.write(base64.b64decode(data, validate=True))
    chunks = [data[i : i + CHUNK] for i in range(0, len(data), CHUNK)]
    name = ("contrast-" if supplemental else "") + path.stem
    for i, chunk in enumerate(chunks, 1):
        print(f"::notice title=Review-{name}-{i}-{len(chunks)}::{chunk}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("path", type=Path)
    parser.add_argument(
        "--supplemental",
        action="store_true",
        help="label the independent contrast review",
    )
    parser.add_argument(
        "--save-jpeg",
        action="store_true",
        help="also retain the bounded review beside this source PNG",
    )
    args = parser.parse_args()
    main(args.path, args.supplemental, args.save_jpeg)
