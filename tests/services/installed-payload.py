"""Inspect the installed RPM closure, not the checkout or CI's own interpreter."""
from pathlib import Path
import os
import re
import shlex
import shutil
import subprocess as sp
import sys


def rpm(*args):
    return sp.check_output(['rpm', *args], text=True).splitlines()


def executable(path):
    p = Path(path).resolve(strict=True)
    with p.open('rb') as f:
        head = f.read(4096)
    assert os.access(p, os.X_OK), p
    assert not re.search(r'^(?:python|pypy|platform-python)', p.name, re.I), p
    if head.startswith(b'\x7fELF'):
        dynamic = sp.check_output(['readelf', '-d', p], text=True)
        assert not re.search(r'NEEDED.*libpython', dynamic, re.I), p
    else:
        line = head.splitlines()[0]
        assert line in (b'#!/usr/bin/env bash', b'#!/bin/bash', b'#!/usr/bin/bash', b'#!/bin/sh', b'#!/usr/bin/sh'), (p, line)
        assert not re.search(r'(?<![\w-])(?:python[\d.]*|pypy[\d.]*)(?![\w-])', p.read_text(), re.I), p


requested = set(sys.argv[1:])
installed = set(rpm('-qa', '--qf', '%{NAME}\\n'))
splits = {p for p in installed if p == 'aurora-desktop' or p.startswith('aurora-desktop-')}
assert requested and requested == splits, (requested, splits)
for pkg in sorted(splits):
    assert not any(re.search(r'python|pygobject|pyqt|pyo3', dep, re.I) for dep in rpm('-qR', pkg)), pkg
    for f in rpm('-ql', pkg):
        p = Path(f)
        if p.is_dir() or p.is_relative_to('/usr/share/doc') or p.is_relative_to('/usr/share/licenses'):
            continue
        assert p.is_file() and p.suffix not in ('.py', '.pyc', '.pyo', '.pyz'), (pkg, p)
        if os.access(p, os.X_OK):
            executable(p)
        elif p.suffix in ('.desktop', '.service', '.socket', '.timer'):
            for entry in p.read_text().splitlines():
                if re.match(r'^(?:Exec(?:Start|StartPre|StartPost|Stop|StopPost|Reload)?|TryExec)=', entry):
                    target = shlex.split(entry.split('=', 1)[1])[0]; exe = shutil.which(target)
                    assert exe, (p, target)
                    executable(exe)
    print('Verified installed runtime split:', pkg)
