#!/usr/bin/env bash
# Fedora RPM contract, executed AFTER upgrade. Test bus and test client are harnesses.
set -euo pipefail
cd "$(dirname "$0")/.."
for exe in /usr/libexec/{aurora-configd,aurora-notifications,aurora-xwayland,aurora-portal,aurora/aurora-status,aurora/display-editor,aurora/aurora-clipboard,aurora/aurora-settings}; do
  [[ $(od -An -N4 -tx1 "$exe" | tr -d ' ') == 7f454c46 ]] || { echo "Expected installed ELF: $exe" >&2; exit 1; }
done
for pkg in aurora-desktop aurora-desktop-config aurora-desktop-xwayland aurora-desktop-portal aurora-desktop-notifications aurora-desktop-settings; do
  deps=$(rpm -qR "$pkg"); if grep -Ei 'python|pygobject|pyqt' <<<"$deps"; then exit 1; fi
done
work=$(mktemp -d); trap 'rm -rf -- "$work"' EXIT
mkdir -m700 "$work"/{empty-path,home,run}
# Absolute harness paths only. D-Bus activation uses the installed service file;
# the service inherits an empty PATH and cannot find a validator or interpreter there.
env -u DBUS_SESSION_BUS_ADDRESS HOME="$work/home" XDG_CONFIG_HOME="$work/config" XDG_RUNTIME_DIR="$work/run" \
  XDG_DATA_HOME="$work/data" XDG_DATA_DIRS=/usr/share PATH="$work/empty-path" \
  /usr/bin/dbus-run-session --dbus-daemon=/usr/bin/dbus-daemon -- /usr/bin/python3 tests/services/settings.py
