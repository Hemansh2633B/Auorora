#!/usr/bin/env python3
"""Offline link lint for repository Markdown (not a general CommonMark renderer)."""

import html
from html.parser import HTMLParser
from pathlib import Path
import re
import subprocess
import sys
import unicodedata
from urllib.parse import unquote, urlsplit


class Resources(HTMLParser):
    def __init__(self):
        super().__init__()
        self.urls = []

    def handle_starttag(self, tag, attrs):
        key = {"a": "href", "img": "src"}.get(tag)
        if key and (url := dict(attrs).get(key)):
            self.urls.append(url)


def inline(text):
    """Walk balanced destinations; escaped delimiters and code spans aren't links."""
    i = 0
    while i < len(text):
        if text[i] == "\\":
            yield text[i : i + 2], None
            i += 2
        elif text[i] == "`":
            end = i + 1
            while text[end : end + 1] == "`":
                end += 1
            delim = text[i:end]
            match = re.search(r"(?<!`)" + delim + r"(?!`)", text[end:])
            stop = end + match.end() if match else end
            yield text[end : stop - len(delim)] if match else delim, None
            i = stop
        elif text.startswith("](", i):
            j = i + 2
            while text[j : j + 1] in (" ", "\t"):
                j += 1
            depth, angle, start = 0, text[j : j + 1] == "<", j
            if angle:
                j += 1
                start = j
            while j < len(text):
                ch = text[j]
                if ch == "\\":
                    j += 2
                    continue
                if (
                    angle
                    and ch == ">"
                    or not angle
                    and (ch.isspace() or ch == ")" and not depth)
                ):
                    break
                if not angle:
                    depth += (ch == "(") - (ch == ")")
                j += 1
            url = text[start:j]
            tail = re.match(
                r"""\s*(?:"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\([^()]*\))?\s*\)""",
                text[j + int(angle) :],
            )
            if tail:
                yield "", re.sub(r"\\([^\w\s])", r"\1", url)
                i = j + int(angle) + tail.end()
            else:
                yield "]", None
                i += 1
        else:
            yield text[i], None
            i += 1


def scan(path):
    ids, links = set(), []
    fence, previous = "", ""
    in_comment = False
    for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        marker = re.match(r"^ {0,3}(`{3,}|~{3,})(.*)$", line)
        if fence:
            if marker and marker[1].startswith(fence) and not marker[2].strip():
                fence = ""
            continue
        if marker:
            fence, previous = marker[1], ""
            continue
        # Comments often retain obsolete example paths. Ignore their contents,
        # but keep links before/after a comment on the same physical line.
        if in_comment:
            _, end, line = line.partition("-->")
            if not end:
                continue
            in_comment = False
        line = re.sub(r"<!--.*?-->", "", line)
        if "<!--" in line:
            line, _, _ = line.partition("<!--")
            in_comment = True
        if line.startswith(("    ", "\t")):
            previous = ""
            continue
        heading = re.match(r"^ {0,3}#{1,6}\s+(.*)", line)
        title = (
            re.sub(r"\s+#+\s*$", "", heading[1])
            if heading
            else previous
            if re.fullmatch(r" {0,3}(?:=+|-+)\s*", line)
            else ""
        )
        if title:
            label = "".join(t for t, _ in inline(title))
            label = re.sub(r"<[^>]+>", "", html.unescape(label)).lower()
            base = (
                "".join(
                    c
                    for c in label
                    if c.isalnum()
                    or unicodedata.category(c).startswith("M")
                    or c in " _-"
                )
                .strip()
                .replace(" ", "-")
            )
            anchor, count = base, 0
            while anchor in ids:
                count += 1
                anchor = f"{base}-{count}"
            ids.add(anchor)
        previous = line.strip() if not heading else ""
        # Reference definitions are destinations too (including image references).
        ref = re.match(r"^ {0,3}\[[^\]]+\]:\s*(?:<([^>]+)>|(\S+))", line)
        if ref:
            links.append((n, ref[1] or ref[2]))
            continue
        links.extend((n, url) for _, url in inline(line) if url)
        parser = Resources()
        parser.feed(re.sub(r"(`+).*?\1", "", line))
        links.extend((n, url) for url in parser.urls)
    return ids, links


def check(root, paths):
    scanned = {p.resolve(): scan(p) for p in paths}
    errors = []
    for p, (_, links) in scanned.items():
        for n, raw in links:
            try:
                u = urlsplit(html.unescape(raw))
            except ValueError as exc:
                errors.append(
                    f"{p.relative_to(root)}:{n}: malformed URL: {raw} ({exc})"
                )
                continue
            if u.scheme or u.netloc:
                continue
            name = unquote(u.path)
            target = (
                (
                    (root if name.startswith("/") else p.parent) / name.lstrip("/")
                ).resolve()
                if name
                else p
            )
            if not target.is_relative_to(root) or not target.exists():
                reason = "missing local target"
            elif (
                u.fragment
                and target in scanned
                and unquote(u.fragment) not in scanned[target][0]
            ):
                reason = "missing heading"
            else:
                continue
            errors.append(f"{p.relative_to(root)}:{n}: {reason}: {raw}")
    return errors


def main(root):
    names = (
        subprocess.check_output(["git", "ls-files", "-z", "--", "*.md"], cwd=root)
        .decode()
        .split("\0")
    )
    paths = [root / name for name in names if name]
    errors = check(root, paths)
    if errors:
        print(*errors, sep="\n", file=sys.stderr)
        return 1
    print(f"{len(paths)} Markdown files checked; all local links resolved")
    return 0


if __name__ == "__main__":
    sys.exit(main(Path(__file__).resolve().parents[1]))
