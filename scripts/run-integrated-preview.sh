#!/usr/bin/env bash
# Start the bus *after* selecting disposable XDG paths: its activated services
# must not share the real login's document mount, config or clipboard history.
set -euo pipefail
(( EUID != 0 )) || { echo 'Run Aurora as a normal graphical-session user.' >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
parent=${XDG_RUNTIME_DIR:?A graphical user session is required}
[[ $parent == /* && -d $parent && ! -L $parent && $(stat -Lc '%u:%a' -- "$parent") == "$EUID:700" ]] || exit 1
umask 077
preview=$(mktemp -d -- "$parent/aurora-integrated.XXXXXXXX")
cleanup(){
  if mountpoint -q "$preview/runtime/doc"; then fusermount3 -uz "$preview/runtime/doc" || :; fi
  rm -rf --one-file-system -- "$preview"
}
trap cleanup EXIT
host=${WAYLAND_DISPLAY:-wayland-0}; [[ $host == /* ]] || host=$parent/$host
export WAYLAND_DISPLAY=$host XDG_RUNTIME_DIR=$preview/runtime XDG_CONFIG_HOME=$preview/config XDG_STATE_HOME=$preview/state XDG_DATA_HOME=$preview/data
unset WAYLAND_SOCKET
mkdir -p -- "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME/xdg-desktop-portal" "$XDG_STATE_HOME" "$XDG_DATA_HOME/dbus-1/services"
if [[ -x $here/run-nested-session.sh ]]; then
  nested=$here/run-nested-session.sh
  root=$(cd "$here/.." && pwd)
  (cd "$root" && cargo build --locked -p aurora-config-service -p aurora-display-editor -p aurora-clipboard -p aurora-portal -p aurora-system-services -p aurora-notifications -p aurora-settings -p aurora-files -p aurora-system-monitor)
  bin=${CARGO_TARGET_DIR:-$root/target}; [[ $bin == /* ]] || bin=$root/$bin
  cp "$bin/debug/aurora-configd" "$preview/"
  # Use D-Bus Exec quoting for paths with spaces. Fail closed on ambiguous metacharacters.
  case $preview in *'"'*|*'\'*|*$'\n'*) exit 1;; esac
  printf '[D-BUS Service]\nName=org.aurora.Settings1\nExec="%s/aurora-configd"\n' "$preview" > "$XDG_DATA_HOME/dbus-1/services/org.aurora.Settings1.service"
  cp "$root/services/portal/aurora-portals.conf" "$XDG_CONFIG_HOME/xdg-desktop-portal/"
  case $bin in *'"'*|*'\'*|*$'\n'*) exit 1;; esac
  printf '[D-BUS Service]\nName=org.freedesktop.impl.portal.desktop.aurora\nExec="%s/debug/aurora-portal"\n' "$bin" > "$XDG_DATA_HOME/dbus-1/services/org.freedesktop.impl.portal.desktop.aurora.service"
  mkdir -p "$XDG_DATA_HOME/applications" "$preview/bin"
  ln -s "$bin/debug/aurora-clipboard" "$preview/bin/aurora-clipboard"
  ln -s "$bin/debug/aurora-welcome" "$preview/bin/aurora-welcome"
  mkdir -p "$XDG_DATA_HOME/icons/hicolor/scalable/apps"
  cp "$root"/icons/hicolor/scalable/apps/*.svg "$XDG_DATA_HOME/icons/hicolor/scalable/apps/"
  cp "$root/services/settings/org.aurora.Welcome.desktop" "$XDG_DATA_HOME/applications/"
  ln -s "$bin/debug/aurora-settings" "$preview/bin/aurora-settings"
  # The nested checkout supervisor builds and registers Terminal for both preview modes.
  for app in files system-monitor; do
    ln -s "$bin/debug/aurora-$app" "$preview/bin/aurora-$app"
    cp "$root/crates/aurora-$app/"*.desktop "$XDG_DATA_HOME/applications/"
  done
  export PATH=$preview/bin:$PATH
  cp "$root/services/settings/aurora-settings.desktop" "$root/services/notifications/aurora-notifications.desktop" "$XDG_DATA_HOME/applications/"
  sed 's|^Exec=.*|Exec=aurora-clipboard|' "$root/services/settings/aurora-clipboard.desktop" > "$XDG_DATA_HOME/applications/aurora-clipboard.desktop"
  export XDG_DESKTOP_PORTAL_DIR=$root/services/portal
else
  nested=$here/aurora-nested-session
fi
# No --systemd: do not import a nested environment into the login user manager.
runner=
finish(){
  trap - EXIT TERM INT HUP
  if [[ -n $runner ]]; then kill -TERM "$runner" 2>/dev/null || :; wait "$runner" || :; fi
  cleanup
}
trap finish EXIT
trap 'exit 143' TERM; trap 'exit 130' INT; trap 'exit 129' HUP
# The nested supervisor creates the private session bus after Wayland is ready.
AURORA_ISOLATED_PREVIEW=1 "$nested" "$@" & runner=$!
rc=0; wait "$runner" || rc=$?; runner=; exit "$rc"
