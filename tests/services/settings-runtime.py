"""Drive the shipped GTK3 editor and staged GTK4 profile editor as external processes."""
import subprocess
import sys
import time
from gi.repository import Gio, GLib
import pyatspi

NAME = 'org.aurora.Settings1'
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
def call(method, params=None):
    return bus.call_sync(NAME, '/org/aurora/Settings1', NAME, method, params, None,
                         Gio.DBusCallFlags.NONE, 4000, None).unpack()

def wait(test, message):
    end = time.monotonic()+10
    while time.monotonic()<end:
        if child.poll() is not None: raise AssertionError('editor exited')
        v = test()
        if v: return v
        time.sleep(.06)
    raise AssertionError(message)

def node(name, role):
    for app in pyatspi.Registry.getDesktop(0):
        try:
            item = pyatspi.findDescendant(app, lambda n:n.name==name and n.getRole()==role and
                        n.getState().contains(pyatspi.STATE_SHOWING))
            if item: return item
        except (LookupError,RuntimeError): pass

def click(title):
    button=wait(lambda:node(title,pyatspi.ROLE_PUSH_BUTTON),title)
    assert button.queryAction().doAction(0)

rust_editor = sys.argv[1].endswith('/debug/aurora-settings')
save = 'Save profile' if rust_editor else 'Save for next login'
original = '# keep this comment\nschema_version = 1\nmax_windows = 11\n[shell]\npanel_height = 34\n'
call('Apply',GLib.Variant('(ss)', (call('Read')[0],original)))
start=time.monotonic_ns()
child = subprocess.Popen([sys.argv[1]],stdin=subprocess.DEVNULL)
try:
    wait(lambda:not subprocess.run(['xdotool','search','--onlyvisible','--name','^Aurora Settings$'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL).returncode,'mapped editor')
    print('::notice::%s Settings spawn to mapped window %.1f ms' % (sys.argv[1],(time.monotonic_ns()-start)/1e6))
    def height(): return node('Panel height',pyatspi.ROLE_SPIN_BUTTON)
    wait(lambda:height() and height().queryValue().currentValue==34,'initial revision')
    print('::notice::%s Settings spawn to accessible loaded field %.1f ms' % (sys.argv[1],(time.monotonic_ns()-start)/1e6))
    height().queryValue().currentValue=46
    click(save)
    wait(lambda:call('Read')[1]==original.replace('34','46'),'only edited value changed')
    # Readback observes the service commit before the editor has necessarily
    # processed its acknowledgement. Start a fresh editor at the saved revision
    # before simulating a second login's concurrent edit.
    child.terminate(); child.wait(timeout=4)
    child=subprocess.Popen([sys.argv[1]],stdin=subprocess.DEVNULL)
    wait(lambda:height() and height().queryValue().currentValue==46,'saved revision on reopen')
    height().queryValue().currentValue=45
    rev, text, valid = call('Read'); assert valid
    call('Apply',GLib.Variant('(ss)',(rev,text.replace('46','38'))))
    wait(lambda:any(node(t,pyatspi.ROLE_LABEL) for t in ('Profile changed. Reload before making another edit.',
                                                         'Profile changed. Reload before editing.')), 'external change warning')
    click('Reload profile')
    wait(lambda:height() and height().queryValue().currentValue==38,'explicit reload')
    if rust_editor:
        # A second invocation must navigate the existing window, not create
        # another writer. Structural edits stay local until explicitly saved.
        import tomllib
        subprocess.run([sys.argv[1], 'Panels'], check=True, timeout=4)
        rev, text, _ = call('Read')
        for count, label in enumerate(('Add panel','Add empty panel','Add floating dock'), 2):
            click(label)
            wait(lambda:node(f'Panels in draft: {count}',pyatspi.ROLE_LABEL), f'draft after {label}')
        assert call('Read')[:2] == (rev, text)
        click(save)
        def migrated():
            new_rev, new_text, valid = call('Read')
            if rev == new_rev: return False
            assert valid and '# keep this comment' in new_text
            doc = tomllib.loads(new_text)
            assert doc['schema_version'] == 2
            main, extra, empty, dock = doc['shell']['panels']
            assert empty['widgets'] == [] and dock['inset'] == 12 and dock['visibility'] == 'overlay'
            assert len({p['id'] for p in (main, extra, empty, dock)}) == 4
            assert main['thickness'] == 38 and extra['edge'] == 'bottom'
            return True
        wait(migrated, 'saved distinct panel presets via accessible actions')
        subprocess.run([sys.argv[1], 'Appearance'], check=True, timeout=4)
        rev, text, _ = call('Read')
        click('Alpine Day'); click('Polar Lights')
        assert call('Read')[:2] == (rev, text), 'appearance draft escaped before save'
        click(save)
        def personalized():
            after, raw, valid = call('Read')
            if after == rev: return False
            cfg = tomllib.loads(raw)['shell']
            assert valid and '# keep this comment' in raw and cfg['theme'] == 'light'
            assert cfg['wallpaper'] == 'polar' and cfg['accent'] == 0x367461
            assert cfg['panels'] == tomllib.loads(text)['shell']['panels']
            return True
        wait(personalized, 'personalization preserves custom panels')
finally:
    child.terminate();child.wait(timeout=5)
print('AT-SPI revision-aware Settings profile contract passed')
