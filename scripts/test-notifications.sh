#!/usr/bin/env bash
# Use a real nested Aurora layer-shell compositor, not an unprivileged toplevel surrogate.
set -euo pipefail
cd "$(dirname "$0")/.."; umask 077
cargo build --locked --no-default-features -p aurora-compositor -p aurora-notifications
export BIN=$(realpath "${CARGO_TARGET_DIR:-target}/debug")
work=$(mktemp -d); trap 'rm -rf -- "$work"' EXIT
export HOME=$work/home XDG_RUNTIME_DIR=$work/run XDG_CONFIG_HOME=$work/config XDG_DATA_HOME=$work/data
export XDG_STATE_HOME=$work/state XDG_CACHE_HOME=$work/cache GSK_RENDERER=cairo LIBGL_ALWAYS_SOFTWARE=1 GTK_A11Y=atspi
mkdir -p "$HOME" "$XDG_RUNTIME_DIR"
unset WAYLAND_DISPLAY WAYLAND_SOCKET
xvfb-run -a bash -euc '
  "$BIN/aurora-compositor" >"$XDG_RUNTIME_DIR/log" 2>&1 & comp=$!
  trap '\''kill -INT "$comp" 2>/dev/null || :; wait "$comp" || :'\'' EXIT
  shopt -s nullglob
  for ((i=0;i<200;i++)); do paths=("$XDG_RUNTIME_DIR"/aurora-control-wayland-*); (( ${#paths[@]} )) && break; kill -0 "$comp"; sleep .05; done
  export WAYLAND_DISPLAY=${paths[0]##*/aurora-control-} GDK_BACKEND=wayland AURORA_TEST_NOTIFY_A11Y=1
  for daemon in services/notifications/aurora-notifications "$BIN/aurora-notifications"; do
    timeout 40 dbus-run-session -- /usr/bin/python3 tests/services/notifications.py "$daemon" || { tail -c 1800 "$XDG_RUNTIME_DIR/log"; exit 1; }
  done'
