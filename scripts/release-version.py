#!/usr/bin/env python3
"""Print the release version only if all workspace and RPM inputs agree."""
import argparse
from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parent.parent


def load(path):
    with path.open('rb') as f:
        return tomllib.load(f)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--rpm', action='store_true')
    args = cli.parse_args()
    workspace = load(ROOT / 'Cargo.toml')['workspace']
    version = workspace['package']['version']
    if not re.fullmatch(r'\d+\.\d+\.\d+(?:-(?:dev|rc)\.\d+)?', version):
        cli.error('expected X.Y.Z, X.Y.Z-dev.N or X.Y.Z-rc.N')
    rpm = version.replace('-', '~')
    locked = load(ROOT / 'Cargo.lock')['package']
    for member in workspace['members']:
        package = load(ROOT / member / 'Cargo.toml')['package']
        if package['version'] != {'workspace': True} or not any(
            p['name'] == package['name'] and p['version'] == version and 'source' not in p for p in locked
        ):
            cli.error(f'{member} does not inherit and lock {version}')
    spec = (ROOT / 'packaging/fedora/aurora.spec').read_text()
    for prefix, expected in [('%global upstream', version), ('Version:', rpm)]:
        if re.findall(rf'^{prefix}[ \t]+(\S+)$', spec, re.M) != [expected]:
            cli.error(f'RPM {prefix} must match {expected}')
    print(rpm if args.rpm else version)


if __name__ == '__main__':
    main()
