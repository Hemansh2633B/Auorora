#!/usr/bin/env bash
# Disposable Xvfb host only. Winit consumes physical evdev positions; XTEST
# chooses keycodes from this server's map. Do not change the operator's login.
set -euo pipefail
[[ $(id -u) != 0 && -n ${AURORA_TEST_DOMAIN:-} && -n ${AURORA_REVIEW_DIR:-} ]]
{
  xdpyinfo | grep dimensions:
  setxkbmap -query
  xmodmap -pk | grep -E '[(](Super_L|F10)[)]'
} > "$AURORA_REVIEW_DIR/host-before.txt"
setxkbmap -rules evdev -model pc105 -layout us -option ''
{
  setxkbmap -query
  xmodmap -pk | grep -E '[(](Super_L|F10)[)]'
} > "$AURORA_REVIEW_DIR/host-after.txt"
exec /usr/bin/python3 /tmp/installed-preview.py
