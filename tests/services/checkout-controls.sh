#!/usr/bin/env bash
# After a native workspace build. A private login bus, no seat or system device.
set -euo pipefail
cd "$(dirname "$0")/../.."; umask 077
if [[ ${1:-} != --private ]]; then
  bin=$(realpath "${CARGO_TARGET_DIR:-target}/debug")
  for exe in aurora-terminal aurora-settings aurora-configd aurora-status aurora-hotkeys aurora-session-info; do test -x "$bin/$exe"; done
  work=$(mktemp -d); trap 'rm -rf -- "$work"' EXIT
  mkdir "$work/runtime" "$work/home"; export HOME=$work/home XDG_RUNTIME_DIR=$work/runtime XDG_CONFIG_HOME=$work/home/config
  dbus-run-session -- bash tests/services/checkout-controls.sh --private "$bin" "$work"
  exit
fi
bin=$2; work=$3
source scripts/checkout-controls.sh; source scripts/session-services.sh
configd=; trap 'aurora_stop_children 30 "$configd"' EXIT
aurora_checkout_controls "$PWD" "$bin" "$work/checkout with spaces"
test "$(realpath "$(command -v aurora-settings)")" = "$bin/aurora-settings"
test "$(realpath "$(command -v aurora-terminal)")" = "$bin/aurora-terminal"
export XDG_CURRENT_DESKTOP=Aurora:X-Aurora
/usr/bin/python3 - "$work/checkout with spaces" <<'PYTHON'
from pathlib import Path
import sys
from gi.repository import Gio
root = Path(sys.argv[1]) / 'share'
app = Gio.DesktopAppInfo.new('org.aurora.Terminal.desktop')
assert app and app.should_show() and app.get_name() == 'Aurora Terminal'
assert Path(app.get_filename()) == root / 'applications/org.aurora.Terminal.desktop'
assert app.get_executable() == 'aurora-terminal'
assert (root / 'icons/hicolor/scalable/apps/org.aurora.Terminal.svg').is_file()
PYTHON
/usr/bin/python3 -c 'from gi.repository import Gio; a=Gio.DesktopAppInfo.new("aurora-settings.desktop"); assert a and a.should_show() and a.get_executable()=="aurora-settings"'
aurora_checkout_profile "$bin" "$work"; test -n "$configd"
call=(gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.GetConnectionUnixProcessID org.aurora.Settings1)
test "$("${call[@]}")" = "(uint32 $configd,)"
gdbus call --session --dest org.aurora.Settings1 --object-path /org/aurora/Settings1 --method org.aurora.Settings1.Read >/dev/null
( configd=; aurora_checkout_profile "$bin" "$work"; test -z "$configd" )
test "$("${call[@]}")" = "(uint32 $configd,)"
