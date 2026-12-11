#!/usr/bin/env bash
# Desktop launch/activation stays on a new session bus, never the host portal bus.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
if [[ -x $here/run-nested-session.sh ]]; then nested=$here/run-nested-session.sh; else nested=$here/aurora-nested-session; fi
exec dbus-run-session -- env AURORA_ISOLATED_PREVIEW=1 "$nested" "$@"
