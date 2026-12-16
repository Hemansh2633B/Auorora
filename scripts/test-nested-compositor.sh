#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --no-default-features --locked -p aurora-compositor -p aurora-shell -p aurora-xwayland -p aurora-display-editor -p aurora-notifications
# The public source launcher performs these exact build selections before
# opening its socket. Cargo may rebuild GLib with a different feature union
# from the probe binaries above. Compile before measuring time to pixels.
# Keep the launcher and the existing runtime deadline unchanged.
cargo build --locked -p aurora-core --bin aurora-session-info
cargo build --locked --no-default-features -p aurora-compositor -p aurora-shell -p aurora-xwayland -p aurora-terminal
umask 077
work=$(mktemp -d)
cleanup() {
  if [[ -n ${AURORA_TEST_LOG_DIR:-} ]]; then
    mkdir -p "$AURORA_TEST_LOG_DIR"
    find "$work" -maxdepth 1 -name '*.log' -exec cp -- {} "$AURORA_TEST_LOG_DIR/" \;
  fi
  rm -rf "$work"
}
trap cleanup EXIT
xml="$(pkg-config --variable=pkgdatadir wayland-protocols)/stable/xdg-shell/xdg-shell.xml"
wayland-scanner client-header "$xml" "$work/xdg-shell.h"
wayland-scanner private-code "$xml" "$work/protocol.c"
activation_xml="$(pkg-config --variable=pkgdatadir wayland-protocols)/staging/xdg-activation/xdg-activation-v1.xml"
wayland-scanner client-header "$activation_xml" "$work/activation.h"
wayland-scanner private-code "$activation_xml" "$work/activation.c"
export AURORA_ACTIVATION_PROBE=1
cc -Wall -DAURORA_ACTIVATION_PROBE -I"$work" tests/nested/pattern.c "$work/protocol.c" "$work/activation.c" -o "$work/pattern" $(pkg-config --cflags --libs wayland-client)
layer_xml=tests/nested/protocol/wlr-layer-shell-unstable-v1.xml
wayland-scanner client-header "$layer_xml" "$work/layer.h"
wayland-scanner private-code "$layer_xml" "$work/layer.c"
cc -Wall -I"$work" tests/nested/layer.c "$work/layer.c" "$work/protocol.c" -o "$work/layer" $(pkg-config --cflags --libs wayland-client)
mkdir "$work/runtime"
unset WAYLAND_DISPLAY WAYLAND_SOCKET
export PYTHONDONTWRITEBYTECODE=1 RUST_LOG="${RUST_LOG:-info},aurora_compositor::backend::winit=debug"
export XDG_RUNTIME_DIR="$work/runtime" XDG_CONFIG_HOME="$work/config" LIBGL_ALWAYS_SOFTWARE=1
xvfb-run -a -s '-screen 0 1280x800x24 -nolisten tcp' "${PYTHON:-python3}" tests/nested/scenario.py "$work" "${CARGO_TARGET_DIR:-target}/debug/aurora-compositor"
