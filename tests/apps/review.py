"""Bounded synthetic-frame thumbnail for review via the GitHub checks API.
Full resolution images remain in the job artifact. No user desktop is captured.
"""

import base64, io, sys
from pathlib import Path
from PIL import Image

path = Path(sys.argv[1])
if not path.is_file():
    print("No capture reached for", path.stem)
    sys.exit(0)
im = Image.open(path).convert("RGB")
im.thumbnail((640, 400))
buf = io.BytesIO()
im.save(buf, format="JPEG", quality=60, optimize=True)
data = base64.b64encode(buf.getvalue()).decode()
n = (len(data) + 3499) // 3500
assert n <= 10, "review thumbnail too large"
for i in range(n):
    print(f"::notice title=Review-{path.stem}-{i+1}-{n}::{data[3500*i:3500*(i+1)]}")
