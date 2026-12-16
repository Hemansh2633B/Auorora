#!/usr/bin/env bash
# Keep the host connection separate from the private client runtime.
set -euo pipefail
(( EUID != 0 )) || { echo 'Run Aurora as a normal graphical-session user.' >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
args=()
if [[ $# == 2 && $1 == --config ]]; then args=(--config "$(realpath -- "$2")"); elif [[ $# != 0 ]]; then echo 'usage: scripts/run-nested-session.sh [--config PATH]' >&2; exit 2; fi
if [[ -f $here/../crates/aurora-compositor/Cargo.toml ]]; then
  target=${CARGO_TARGET_DIR:-target}; [[ $target == /* ]] || target=$here/../$target
  bin=$(realpath -m -- "$target/debug")
  (cd "$here/.." && cargo build --locked -p aurora-core --bin aurora-session-info)
else bin=$here; fi
case ${AURORA_GTK_SHELL-} in
  1) shell_program=aurora-gtk-shell;; 0) shell_program=aurora-shell;;
  '') shell_program=$("$bin/aurora-session-info" --shell-program "${args[@]}");;
  *) echo 'AURORA_GTK_SHELL must be 0 or 1' >&2; exit 2;;
esac
[[ $shell_program == aurora-gtk-shell || $shell_program == aurora-shell ]] || exit 1
if [[ -f $here/../crates/aurora-compositor/Cargo.toml ]]; then
  (cd "$here/.." && cargo build --locked --no-default-features -p aurora-compositor -p "$shell_program" -p aurora-xwayland -p aurora-terminal)
fi
if [[ -f $here/session-services.sh ]]; then
  source "$here/session-services.sh"
  wallpapers=$here/../wallpapers
else
  source /usr/libexec/aurora-session-services.sh
  wallpapers=/usr/share/aurora/wallpapers
fi
wallpaper=$(aurora_pick_wallpaper "$wallpapers")
umask 077
parent=${XDG_RUNTIME_DIR:?A graphical user session is required}
work=$(mktemp -d -- "$parent/aurora-preview.XXXXXXXX")
comp= shell= portal= frontend= notify= session_bus=
cleanup(){
  trap - EXIT INT TERM
  local p
  for p in "$shell" "$frontend" "$portal" "$notify" "$comp"; do
    [[ -z $p ]] || kill -TERM "$p" 2>/dev/null || :
  done
  for p in "$shell" "$frontend" "$portal" "$notify" "$comp"; do
    [[ -z $p ]] || wait "$p" || :
  done
  if [[ -n $session_bus ]]; then
    kill -TERM "$session_bus" 2>/dev/null || :; wait "$session_bus" || :
    if mountpoint -q "$work/doc"; then fusermount3 -uz "$work/doc" || :; fi
  fi
  # Optional explicit destination, outside the temporary runtime. No profile,
  # clipboard, terminal contents, authority files or sockets are copied.
  if [[ -n ${AURORA_PREVIEW_LOG_DIR:-} ]]; then
    mkdir -p -- "$AURORA_PREVIEW_LOG_DIR"
    for f in compositor shell notifications portal portal-frontend services; do
      if [[ -f $work/$f.log ]]; then cp -- "$work/$f.log" "$AURORA_PREVIEW_LOG_DIR/$f.log"; fi
    done
  fi
  rm -rf --one-file-system -- "$work"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
if [[ -f $here/../crates/aurora-compositor/Cargo.toml ]]; then
  source "$here/checkout-controls.sh"
  aurora_stage_checkout_terminal "$here/.." "$bin" "$work"
  export PATH="$work/bin:$PATH" XDG_DATA_DIRS="$work/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
fi
host=${WAYLAND_DISPLAY:-wayland-0}
if [[ $host != /* ]]; then host=$parent/$host; fi
export XDG_RUNTIME_DIR=$work
unset WAYLAND_SOCKET AURORA_SESSION_STATE
if [[ ${AURORA_ISOLATED_PREVIEW:-} == 1 ]]; then
  # Even compositor-launched children must never resolve names on the host bus.
  addr=$(aurora_bus_path "$work/bus")
  export DBUS_SESSION_BUS_ADDRESS=unix:path=$addr
fi
if [[ -S $host ]]; then export WAYLAND_DISPLAY=$host; else unset WAYLAND_DISPLAY; fi
"$bin/aurora-compositor" "${args[@]}" >"$work/compositor.log" 2>&1 & comp=$!
# Smithay chooses the first available nested socket (often wayland-1).
# Discover it only inside the directory we just created, never on the host.
shopt -s nullglob
socket=
for ((i=0;i<200;i++)); do
  for control in "$work"/aurora-control-wayland-*; do
    candidate=${control##*/aurora-control-}
    if [[ -S $control && -S $work/$candidate ]]; then socket=$candidate; break; fi
  done
  [[ -z $socket ]] || break
  kill -0 "$comp" 2>/dev/null || { cat "$work/compositor.log" >&2; exit 1; }
  sleep .05
done
[[ -n $socket ]] || { cat "$work/compositor.log" >&2; echo 'Timed out waiting for compositor' >&2; exit 1; }
aurora_application_exports
export WAYLAND_DISPLAY=$socket XDG_CURRENT_DESKTOP=Aurora:X-Aurora XDG_SESSION_DESKTOP=Aurora XDG_SESSION_TYPE=wayland
if [[ ${AURORA_ISOLATED_PREVIEW:-} == 1 ]]; then
  # Launch only now: activated services inherit the *client* socket and runtime,
  # not the display used to host the nested window. No global activation update.
  dbus-daemon --session --nofork --address="$DBUS_SESSION_BUS_ADDRESS" --print-address=1 >"$work/bus-ready" & session_bus=$!
  for ((i=0;i<100;i++)); do
    [[ -s $work/bus-ready && -S $work/bus ]] && break
    kill -0 "$session_bus" 2>/dev/null || { echo 'Private bus failed to start' >&2; exit 1; }
    sleep .02
  done
  [[ -s $work/bus-ready && -S $work/bus ]] || { echo 'Private bus readiness timeout' >&2; exit 1; }
  aurora_start_portal "$work"
  aurora_start_notifications "$work"
fi
start_shell(){
  AURORA_SNI_SESSION=${AURORA_ISOLATED_PREVIEW:-0} GDK_BACKEND=wayland AURORA_WALLPAPER="$wallpaper" "$bin/$shell_program" "${args[@]}" >>"$work/shell.log" 2>&1 & shell=$!
}
aurora_stage "$work" shell starting
start_shell
printf 'Aurora nested preview. Runtime and live logs: %s\nWAYLAND_DISPLAY=%q XDG_RUNTIME_DIR=%q weston-terminal\n' "$work" "$socket" "$work"
# An independent shell failure must not take application clients with it.
# Retry a bounded number of times; after that the compositor remains usable.
for ((attempt=0; ;attempt++)); do
  rc=0
  wait -n -p exited "$comp" "$shell" || rc=$?
  if [[ ${exited:-} == "$comp" ]]; then comp=; exit "$rc"; fi
  aurora_stage "$work" shell failed "pid=$shell exit=$rc"
  shell=
  if (( attempt >= 3 )); then
    echo "Shell stopped repeatedly; leaving the compositor running (see shell.log)" >&2
    rc=0; wait "$comp" || rc=$?; comp=; exit "$rc"
  fi
  aurora_stage "$work" shell restarting "attempt=$((attempt+2))"
  sleep .3
  start_shell
done
