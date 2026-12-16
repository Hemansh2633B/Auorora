"""Exercise the production SCTK launch worker with private XDG and D-Bus domains."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def entry(name, extra):
    (apps / (name + '.desktop')).write_text('[Desktop Entry]\nType=Application\nName=Probe App\n' + extra + '\n')


def records():
    end = time.monotonic() + 5
    while not log.exists() and time.monotonic() < end:
        time.sleep(0.02)
    assert log.is_file(), 'fixture never received a launch'
    lines = [json.loads(line) for line in log.read_text().splitlines()]
    log.unlink()
    return lines


def invoke(name, *args, ok=True):
    r = subprocess.run([shell, '--launch-id', name + '.desktop', *args], timeout=20)
    assert (r.returncode == 0) == ok, (name, r.returncode)


if sys.argv[1] == 'service':
    from gi.repository import Gio
    log = Path(os.environ['RECORDS'])
    class Receiver(Gio.Application):
        matched = False
        def do_before_emit(self, platform_data):
            self.matched = platform_data.unpack().get('activation-token') == 'opaque-private-fixture'
    app = Receiver(application_id='org.example.AuroraBus', flags=Gio.ApplicationFlags.HANDLES_OPEN | Gio.ApplicationFlags.IS_SERVICE)
    def record(_app, files, _n, _hint):
        with log.open('a') as out:
            print(json.dumps(['open', [f.get_uri() for f in files]]), file=out)
    action = Gio.SimpleAction.new('Compose', None)
    action.connect('activate', lambda *_: log.write_text(json.dumps(['action', 'Compose']) + '\n'))
    app.add_action(action)
    app.connect('open', record)
    app.connect('activate', lambda a: log.write_text(json.dumps(['activate', a.matched]) + '\n'))
    sys.exit(app.run([]))

shell = str(Path(sys.argv[1]).resolve())
if 'AURORA_COMPAT_FIXTURE' not in os.environ:
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        services = root / 'data/dbus-1/services'
        services.mkdir(parents=True)
        (services / 'org.example.AuroraBus.service').write_text(
            '[D-BUS Service]\nName=org.example.AuroraBus\nExec=/usr/bin/python3 ' + str(Path(__file__).resolve()) + ' service\n')
        env = dict(os.environ, AURORA_COMPAT_FIXTURE=tmp, HOME=tmp, XDG_DATA_HOME=str(root/'data'),
                   XDG_DATA_DIRS=str(root/'system'), XDG_CONFIG_HOME=str(root/'cfg'), RECORDS=str(root/'log'),
                   XDG_CURRENT_DESKTOP='Aurora:X-Aurora', LANG='C.UTF-8')
        subprocess.run(['dbus-run-session', '--', '/usr/bin/python3', __file__, shell], env=env, check=True, timeout=90)
    sys.exit(0)

root = Path(os.environ['AURORA_COMPAT_FIXTURE'])
log = Path(os.environ['RECORDS'])
apps = root / 'data/applications'
apps.mkdir(parents=True)
helper = root / 'record'
helper.write_text('#!/usr/bin/python3\nimport os,sys,json\nwith open(os.environ["RECORDS"],"a") as f:print(json.dumps([os.getcwd(),sys.argv[1:]]),file=f)\n')
helper.chmod(0o755)
files = [root/'space name.txt', root/'অসমীয়া;$(false).txt']
for f in files:
    f.touch()
for code, arguments, expected in [('f', files[:1], [str(files[0])]), ('F', files, list(map(str,files))),
                                   ('u', ['https://example.invalid/a%20b'], ['https://example.invalid/a%20b']),
                                   ('U', ['sftp://invalid/a','https://example.invalid/b'], ['sftp://invalid/a','https://example.invalid/b'])]:
    entry('probe', f'Exec={helper} %c %i %k %% %{code}\nIcon=sample-icon\nPath={root}')
    invoke('probe', *arguments)
    assert records() == [[str(root), ['Probe App','--icon','sample-icon',str(apps/'probe.desktop'), '%', *expected]]]
def action(name, key, ok=True):
    result = subprocess.run([shell, '--desktop-action', name + '.desktop', key], timeout=10)
    assert (result.returncode == 0) == ok

entry('direct-action', f'Exec=/bin/false\nActions=Compose;Ignored;\n[Desktop Action Compose]\nName=Compose\nExec={helper} "two words" %%\n[Desktop Action Ignored]\nName=Ignored\nExec=/bin/sh -c false')
action('direct-action', 'Compose')
assert records()[0][1] == ['two words', '%']
action('direct-action', 'Unregistered', ok=False)
action('direct-action', 'Ignored', ok=False)
entry('org.example.AuroraBus', f'DBusActivatable=true\nStartupNotify=true\nExec={helper} WRONG-FALLBACK %U\nActions=Compose;\n[Desktop Action Compose]\nName=Compose\nExec={helper} WRONG-ACTION-FALLBACK')
invoke('org.example.AuroraBus', 'https://example.invalid/b')
assert records() == [['open', ['https://example.invalid/b']]]
os.environ['XDG_ACTIVATION_TOKEN'] = 'opaque-private-fixture'
invoke('org.example.AuroraBus')
del os.environ['XDG_ACTIVATION_TOKEN']
assert records() == [['activate', True]]
action('org.example.AuroraBus', 'Compose')
assert records() == [['action', 'Compose']]
# GIO must delegate Terminal=true to a terminal provider rather than silently
# executing the application without a terminal. This records the provider argv;
# it is distinct from the graphical VTE qualification.
bindir = root / 'bin'
bindir.mkdir()
(bindir / 'xdg-terminal-exec').symlink_to(helper)
os.environ['PATH'] = str(bindir) + ':' + os.environ['PATH']
entry('terminal-probe', 'Exec=/bin/echo literal-argument\nTerminal=true')
invoke('terminal-probe')
assert records()[0][1] == ['/bin/echo', 'literal-argument']
# Menu suppression is not a tombstone: a registered MIME helper can still
# receive an explicit document, without appearing in launcher search.
entry('association-only', f'NoDisplay=true\nMimeType=text/plain;\nExec={helper} %f')
invoke('association-only', files[0])
assert records()[0][1] == [str(files[0])]
entry('bad', 'Exec=/missing/program')
invoke('bad', ok=False)
entry('bad', f'Exec={helper}\nHidden=true')
invoke('bad', ok=False)
assert not log.exists()
print('PASS: filename/URI field codes, cwd, Unicode, literal metacharacters, D-Bus Open, missing and hidden entries')
