#!/usr/bin/env bash
# Private desktop/bus/profile only. Optional longer soak: AURORA_SOAK_SECONDS=1800.
set -euo pipefail
cd "$(dirname "$0")/.."; umask 077
seconds=${AURORA_SOAK_SECONDS:-300}; [[ $seconds =~ ^[0-9]{1,4}$ ]] && ((10#$seconds>=120 && 10#$seconds<=3600)) || exit 2
cargo build --workspace --locked --no-default-features
work=$(mktemp -d); trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work"/{data/dbus-1/services,config,runtime,home,state}
cp services/settings/aurora-configd "${CARGO_TARGET_DIR:-target}/debug/aurora-config-check" "$work/"
sed "s|^Exec=.*|Exec=$work/aurora-configd|" services/settings/*.service >"$work/data/dbus-1/services/org.aurora.Settings1.service"
export HOME=$work/home XDG_RUNTIME_DIR=$work/runtime XDG_CONFIG_HOME=$work/config XDG_DATA_HOME=$work/data XDG_STATE_HOME=$work/state
export XDG_CURRENT_DESKTOP=Aurora GSETTINGS_BACKEND=memory GTK_A11Y=none NO_AT_BRIDGE=1 LIBGL_ALWAYS_SOFTWARE=1
export PULSE_SERVER="unix:$work/unavailable" AURORA_BUILD_BIN="$(realpath "${CARGO_TARGET_DIR:-target}/debug")"
unset WAYLAND_DISPLAY WAYLAND_SOCKET DBUS_SESSION_BUS_ADDRESS XAUTHORITY
xvfb-run -a -s '-screen 0 1280x800x24 -nolisten tcp' dbus-run-session -- /usr/bin/python3 tests/services/soak.py "$seconds"
