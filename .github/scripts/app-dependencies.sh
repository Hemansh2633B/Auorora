#!/usr/bin/env bash
# The application runner only needs the Ubuntu archive. Do not depend on a
# third-party SDK package mirror (or the Qt/GTK3 cross-toolkit test stack).
set -euo pipefail
args=(-o Acquire::Retries=3)
if [[ -s /etc/apt/sources.list.d/ubuntu.sources ]]; then
  args+=(-o Dir::Etc::sourcelist=/etc/apt/sources.list.d/ubuntu.sources -o Dir::Etc::sourceparts=-)
fi
log=$(mktemp); trap 'rm -f "$log"' EXIT
apt_action() {
  if ! sudo apt-get "${args[@]}" "$@" >"$log" 2>&1; then
    tail -60 "$log"
    detail=$(tail -c 2500 "$log"); detail=${detail//'%'/'%25'}
    echo "::error::${detail//$'\n'/'%0A'}"; return 1
  fi
}
apt_action update
apt_action install --no-install-recommends -y \
  build-essential meson ninja-build pkg-config libclang-dev libvte-2.91-gtk4-dev libgtk-4-dev \
  libwayland-dev libxkbcommon-dev libegl-dev libgl-dev libx11-dev libx11-xcb-dev \
  libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxcb-xinput-dev \
  libxcb-randr0-dev libxcb-xkb-dev libxcb-cursor-dev libxkbcommon-x11-0 \
  libegl-mesa0 libgl1-mesa-dri mesa-utils xvfb xauth x11-utils xdotool wayland-protocols \
  xdg-desktop-portal at-spi2-core python3-pyatspi python3-pil dbus-daemon fonts-noto-cjk
