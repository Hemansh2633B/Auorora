#!/usr/bin/env bash
# Prepare immutable sources from HEAD; rpmbuild uses no network.
set -euo pipefail
cd "$(dirname "$0")/.."
git diff --quiet && git diff --cached --quiet || { echo 'Commit tracked changes before building' >&2; exit 1; }
out=${AURORA_RPM_DIR:-$(mktemp -d)}; mkdir -p "$out"; out=$(realpath "$out"); mkdir -p "$out"/{SOURCES,SPECS,BUILD,BUILDROOT,RPMS,SRPMS}
work=$(mktemp -d); trap 'rm -rf -- "$work"' EXIT
stamp=$(git log -1 --format=%ct); export SOURCE_DATE_EPOCH=$stamp
version=$(python3 scripts/release-version.py)
git archive --prefix="aurora-$version/" HEAD | gzip -n > "$out/SOURCES/aurora-$version.tar.gz"
cargo vendor --locked --versioned-dirs "$work/vendor" >/dev/null
tar -C "$work" --sort=name --mtime="@$stamp" --owner=0 --group=0 --numeric-owner -cf - vendor | gzip -n > "$out/SOURCES/aurora-vendor.tar.gz"
cp packaging/fedora/aurora.spec "$out/SPECS/"
export AURORA_BUILD_REVISION=$(git rev-parse HEAD)
rpmbuild -ba --define "aurora_revision $AURORA_BUILD_REVISION" --define "_topdir $out" "$@" "$out/SPECS/aurora.spec"
echo "Packages: $out/RPMS"
