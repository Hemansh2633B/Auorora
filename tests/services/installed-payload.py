"""Audit installed first-party execution/activation paths, including extensionless scripts.

Run only in the disposable Fedora job, after installing the requested splits.
The harness and unrelated distribution packages are outside the runtime closure.
"""
from pathlib import Path
import os
import re
import shlex
import shutil
import subprocess
import sys

packages=sys.argv[1:]
if not packages: raise SystemExit('Pass explicit installed Aurora package names')
for pkg in packages:
    assert pkg=='aurora-desktop' or pkg.startswith('aurora-desktop-')
    deps=subprocess.check_output(['rpm','-qR',pkg],text=True)
    assert not re.search(r'python|pygobject|pyqt|libpython|pyo3',deps,re.I),(pkg,'interpreter dependency')
    for line in subprocess.check_output(['rpm','-ql',pkg],text=True).splitlines():
        p=Path(line)
        if not p.is_file() or p.is_relative_to('/usr/share/doc') or p.is_relative_to('/usr/share/licenses'):continue
        assert p.suffix not in ('.py','.pyc','.pyo','.pyz'),(pkg,p)
        with p.open('rb') as f: prefix=f.read(1024)
        if prefix.startswith(b'\x7fELF'):
            dynamic=subprocess.check_output(['readelf','-d',p],text=True)
            assert not re.search(r'NEEDED.*libpython',dynamic,re.I),p
        elif prefix.startswith(b'#!') or os.access(p,os.X_OK):
            text=p.read_text();assert not re.search(r'(?:^|[\s/])(?:python[.\d]*|pypy[\d]*)(?:\s|$)',text,re.M),p
        elif p.suffix in ('.desktop','.service'):
            for entry in p.read_text().splitlines():
                if entry.startswith('Exec='):
                    target=shlex.split(entry[5:])[0];exe=shutil.which(target)
                    assert exe and 'python' not in Path(exe).resolve().name,(p,target)
    print('Installed runtime payload checked:',pkg)
