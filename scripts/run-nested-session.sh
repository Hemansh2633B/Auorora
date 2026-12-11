#!/usr/bin/env bash
# Keep the host connection separate from the private client runtime.
set -euo pipefail
(( EUID != 0 )) || { echo 'Run Aurora as a normal graphical-session user.' >&2; exit 1; }
cd "$(dirname "$0")/.."
cargo build --locked -p aurora-compositor -p aurora-shell
args=()
if [[ $# == 2 && $1 == --config ]]; then args=(--config "$2"); elif [[ $# != 0 ]]; then echo 'usage: scripts/run-nested-session.sh [--config PATH]' >&2; exit 2; fi
umask 077
parent=${XDG_RUNTIME_DIR:?A graphical user session is required}
work=$(mktemp -d -- "$parent/aurora-preview.XXXXXXXX")
comp= shell=
cleanup(){ trap - EXIT INT TERM; for p in "$shell" "$comp"; do if [[ -n $p ]]; then kill -INT "$p" 2>/dev/null || :; fi; done; for p in "$shell" "$comp"; do if [[ -n $p ]]; then wait "$p" || :; fi; done; rm -rf -- "$work"; }
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
bin=${CARGO_TARGET_DIR:-target}/debug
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
"$bin/aurora-shell" "${args[@]}" >"$work/shell.log" 2>&1 & shell=$!
printf 'Aurora nested preview. Runtime and live logs: %s\nWAYLAND_DISPLAY=%q XDG_RUNTIME_DIR=%q weston-terminal\n' "$work" "$socket" "$work"
wait -n "$comp" "$shell"
