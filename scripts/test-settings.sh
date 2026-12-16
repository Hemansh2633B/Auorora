#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."; umask 077
python3 tests/services/profile-faults.py
work=$(mktemp -d); trap 'rm -rf -- "$work"' EXIT
cargo build --locked -p aurora-core -p aurora-config-service --bins
export XDG_CONFIG_HOME=$work/config XDG_DATA_HOME=$work/data
mkdir -p "$XDG_DATA_HOME/dbus-1/services"
cp "${CARGO_TARGET_DIR:-target}/debug/aurora-config-check" "$work/"
sed "s|^Exec=.*|Exec=$work/aurora-configd|" services/settings/*.service > "$XDG_DATA_HOME/dbus-1/services/org.aurora.Settings1.service"
# Same client, same fixture, fresh activation bus/profile for each implementation.
for impl in tests/reference/aurora-configd-031.py "${CARGO_TARGET_DIR:-target}/debug/aurora-configd"; do
  cp "$impl" "$work/aurora-configd"
  export XDG_CONFIG_HOME="$work/config-$(basename "$impl")"
  echo "Settings1 compatibility: $(basename "$impl")"
  AURORA_TEST_IMPL="$(basename "$impl")" dbus-run-session -- /usr/bin/python3 tests/services/settings.py
  XDG_CONFIG_HOME="$work/shared-login-$(basename "$impl")" timeout 35 /usr/bin/python3 tests/services/cross-login.py
done
# Never read or activate real device services when driving the Settings widgets.
PULSE_SERVER="unix:$work/no-pulse" GDK_BACKEND=x11 xvfb-run -a dbus-run-session -- bash -c 'export DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS; exec /usr/bin/python3 tests/services/settings-window.py'
cargo build --locked -p aurora-settings
GDK_BACKEND=x11 GSK_RENDERER=cairo xvfb-run -a dbus-run-session -- cargo test --locked -p aurora-settings --bin aurora-settings panel_editor::tests::widget_alternative_changes_staged_profile_only -- --ignored --exact
for editor in "$PWD/services/settings/aurora-settings" "$(realpath "${CARGO_TARGET_DIR:-target}/debug/aurora-settings")"; do
  export XDG_CONFIG_HOME="$work/profile-$(basename "$(dirname "$editor")")" GSETTINGS_BACKEND=memory GSK_RENDERER=cairo GTK_A11Y=atspi
  GDK_BACKEND=x11 PULSE_SERVER="unix:$work/no-pulse" timeout 50 xvfb-run -a dbus-run-session -- bash -c 'export DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS; exec /usr/bin/python3 tests/services/settings-runtime.py "$1"' _ "$editor"
done
