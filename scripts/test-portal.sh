#!/usr/bin/env bash
# Real xdg-desktop-portal frontend; no calls on the developer's session bus.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-} == --reference ]]; then
  export AURORA_PORTAL_TEST_BACKEND="$PWD/services/portal/aurora-portal"
  unset AURORA_PORTAL_TEST_DEADLINE
elif [[ $# == 0 ]]; then
  cargo build --locked -p aurora-portal --bin aurora-portal --example deadline
  bin=$(realpath "${CARGO_TARGET_DIR:-target}/debug")
  export AURORA_PORTAL_TEST_BACKEND=$bin/aurora-portal AURORA_PORTAL_TEST_DEADLINE=$bin/examples/deadline
else exit 2; fi
umask 077
work=$(mktemp -d)
cleanup(){
  # document-portal uses a private FUSE mount; wait for bus shutdown before rm.
  for doc in "$work/runtime/doc" "$work/restart-runtime/doc"; do
    if mountpoint -q "$doc"; then fusermount3 -uz "$doc" || :; fi
  done
  rm -rf --one-file-system -- "$work"
}
trap cleanup EXIT
export XDG_DATA_HOME=$work/data XDG_CONFIG_HOME=$work/config XDG_RUNTIME_DIR=$work/runtime HOME=$work/home
export XDG_CURRENT_DESKTOP=Aurora:X-Aurora GDK_BACKEND=x11 GSETTINGS_BACKEND=memory GTK_USE_PORTAL=0 GTK_MODULES=atk-bridge LC_ALL=C.UTF-8
export XDG_DESKTOP_PORTAL_DIR=$work/portals
unset WAYLAND_DISPLAY WAYLAND_SOCKET DBUS_SESSION_BUS_ADDRESS XAUTHORITY
mkdir -p "$XDG_RUNTIME_DIR" "$HOME" "$XDG_DATA_HOME/dbus-1/services" "$XDG_CONFIG_HOME/xdg-desktop-portal" "$XDG_DESKTOP_PORTAL_DIR"
cp services/portal/aurora-portals.conf "$XDG_DESKTOP_PORTAL_DIR/"
cp services/portal/aurora.portal "$XDG_DESKTOP_PORTAL_DIR/"
cp services/portal/aurora-portals.conf "$XDG_CONFIG_HOME/xdg-desktop-portal/"
if [[ ${1:-} == --reference ]]; then
  sed -i 's/org.freedesktop.impl.portal.AppChooser;//' "$XDG_DESKTOP_PORTAL_DIR/aurora.portal"
  sed -i '/AppChooser=/d' "$XDG_CONFIG_HOME/xdg-desktop-portal/aurora-portals.conf" "$XDG_DESKTOP_PORTAL_DIR/aurora-portals.conf"
fi
sed "s|^Exec=.*|Exec=$AURORA_PORTAL_TEST_BACKEND|" services/portal/*.service > "$XDG_DATA_HOME/dbus-1/services/org.freedesktop.impl.portal.desktop.aurora.service"
if [[ $# == 0 ]]; then
  # Register a disposable URI handler before the frontend snapshots GAppInfo.
  export AURORA_TEST_OPEN_URI=1
  apps=$XDG_DATA_HOME/applications
  mkdir -p "$apps"
  cat > "$work/record-uri" <<'HANDLER'
#!/bin/sh
printf '%s\n' "$1" >> "$HOME/received-uri"
HANDLER
  chmod 700 "$work/record-uri"
  printf '[Desktop Entry]\nType=Application\nName=Portal URI fixture\nExec="%s" %%u\nMimeType=x-scheme-handler/aurora-fixture;\n' "$work/record-uri" > "$apps/org.example.AuroraURI.desktop"
  printf '[MIME Cache]\nx-scheme-handler/aurora-fixture=org.example.AuroraURI.desktop;\n' > "$apps/mimeinfo.cache"
fi
timeout 75 xvfb-run -a dbus-run-session -- /usr/bin/python3 tests/services/portal-client.py
export XDG_RUNTIME_DIR=$work/restart-runtime
mkdir "$XDG_RUNTIME_DIR"
timeout 65 xvfb-run -a dbus-run-session -- /usr/bin/python3 tests/services/portal-restart.py
