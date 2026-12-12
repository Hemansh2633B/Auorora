#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."; umask 077
work=$(mktemp -d)
cleanup(){
  if mountpoint -q "$work/run/doc"; then fusermount3 -uz "$work/run/doc" || return 1; fi
  rm -rf --one-file-system -- "$work"
}
trap cleanup EXIT
export TEST_SETTINGS_BIN=$(realpath "${CARGO_TARGET_DIR:-target}/debug/aurora-settings")
export HOME=$work XDG_CONFIG_HOME=$work/config XDG_RUNTIME_DIR=$work/run XDG_STATE_HOME=$work/state XDG_DATA_HOME=$work/data
export GDK_BACKEND=x11 GSK_RENDERER=cairo GSETTINGS_BACKEND=memory GTK_A11Y=atspi PULSE_SERVER="unix:$work/no-pulse"
mkdir -p "$XDG_RUNTIME_DIR" "$XDG_DATA_HOME/dbus-1/services"
sed "s|^Exec=.*|Exec=$(dirname "$TEST_SETTINGS_BIN")/aurora-configd|" services/settings/*.service >"$XDG_DATA_HOME/dbus-1/services/org.aurora.Settings1.service"
# No portal dialogs are used here. Prevent GTK background portal discovery
# from activating a document FUSE mount inside these disposable device tests.
printf '[D-BUS Service]\nName=org.freedesktop.portal.Desktop\nExec=/usr/bin/false\n' >"$XDG_DATA_HOME/dbus-1/services/org.freedesktop.portal.Desktop.service"
status=0
timeout 90 xvfb-run -a dbus-run-session -- /usr/bin/python3 tests/services/gtk4-device-pages.py || status=1
timeout 60 xvfb-run -a dbus-run-session -- bash -c 'export DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS; exec /usr/bin/python3 tests/services/session-actions.py' || status=1
exit "$status"
