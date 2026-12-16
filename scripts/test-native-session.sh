#!/usr/bin/env bash
set -euo pipefail
# This checkout builds with Cargo. A missing .pc file is not a failed seat login.
check_build_deps(){
  local module
  local -a missing=()
  if ! command -v pkg-config >/dev/null; then
    echo 'Missing pkg-config. On Fedora install it with: sudo dnf install pkgconf-pkg-config' >&2
    return 1
  fi
  for module in wayland-server xkbcommon x11-xcb egl gl libdrm gbm libudev libinput libseat; do
    if ! pkg-config --exists "$module"; then missing+=("pkgconfig($module)"); fi
  done
  if (( ${#missing[@]} )); then
    printf 'Missing development metadata for the Cargo build. On Fedora run:\n  sudo dnf install' >&2
    printf " '%s'" "${missing[@]}" >&2
    printf '\nNo seat was opened. An installed Aurora RPM does not need these development packages.\n' >&2
    return 1
  fi
  echo 'Native build pkg-config modules found (seat access not tested).'
}
if [[ $# == 1 && $1 == --inventory-json ]]; then exec python3 "$(dirname "$0")/native-report.py"; fi
if [[ $# == 1 && $1 == --check-build-deps ]]; then check_build_deps; exit; fi
installed=0; if [[ ${1:-} == --installed ]]; then installed=1; shift; fi
[[ ${1:-} == --take-seat && $# -le 2 ]] || { echo 'Opt-in hardware test: from an active local VT, run scripts/test-native-session.sh [--installed] --take-seat [config.toml]. This modesets the display until Ctrl+C.' >&2; exit 2; }
(( EUID != 0 )) || { echo 'Refusing root' >&2; exit 1; }
cd "$(dirname "$0")/.."
shopt -s nullglob
cards=(/dev/dri/card[0-9]*); events=(/dev/input/event*); ((${#cards[@]} && ${#events[@]})) || { echo 'Missing DRM card or input devices; no hardware test performed.' >&2; exit 1; }
found=0; for f in /sys/class/drm/card*-*/status; do if grep -qx connected "$f"; then found=1; fi; done
(( found )) || { echo 'No connected DRM connector'; exit 1; }
if ((installed)); then
  supervisor=/usr/bin/aurora-native-session
  diagnose=(/usr/bin/aurora-compositor)
  rpm -qf "$supervisor" "${diagnose[0]}" /usr/bin/aurora-session-info >/dev/null || exit 1
  build=$(/usr/bin/aurora-session-info --compositor-only | sed -n '1p')
  version=$(python3 scripts/release-version.py)
  [[ $build == "Aurora $version build $(git rev-parse HEAD)" ]] || { echo 'Installed build must match this operator checkout; no seat opened.' >&2; exit 1; }
else
  check_build_deps; supervisor=scripts/run-native-session.sh; diagnose=(cargo run --locked -p aurora-compositor --)
fi
umask 077; export AURORA_NATIVE_LOG_DIR; AURORA_NATIVE_LOG_DIR=$(mktemp -d -- "${TMPDIR:-/tmp}/aurora-hardware.XXXXXXXX"); echo "Evidence: $AURORA_NATIVE_LOG_DIR"
{ uname -srmo; if ((installed)); then rpm -q aurora-desktop mesa-libEGL mesa-libgbm libdrm libinput libseat; else pkg-config --modversion egl gbm libdrm libinput libseat; fi; for d in /sys/class/drm/card*/device/driver; do readlink -f "$d"; done; } > "$AURORA_NATIVE_LOG_DIR/platform.txt"
python3 scripts/native-report.py > "$AURORA_NATIVE_LOG_DIR/before.json"
"${diagnose[@]}" --backend drm --diagnose > "$AURORA_NATIVE_LOG_DIR/inventory.txt"
args=(); if [[ $# == 2 ]]; then args=(--config "$2"); fi
start=$(date +%s); rc=0; AURORA_RESOURCE_TRACE=1 RUST_LOG=info,aurora_compositor::backend::drm=debug,aurora_compositor::state::display_settings=debug "$supervisor" "${args[@]}" || rc=$?
printf 'start_epoch=%s stop_epoch=%s supervisor_exit=%s\n' "$start" "$(date +%s)" "$rc" > "$AURORA_NATIVE_LOG_DIR/result.txt"
python3 scripts/native-report.py --directory "$AURORA_NATIVE_LOG_DIR" --exit-code "$rc" > "$AURORA_NATIVE_LOG_DIR/report.json"
exit "$rc"
