"""Drive the actual Settings buttons; read the result independently of GTK."""
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile
import time


def inside(settings, ctl):
    import pyatspi
    import json
    root=Path.home();system=root/'system/autostart';system.mkdir(parents=True);(root/'cfg').mkdir()
    (system/'widget.desktop').write_text('[Desktop Entry]\nType=Application\nName=Widget\nExec=/bin/true\n')
    mask=root/'cfg/autostart/widget.desktop'
    def wait(f, label):
        end=time.monotonic()+12
        while time.monotonic()<end:
            if proc.poll() is not None:raise AssertionError('Settings exited')
            try:
                val=f()
                if val:return val
            except (LookupError,RuntimeError):pass
            time.sleep(.05)
        raise AssertionError(label)
    def click(label):
        def find():
            for app in pyatspi.Registry.getDesktop(0):
                item=pyatspi.findDescendant(app,lambda n:n.name==label and n.getRole()==pyatspi.ROLE_PUSH_BUTTON and n.getState().contains(pyatspi.STATE_SHOWING))
                if item:return item
        assert wait(find,label).queryAction().doAction(0)
    proc=sp.Popen([settings,'Startup Applications'])
    try:
        click('Disable widget.desktop at next login');wait(mask.is_file,'user override not created');assert 'Hidden=true' in mask.read_text()
        click('Enable widget.desktop at next login');wait(lambda:not mask.exists(),'override not removed')
        decision=json.loads(sp.check_output([ctl,'autostart','inspect','widget.desktop']));assert not decision['user'] and decision['decision']=='eligible'
        # A directory replacement must become visible without relaunching Settings.
        fresh=root/'system/new';fresh.mkdir();(fresh/'other.desktop').write_text('[Desktop Entry]\nType=Application\nName=Other\nExec=/bin/true\n');system.rename(root/'system/old');fresh.rename(system)
        click('Disable other.desktop at next login');wait((root/'cfg/autostart/other.desktop').is_file,'new directory not observed')
        print('PASS: GTK4 startup settings, directory replacement and persistent next-login controls')
    finally:proc.terminate();proc.wait(timeout=5)

if __name__=='__main__':
    if '--inside' in sys.argv:inside(*sys.argv[1:3])
    else:
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);env=dict(os.environ,HOME=tmp,XDG_CONFIG_HOME=str(root/'cfg'),XDG_CONFIG_DIRS=str(root/'system'),XDG_DATA_HOME=str(root/'data'),XDG_RUNTIME_DIR=tmp,GDK_BACKEND='x11',GTK_A11Y='atspi',XDG_CURRENT_DESKTOP='Aurora:X-Aurora');env.pop('AURORA_SESSION_STATE',None)
            sp.run(['dbus-run-session','--','/usr/bin/python3',__file__,*sys.argv[1:3],'--inside'],env=env,check=True,timeout=60)
