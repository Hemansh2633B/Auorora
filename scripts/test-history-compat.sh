#!/usr/bin/env bash
# Real separate GTK clients, same user actions, disposable display/bus/profile.
set -euo pipefail
cd "$(dirname "$0")/.."; umask 077
work=$(mktemp -d); trap 'rm -rf -- "$work"' EXIT
cargo build --locked -p aurora-config-service -p aurora-clipboard
bin=$(realpath "${CARGO_TARGET_DIR:-target}/debug")
export XDG_DATA_HOME=$work/data HOME=$work/home GSK_RENDERER=cairo GDK_BACKEND=x11
export GSETTINGS_BACKEND=memory GTK_A11Y=atspi
mkdir -p "$XDG_DATA_HOME/dbus-1/services" "$HOME"
sed "s|^Exec=.*|Exec=$bin/aurora-configd|" services/settings/*.service >"$XDG_DATA_HOME/dbus-1/services/org.aurora.Settings1.service"
for history in services/settings/clipboard_history.py "$bin/aurora-clipboard"; do
  export XDG_STATE_HOME="$work/$(basename "$history")/state" XDG_CONFIG_HOME="$work/$(basename "$history")/config"
  timeout 60 xvfb-run -a dbus-run-session -- /usr/bin/python3 tests/services/history-runtime.py "$history"
done
