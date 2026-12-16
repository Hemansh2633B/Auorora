"""Real Settings1 transactions on an isolated activation bus and disposable profile."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import os
import stat
import statistics
import time
from gi.repository import Gio, GLib

name = 'org.aurora.Settings1'
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
path = Path(os.environ['XDG_CONFIG_HOME']) / 'aurora/config.toml'
path.parent.mkdir(parents=True)
old = b'# migrated beta profile\nmax_windows = 7\n'
path.write_bytes(old)


def call(method, fmt=None, *args):
    params = GLib.Variant(fmt, args) if fmt else None
    return bus.call_sync(name, '/org/aurora/Settings1', name, method, params, None,
                         Gio.DBusCallFlags.NONE, 7000, None).unpack()


def rejected(method, fmt, *args):
    try:
        call(method, fmt, *args)
    except GLib.Error as err:
        assert 'Rejected' in str(err)
    else:
        raise AssertionError('invalid proposal accepted')


start = time.monotonic_ns()
rev, text, ok = call('Read')
activation_ms = (time.monotonic_ns() - start) / 1e6
pid, = bus.call_sync('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus',
                     'GetConnectionUnixProcessID', GLib.Variant('(s)', (name,)), None,
                     Gio.DBusCallFlags.NONE, 2000, None).unpack()
proc = Path('/proc') / str(pid)
def pss_kib():
    return int(next(line.split()[1] for line in (proc/'smaps_rollup').read_text().splitlines() if line.startswith('Pss:')))
def ticks():
    fields = (proc/'stat').read_text().rsplit(')',1)[1].split()
    return sum(map(int,fields[11:13]))
initial_pss = pss_kib()
assert ok and text.encode() == old
rejected('Apply', '(ss)', rev, 'unknown = 1')
rejected('Apply', '(ss)', rev, 'schema_version = 3')
assert path.read_bytes() == old

def compete(n):
    try:
        call('Apply', '(ss)', rev, text.replace('7', str(n)))
        return True
    except GLib.Error as e:
        assert 'Rejected' in str(e)
        return False

with ThreadPoolExecutor(2) as pool:
    assert sum(pool.map(compete, [9, 12])) == 1
assert path.with_suffix('.toml.bak').read_bytes() == old
assert stat.S_IMODE(path.stat().st_mode) == 0o600
assert path.read_text().startswith('schema_version = 1\n')
path.write_bytes(b'!corrupt\xff')
rev, text, ok = call('Read')
assert not ok
rejected('Apply', '(ss)', rev, 'max_windows=2')
call('RestoreBackup', '(s)', rev)
assert path.read_bytes() == old
assert path.with_name('config.toml.before-restore').read_bytes() == b'!corrupt\xff'
path.write_bytes(b'!corrupt\xff')
call('Reset', '(s)', rev)
rejected('RestoreBackup', '(s)', call('Read')[0])
assert path.with_suffix('.toml.bak').read_bytes() == b'!corrupt\xff'
assert call('Read')[2]
# Explicit v2 write, stale edit, invalid widget, restore the previous bytes.
previous = path.read_bytes()
rev = call('Read')[0]
panel_text = "schema_version=2\n[[shell.panels]]\nid='side'\nedge='right'\nwidgets=[{id='time',kind='clock',hour12=true}]\n"
call('Apply', '(ss)', rev, panel_text)
assert path.read_text() == panel_text and path.with_suffix('.toml.bak').read_bytes() == previous
rejected('Apply','(ss)',rev,panel_text)
revision = call('Read')[0]
rejected('Apply','(ss)',revision,panel_text.replace("'clock'","'unknown'"))
assert path.read_text() == panel_text
call('RestoreBackup','(s)',revision)
assert path.read_bytes() == previous
# Latency includes validation/worker dispatch. No profile contents in measurements.
latencies = []
for _ in range(100):
    start = time.monotonic_ns()
    call('Read')
    latencies.append((time.monotonic_ns() - start) / 1e6)
t0, c0 = time.monotonic(), ticks()
time.sleep(5)
cpu = (ticks()-c0) / os.sysconf('SC_CLK_TCK') / (time.monotonic()-t0) * 100
print('::notice::Settings1 %s; activation+first Read %.2f ms; warm Read n=100 median/p95 %.2f/%.2f ms; '
      'daemon PSS first/after transactions %d/%d KiB; 5s idle %.2f%% of one CPU' %
      (os.environ.get('AURORA_TEST_IMPL','installed'), activation_ms, statistics.median(latencies),
       sorted(latencies)[94], initial_pss, pss_kib(), cpu))
