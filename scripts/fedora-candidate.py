#!/usr/bin/env python3
"""Identify exactly the Fedora RPMs being qualified; does not sign or install them."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys

BASE = 'aurora-desktop'
PACKAGES = {BASE, *(f'{BASE}-{part}' for part in (
    'suite', 'session', 'xwayland', 'portal', 'config', 'settings', 'notifications',
    'files', 'terminal', 'system-monitor'))}
ROOT = Path(__file__).resolve().parent.parent


def sha256(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def header(path):
    # Query only; never install or run any scripts from the artifact.
    fields = subprocess.check_output([
        'rpm', '-qp', '--qf', '%{NAME}\\t%{EPOCHNUM}:%{VERSION}-%{RELEASE}\\t%{ARCH}', path
    ], text=True).split('\t')
    if len(fields) != 3:
        raise ValueError('invalid RPM identity')
    return fields


def identify(directory, revision, lock_sha256, query=header):
    rows, versions = {}, set()
    for path in sorted(directory.glob('*.rpm')):
        if path.is_symlink() or not path.is_file():
            raise ValueError(f'not an ordinary RPM: {path.name}')
        name, evr, arch = query(path)
        if name not in PACKAGES or name in rows:
            raise ValueError(f'unexpected or repeated package: {name}')
        versions.add(evr)
        rows[name] = {'filename': path.name, 'nevra': f'{name}-{evr}.{arch}',
                      'size': path.stat().st_size, 'sha256': sha256(path)}
    missing = PACKAGES - rows.keys()
    if missing or len(versions) != 1:
        raise ValueError(f'incomplete or mixed build; missing: {sorted(missing)}')
    return {'schema': 1, 'revision': revision, 'cargo_lock_sha256': lock_sha256, 'packages': rows}


def main():
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument('mode', choices=['stage', 'verify'])
    arg.add_argument('directory', type=Path, help='new staging directory, or extracted artifact root')
    arg.add_argument('--rpms', type=Path, help='rpmbuild RPMS directory (stage only)')
    opts = arg.parse_args()
    stage = opts.directory
    manifest = stage / 'candidate.json'
    if (opts.mode == 'stage') != (opts.rpms is not None):
        arg.error('specify --rpms only when staging')
    rev = subprocess.check_output(['git', '-c', f'safe.directory={ROOT}', '-C', ROOT, 'rev-parse', 'HEAD'], text=True).strip()
    if opts.rpms:
        stage.mkdir()  # never mix with the contents of an earlier build
        for path in opts.rpms.glob('*/*.rpm'):
            if header(path)[0] in PACKAGES:
                if (stage / path.name).exists():
                    raise ValueError(f'duplicate filename: {path.name}')
                shutil.copyfile(path, stage / path.name)
    result = identify(stage, rev, sha256(ROOT / 'Cargo.lock'))
    if opts.mode == 'stage':
        manifest.write_text(json.dumps(result, indent=2, sort_keys=True) + '\n')
    elif result != json.loads(manifest.read_text()):
        raise ValueError('manifest differs from this checkout, lockfile or RPM payload')
    print(f'{len(PACKAGES)} RPMs for {rev}; manifest sha256={sha256(manifest)}')


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
