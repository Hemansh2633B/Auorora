#!/usr/bin/env bash
# CI only: use Ubuntu archive repositories for distribution dependencies.
set -euo pipefail
args=(-o Acquire::Retries=3)
if [[ -s /etc/apt/sources.list.d/ubuntu.sources ]]; then
  args+=(-o Dir::Etc::sourcelist=/etc/apt/sources.list.d/ubuntu.sources -o Dir::Etc::sourceparts=-)
fi
log=$(mktemp); trap 'rm -f "$log"' EXIT
apt_action() {
  if ! sudo apt-get "${args[@]}" "$@" >"$log" 2>&1; then
    tail -60 "$log"
    detail=$(tail -c 2500 "$log"); detail=${detail//'%'/'%25'}
    echo "::error::${detail//$'\n'/'%0A'}"; return 1
  fi
}
apt_action "$@"
