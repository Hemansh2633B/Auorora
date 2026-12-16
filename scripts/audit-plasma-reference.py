"""Offline development audit. Read only Git objects; never execute upstream code."""

import argparse
from pathlib import Path, PurePosixPath
import re
import subprocess
from xml.etree import ElementTree as ET

REV = "01c1dbab35ac4c89d0235ef0420924f2c8b0f6ad"
DOCS = Path(__file__).resolve().parents[1] / "docs"


def audit(repo, settings):
    def git(*args):
        return subprocess.check_output(["git", "-C", repo, *args])

    if git("rev-parse", "HEAD").decode().strip() != REV:
        raise SystemExit(f"Expected Plasma Desktop v6.8.4 ({REV})")
    rows = dict(
        re.findall(
            r"^\| `([^`]+)` \| ([A-Z0-9 ]+) \|",
            (DOCS / "PLASMA_DESKTOP_REFERENCE.md").read_text(),
            re.M,
        )
    )
    ids = set(
        re.findall(
            r"^\| ([A-Z]\d+) \|", (DOCS / "PLASMA_FEATURE_PARITY.md").read_text(), re.M
        )
    )
    files = [
        PurePosixPath(p.decode())
        for p in git("ls-tree", "-rz", "--name-only", REV).split(b"\0")
        if p
    ]
    dirs = {str(parent) for f in files for parent in f.parents}
    for directory, contracts in rows.items():
        if directory not in dirs or set(contracts.split()) - ids:
            raise SystemExit(f"Stale path or contract: {directory}: {contracts}")

    # Cover every direct component, including metadata-only applets and modules
    # that do not declare a KConfig schema of their own.
    groups = {
        "applets",
        "containments",
        "layout-templates",
        "kcms",
        "runners",
        "toolboxes",
        "imports",
        "kded",
        "solid-device-automounter",
    }
    expected = {
        str(PurePosixPath(*f.parts[:2]))
        for f in files
        if len(f.parts) > 2 and f.parts[0] in groups
    }
    expected.update(
        str(PurePosixPath(*f.parts[:3]))
        for f in files
        if f.parts[:2] == ("desktoppackage", "contents") and len(f.parts) > 3
    )
    uncovered = sorted(
        d
        for d in expected
        if d not in rows and not any(k.startswith(d + "/") for k in rows)
    )
    if uncovered:
        raise SystemExit(f"Unmapped component directories: {uncovered}")
    count = schemas = 0
    for path in files:
        if path.parts[0] == "po" or path.suffix not in {".xml", ".kcfg"}:
            continue
        # Upstream ships intentionally malformed XKB parser fixtures. They
        # are regression inputs, not installed configuration schemas.
        if "tests" in path.parts or "autotests" in path.parts:
            continue
        xml = ET.fromstring(git("show", f"{REV}:{path}"))
        if xml.tag.split("}")[-1] != "kcfg":
            continue
        owner = next((rows[str(d)] for d in path.parents if str(d) in rows), None)
        if owner is None:
            raise SystemExit(f"Unmapped schema {path}")
        schemas += 1
        for entry in xml.findall(".//{*}entry"):
            key = entry.get("name") or entry.get("key")
            if not key:
                raise SystemExit(f"Unnamed schema entry: {path}")
            count += 1
            if settings:
                print(f"{path}\t{key}\t{owner}")
    print(
        f"{len(rows)} mapped source directories; {schemas} schemas, {count} configuration entries at {REV}"
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("--settings", action="store_true")
    args = parser.parse_args()
    audit(args.checkout, args.settings)
