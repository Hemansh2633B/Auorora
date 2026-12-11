#!/usr/bin/env bash
set -euo pipefail
[[ ${1:-} == --take-seat && $# -le 2 ]] || { echo 'Opt-in hardware test: from an active local VT, run scripts/test-native-session.sh --take-seat [config.toml]. This modesets the display until Ctrl+C.' >&2; exit 2; }
(( EUID != 0 )) || { echo 'Refusing root' >&2; exit 1; }
cd "$(dirname "$0")/.."
shopt -s nullglob
cards=(/dev/dri/card[0-9]*); events=(/dev/input/event*); ((${#cards[@]} && ${#events[@]})) || { echo 'Missing DRM card or input devices; no hardware test performed.' >&2; exit 1; }
found=0; for f in /sys/class/drm/card*-*/status; do if grep -qx connected "$f"; then found=1; fi; done
(( found )) || { echo 'No connected DRM connector'; exit 1; }
pkg-config --exists libseat || { echo 'libseat development/runtime prerequisites missing'; exit 1; }
umask 077; export AURORA_NATIVE_LOG_DIR; AURORA_NATIVE_LOG_DIR=$(mktemp -d -- "${TMPDIR:-/tmp}/aurora-hardware.XXXXXXXX"); echo "Evidence: $AURORA_NATIVE_LOG_DIR"
{ uname -srmo; pkg-config --modversion egl gbm libdrm libinput libseat; for d in /sys/class/drm/card*/device/driver; do readlink -f "$d"; done; } > "$AURORA_NATIVE_LOG_DIR/platform.txt"
cargo run --locked -p aurora-compositor -- --backend drm --diagnose > "$AURORA_NATIVE_LOG_DIR/inventory.txt"
args=(); if [[ $# == 2 ]]; then args=(--config "$2"); fi
start=$(date +%s); rc=0; AURORA_RESOURCE_TRACE=1 RUST_LOG=info,aurora_compositor::backend::drm=debug scripts/run-native-session.sh "${args[@]}" || rc=$?
printf 'start_epoch=%s stop_epoch=%s supervisor_exit=%s\n' "$start" "$(date +%s)" "$rc" > "$AURORA_NATIVE_LOG_DIR/result.txt"; exit "$rc"
