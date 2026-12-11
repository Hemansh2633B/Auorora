#!/usr/bin/env bash
# Keep the host connection separate from the private client runtime.
set -euo pipefail
(( EUID != 0 )) || { echo 'Run Aurora as a normal graphical-session user.' >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
args=()
if [[ $# == 2 && $1 == --config ]]; then args=(--config "$(realpath -- "$2")"); elif [[ $# != 0 ]]; then echo 'usage: scripts/run-nested-session.sh [--config PATH]' >&2; exit 2; fi
if [[ -f $here/../crates/aurora-compositor/Cargo.toml ]]; then
  cd "$here/.."; cargo build --no-default-features --locked -p aurora-compositor -p aurora-shell
  bin=${CARGO_TARGET_DIR:-target}/debug
else bin=$here; fi
umask 077
parent=${XDG_RUNTIME_DIR:?A graphical user session is required}
work=$(mktemp -d -- "$parent/aurora-preview.XXXXXXXX")
comp= shell= portal= frontend= notify=
cleanup(){
  trap - EXIT INT TERM
  local p
  for p in "$shell" "$frontend" "$portal" "$notify" "$comp"; do
    [[ -z $p ]] || kill -TERM "$p" 2>/dev/null || :
  done
  for p in "$shell" "$frontend" "$portal" "$notify" "$comp"; do
    [[ -z $p ]] || wait "$p" || :
  done
  rm -rf -- "$work"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
host=${WAYLAND_DISPLAY:-wayland-0}
if [[ $host != /* ]]; then host=$parent/$host; fi
export XDG_RUNTIME_DIR=$work
unset WAYLAND_SOCKET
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
export WAYLAND_DISPLAY=$socket XDG_CURRENT_DESKTOP=Aurora
if [[ ${AURORA_ISOLATED_PREVIEW:-} == 1 ]]; then
  if [[ -f $here/session-services.sh ]]; then source "$here/session-services.sh"; else source /usr/libexec/aurora-session-services.sh; fi
  aurora_start_portal "$work"
  if [[ -x /usr/libexec/aurora-notifications ]]; then GDK_BACKEND=wayland /usr/libexec/aurora-notifications >"$work/notifications.log" 2>&1 & notify=$!; fi
fi
start_shell(){
  "$bin/aurora-shell" "${args[@]}" >>"$work/shell.log" 2>&1 & shell=$!
}
start_shell
printf 'Aurora nested preview. Runtime and live logs: %s\nWAYLAND_DISPLAY=%q XDG_RUNTIME_DIR=%q weston-terminal\n' "$work" "$socket" "$work"
# An independent shell failure must not take application clients with it.
# Retry a bounded number of times; after that the compositor remains usable.
for ((attempt=0; ;attempt++)); do
  rc=0
  wait -n -p exited "$comp" "$shell" || rc=$?
  if [[ ${exited:-} == "$comp" ]]; then comp=; exit "$rc"; fi
  shell=
  if (( attempt >= 3 )); then
    echo "Shell stopped repeatedly; leaving the compositor running (see shell.log)" >&2
    rc=0; wait "$comp" || rc=$?; comp=; exit "$rc"
  fi
  sleep .3
  start_shell
done
