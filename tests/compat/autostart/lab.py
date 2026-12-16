"""Run the shipped scheduler on disposable XDG roots and a private session bus."""
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
os.umask(0o077)


def wait(predicate, seconds=12):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        value = predicate()
        if value:
            return value
        time.sleep(.025)
    raise AssertionError('deadline: ' + str(predicate))


def main(ctl, root, gui):
    def invoke(*args, check=True):
        return sp.run([ctl, 'autostart', *args], capture_output=True, timeout=8, check=check)

    def status():
        result = invoke('status', check=False)
        return json.loads(result.stdout) if result.returncode == 0 else {}

    def state(s):
        p = root / 'runtime' / s
        p.mkdir(mode=0o700)
        os.environ['AURORA_SESSION_STATE'] = str(p)

    def supervise():
        return sp.Popen([ctl, 'autostart', 'supervise'])

    user, system = (root / n / 'autostart' for n in ['cfg', 'system'])
    for d in user, system:
        d.mkdir(parents=True, exist_ok=True)
    recorder = f'/usr/bin/python3 {HERE / "receiver.py"}'

    def entry(id_, keys='', dest=system, exec_=None):
        p = dest / (id_ + '.desktop')
        p.write_text('[Desktop Entry]\nType=Application\nName=Sample\n' +
                     f'Exec={exec_ or recorder + " wrong"}\n{keys}\n')
        return p

    def records():
        p = root / 'events'
        return [json.loads(l) for l in p.read_text().splitlines()] if p.exists() else []

    entry('base', 'X-KDE-autostart-phase=BaseDesktop\nNoDisplay=true\nTryExec=python3',
          exec_=recorder + ' base "two words" %% %k')
    entry('service', 'X-KDE-autostart-phase=1\nTryExec=/bin/true\nOnlyShowIn=Aurora;', exec_=recorder+' service')
    entry('a-dependent', 'X-KDE-autostart-phase=DesktopServices\nX-KDE-autostart-after=service', exec_=recorder+' dependent')
    entry('exit', 'X-KDE-autostart-phase=Applications', exec_=recorder+' exit')
    entry('long', exec_=recorder+' long')
    entry('override'); entry('override', 'Path='+str(root)+'\nName[fr]=Bonjour', user, recorder+' chosen')
    entry('hidden'); (user/'hidden.desktop').write_text('[Desktop Entry]\nHidden=true\n')
    entry('other', 'OnlyShowIn=KDE;'); entry('exclude', 'NotShowIn=X-Aurora;')
    entry('missing', 'TryExec=not-available-aurora-fixture');entry('noexec', exec_='/absent-program')
    entry('malformed',dest=system); (user/'malformed.desktop').write_text('bad text')
    entry('conditional','X-KDE-autostart-condition=samplecfg:Core:Enable:false',exec_=recorder+' condition')
    (root/'cfg/samplecfg').write_text('[Core]\nEnable=true\n')
    entry('off','X-KDE-autostart-condition=absentrc:Core:Enable:false')
    entry('badcondition','X-KDE-autostart-condition=/bin/true')
    (user/'link.desktop').symlink_to(system/'base.desktop')
    services = root/'data/dbus-1/services'; services.mkdir(parents=True,exist_ok=True)
    service = 'org.example.AuroraStart'
    (services/(service+'.service')).write_text(f'[D-BUS Service]\nName={service}\nExec={recorder} bus\n')
    for id_ in [service,'org.example.Absent']:
        entry(id_, 'DBusActivatable=true')
    if gui:
        entry('tray',exec_=recorder+' tray')
        entry('gtk',exec_=recorder+' gtk');entry('qt',exec_=recorder+' qt');entry('kcalc',exec_='/usr/bin/kcalc')
    t=time.monotonic(); listing={e['id']:e for e in json.loads(invoke('list').stdout)}
    for id_, reason in {'hidden':'hidden','other':'desktop-filtered','exclude':'desktop-filtered',
            'missing':'missing-try-exec','noexec':'missing-exec','malformed':'invalid-entry',
            'badcondition':'unsupported-condition','off':'condition-false','link':'unsafe-or-unreadable'}.items():
        assert listing[id_+'.desktop']['decision']==reason, (id_,listing[id_+'.desktop']['decision'])
    assert listing['override.desktop']['shadowed']==1 and listing['override.desktop']['user']
    assert json.loads(sp.check_output([ctl,'autostart','inspect','override.desktop'],env=dict(os.environ,LC_ALL='fr_FR.UTF-8')))['name']=='Bonjour'
    original=(system/'base.desktop').read_bytes();invoke('disable','base.desktop');assert 'Hidden=true' in (user/'base.desktop').read_text();invoke('enable','base.desktop');assert not (user/'base.desktop').exists() and (system/'base.desktop').read_bytes()==original
    invoke('disable','override.desktop');assert 'Name[fr]=Bonjour' in (user/'override.desktop').read_text();invoke('enable','override.desktop');assert 'Name[fr]=Bonjour' in (user/'override.desktop').read_text()
    apps=root/'data/applications';apps.mkdir();entry('installed',dest=apps,exec_='/bin/true');invoke('add-installed','installed.desktop');assert invoke('add-installed','installed.desktop',check=False).returncode!=0;invoke('remove','installed.desktop');assert not (user/'installed.desktop').exists()
    watcher=None
    if gui:
        watcher=sp.Popen([str(Path(ctl).with_name('aurora-gtk-shell')),'--status-watcher']);sp.run(['gdbus','wait','--session','--timeout','5','org.kde.StatusNotifierWatcher'],check=True)
    state('first'); worker=supervise()
    try:
        wait(lambda: status().get('complete'));wait(lambda: {'base','service','dependent','chosen','long','bus','exit','condition'}<=set(e['kind'] for e in records()))
        if gui:
            wait(lambda: {'gtk','qt','tray'}<=set(e['kind'] for e in records()))
            wait(lambda: b'kcalc' in sp.check_output(['xwininfo','-root','-tree']).lower())
        log=records();assert [e['kind'] for e in log].count('bus')==1 and all(e['kind']!='wrong' for e in log)
        base=next(e for e in log if e['kind']=='base');assert base['args']==['two words','%',str(system/'base.desktop')]
        chosen=next(e for e in log if e['kind']=='chosen');assert chosen['cwd']==str(root) and chosen['desktop']=='Aurora:X-Aurora'
        r=status(); assert r['entries']['org.example.Absent.desktop']['state']=='launch-failed'
        times=[r['entries'][id_+'.desktop']['timestamp_ms'] for id_ in ['base','service','a-dependent','exit']];assert times==sorted(times), times
        assert invoke('supervise',check=False).returncode!=0
        entry('later',exec_=recorder+' later');old=system/'long.desktop';new=old.with_suffix('.new');new.write_text(old.read_text());new.replace(old)
        assert 'later.desktop' not in status()['entries'] and json.loads(invoke('inspect','later.desktop').stdout)['decision']=='eligible'
        assert len([e for e in records() if e['kind']=='long'])==1
        metrics=dict(activation_us=r['entries'][service+'.desktop']['dispatch_us'],count=len(listing),enumeration_us=r['enumeration_us'],phase_ms=r['phase_ms'],elapsed_ms=round(1000*(time.monotonic()-t)),
                     worker_rss_kib=int(next(l for l in Path(f'/proc/{worker.pid}/status').read_text().splitlines() if l.startswith('VmRSS:')).split()[1]), fixture_launches=len(records()))
    finally:
        t=time.monotonic();worker.terminate();worker.wait(timeout=4)
    metrics['shutdown_ms']=round(1000*(time.monotonic()-t));longpid=next(e['pid'] for e in log if e['kind']=='long');wait(lambda:not Path(f'/proc/{longpid}').exists());print('autostart-workload:',json.dumps(metrics),flush=True)
    if watcher:
        watcher.terminate();watcher.wait(timeout=4);(system/'tray.desktop').unlink()
    state('second');worker=supervise()
    try:
        wait(lambda:status().get('complete'));wait(lambda:any(e['kind']=='later' for e in records()));assert sum(e['kind']=='base' for e in records())==2
    finally:
        worker.terminate();worker.wait(timeout=4)

    # A separate manager owns generated units. Failure / old activation cannot
    # trigger Exec fallback. Unknown units still use the validated GIO entry.
    for id_ in ('generated','old','failure'):entry(id_)
    mgr=sp.Popen(['/usr/bin/python3',HERE/'manager.py'])
    try:
        wait(lambda:(root/'manager-ready').exists());state('managed');worker=supervise()
        try:
            wait(lambda:status().get('complete'));r=status()['entries'];assert r['old.desktop']['state']=='already-handled',r['old.desktop']
            assert r['generated.desktop']['state']=='started',r['generated.desktop'];assert r['failure.desktop']['state']=='launch-failed'
            assert sorted((root/'units').read_text().splitlines())==['failure','generated']
        finally:worker.terminate();worker.wait(timeout=4)
        assert (root/'targets').read_text().splitlines()==['StartUnit aurora-login@managed.target','StopUnit aurora-login@managed.target']
        (root/'external').touch(); state('external');worker=supervise()
        try:
            wait(lambda:status().get('complete'));assert status()['entries']['base.desktop']['state']=='external-target';assert not any(e['kind']=='wrong' for e in records())
        finally:worker.terminate();worker.wait(timeout=4)
    finally:mgr.terminate();mgr.wait(timeout=4)
    # Distribution generator is exercised without a real user manager. Never
    # ask systemctl to start, reload or change a unit on the host.
    gen=Path('/usr/lib/systemd/user-generators/systemd-xdg-autostart-generator')
    if gen.is_file():
        out=root/'generated';out.mkdir();sp.run([gen,out,out,out],check=True,timeout=8)
        assert (out/'app-generated@autostart.service').exists() and not (out/'app-hidden@autostart.service').exists()


if __name__=='__main__':
    ctl=str(Path(sys.argv[1]).resolve());gui='--gui' in sys.argv
    if '--inside' in sys.argv:
        main(ctl,Path(os.environ['HOME']),gui)
    else:
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp);(root/'runtime').mkdir(mode=0o700); (root/'data/dbus-1/services').mkdir(parents=True)
            env=dict(os.environ,HOME=temp,XDG_CONFIG_HOME=str(root/'cfg'),XDG_CONFIG_DIRS=str(root/'system'),XDG_DATA_HOME=str(root/'data'),XDG_DATA_DIRS='/usr/local/share:/usr/share',XDG_RUNTIME_DIR=str(root/'runtime'),XDG_CURRENT_DESKTOP='Aurora:X-Aurora',XDG_SESSION_DESKTOP='Aurora',QT_QPA_PLATFORM='xcb',GDK_BACKEND='x11');env.pop('DBUS_SESSION_BUS_ADDRESS',None)
            # The bus must see its service directory at daemon startup.
            name='org.example.AuroraStart';(root/f'data/dbus-1/services/{name}.service').write_text(f'[D-BUS Service]\nName={name}\nExec=/usr/bin/python3 {HERE / "receiver.py"} bus\n')
            sp.run(['dbus-run-session','--','/usr/bin/python3',__file__,ctl,'--inside']+(['--gui'] if gui else []),env=env,check=True,timeout=90)
