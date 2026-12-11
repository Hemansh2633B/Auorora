#!/usr/bin/env bash
set -euo pipefail
# Reuse the supervised real-client harness, including post-idle reconnect/teardown.
export AURORA_IDLE_SECONDS=${AURORA_IDLE_SECONDS:-1800}
[[ $AURORA_IDLE_SECONDS =~ ^[0-9]{1,4}$ ]] && ((10#$AURORA_IDLE_SECONDS >= 1 && 10#$AURORA_IDLE_SECONDS <= 3600)) || { echo 'AURORA_IDLE_SECONDS must be 1..3600' >&2; exit 2; }
exec "$(dirname "$0")/test-nested-compositor.sh"
