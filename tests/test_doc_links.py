import runpy
import tempfile
import unittest
from pathlib import Path

check = runpy.run_path(
    str(Path(__file__).resolve().parents[1] / "scripts/check-doc-links.py")
)["check"]


class Links(unittest.TestCase):
    def test_paths_anchors_and_literals(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            a, b = root / "a.md", root / "b (1).md"
            b.write_text("# A heading\n# A heading\n# A heading-1\n")
            (root / "a(b).svg").touch()
            a.write_text("""[ok](<b (1).md#a-heading-1> "title") ![image](a(b).svg)
[bad](b%20(1).md#missing) [also bad](gone)
[definition]: <b (1).md#a-heading-1-1>
~~~sh
` a [bad](not-here)
~~~
`[bad](no)` [outside](https://example.com/never-fetch)
<img src="bad.svg">
""")
            errors = check(root, [a, b])
            self.assertEqual(len(errors), 3, errors)
            self.assertTrue(any("a.md:2: missing heading" in e for e in errors))
            self.assertTrue(
                any("a.md:2: missing local target: gone" in e for e in errors)
            )
            self.assertTrue(any("a.md:8: missing local target" in e for e in errors))

    def test_setext_fenced_and_comments(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            p = root / "index.md"
            p.write_text(
                "Café `test()`\n====\n[here](#caf%C3%A9-test)\n<!--\n[old](gone)\n--> ![missing](bad.png)\n````\n```\n[x](ignored)\n````\n"
            )
            self.assertEqual(
                check(root, [p]), ["index.md:6: missing local target: bad.png"]
            )

    def test_cli_reports_tracked_source_and_fails(self):
        import shutil
        import subprocess
        import sys

        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            tool = root / "scripts/check-doc-links.py"
            tool.parent.mkdir()
            shutil.copyfile(
                Path(__file__).resolve().parents[1] / "scripts/check-doc-links.py", tool
            )
            (root / "guide.md").write_text("[broken](missing.md)")
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            subprocess.run(["git", "add", "guide.md"], cwd=root, check=True)
            result = subprocess.run(
                [sys.executable, tool], capture_output=True, text=True
            )
            self.assertEqual(result.returncode, 1)
            self.assertIn("guide.md:1: missing local target: missing.md", result.stderr)
