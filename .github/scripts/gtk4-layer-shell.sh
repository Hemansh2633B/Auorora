#!/usr/bin/env bash
# CI build prerequisite, never invoked by a package or desktop session.
set -euo pipefail
if pkg-config --exists 'gtk4-layer-shell-0 >= 1'; then exit 0; fi
.github/scripts/ubuntu-apt.sh install -y --no-install-recommends meson ninja-build wayland-protocols
work=$(mktemp -d); trap 'rm -rf -- "$work"' EXIT
git clone --depth 1 --branch v1.3.0 https://github.com/wmww/gtk4-layer-shell "$work/source"
test "$(git -C "$work/source" rev-parse HEAD)" = 1c963c51514581c41b9bdae08cdf69171265cdda
meson setup "$work/build" "$work/source" --prefix=/usr -Dintrospection=false -Dvapi=false -Dexamples=false -Dtests=false
meson compile -C "$work/build"
sudo meson install -C "$work/build"
sudo ldconfig
