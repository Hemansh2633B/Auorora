#!/usr/bin/env bash
# Private PipeWire core and Pulse endpoint. No existing audio session is addressed.
set -euo pipefail
cd "$(dirname "$0")/.."; umask 077
work=$(mktemp -d); pipe= pulse= wp=
cleanup(){ for p in "$wp" "$pulse" "$pipe"; do [[ -z $p ]] || kill "$p" 2>/dev/null || :; done; wait || :; rm -rf "$work"; }; trap cleanup EXIT
export XDG_RUNTIME_DIR=$work HOME=$work PIPEWIRE_RUNTIME_DIR=$work PULSE_SERVER="unix:$work/pulse/native" LC_ALL=C
unset PIPEWIRE_REMOTE
pipewire >"$work/pipe.log" 2>&1 & pipe=$!
# A listening Pulse socket precedes WirePlumber's policy metadata. Do not
# configure a default node until the private core and session manager are ready.
for ((i=0;i<60;i++)); do [[ -S $work/pipewire-0 ]] && break; sleep .1; done
[[ -S $work/pipewire-0 ]] || { echo 'Private PipeWire core not ready'; exit 1; }
wireplumber >"$work/wp.log" 2>&1 & wp=$!
pipewire-pulse >"$work/pulse.log" 2>&1 & pulse=$!
for ((i=0;i<60;i++)); do if pactl info >/dev/null 2>&1; then break; fi; sleep .15; done
pactl load-module module-null-sink sink_name=aurora_fixture >/dev/null
for ((i=0;i<60;i++)); do
  if pw-cli ls Metadata | grep 'metadata.name = "default"' >/dev/null && pactl list short sinks | grep -w aurora_fixture >/dev/null; then break; fi
  kill -0 "$wp" || { echo 'Private WirePlumber exited'; exit 1; }
  sleep .1
done
pactl set-default-sink aurora_fixture
pactl set-sink-volume aurora_fixture 31%
PYTHONPATH=services/settings /usr/bin/python3 - <<'PY'
import asyncio
import gi
gi.require_version('Gtk', '3.0')
from audio import command, snapshot
async def run():
    rows = await snapshot()
    output, = [r for r in rows if r[0] == 'sink' and r[-1]]
    assert output[4] == 31 and output[2]
    await command('set-sink-mute', str(output[1]), '1')
    assert any(r[:3] == output[:3] and r[5] for r in await snapshot())
    assert any(r[0]=='source' for r in rows)
asyncio.run(run())
PY
if [[ -n ${AURORA_AUDIO_FIXTURE_BIN:-} ]]; then
  pactl set-default-source aurora_fixture.monitor
  pactl set-sink-mute aurora_fixture 0
  AURORA_PRIVATE_AUDIO_FIXTURE=1 "$AURORA_AUDIO_FIXTURE_BIN"
fi
