#!/usr/bin/env bash
# Exercise production shutdown in the same shell that owns the children.
set -euo pipefail
source scripts/session-services.sh
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
( trap '' TERM; echo ready >"$work/stubborn"; exec sleep 60 ) & stubborn=$!
( trap 'echo clean >"$work/graceful"; exit 0' TERM; echo ready >"$work/listening"; while :; do sleep .05; done ) & normal=$!
sleep 60 & survivor=$!
for ((i=0;i<100;i++)); do [[ -f $work/listening && -f $work/stubborn ]] && break; sleep .01; done
test -f "$work/listening" && test -f "$work/stubborn"
# A nested supervisor cannot kill its parent's client. The owner must retain it.
( aurora_stop_children 30 "$survivor" )
aurora_stop_children 30 "$normal" "$stubborn" ''
test -s "$work/graceful" && test ! -e "/proc/$normal" && test ! -e "/proc/$stubborn"
kill -0 "$survivor"
aurora_stop_children 30 "$survivor"
echo 'Graceful exit, unresponsive child and non-child survival verified'
