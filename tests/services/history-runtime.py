"""External clipboard owner + accessibility client; no Python import from the replacement."""
import gi
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import time

gi.require_version('Gtk','4.0')
from gi.repository import Gdk, Gio, GLib, Gtk
import pyatspi
Gtk.init()
clip=Gdk.Display.get_default().get_clipboard()
bus=Gio.bus_get_sync(Gio.BusType.SESSION,None)
name='org.aurora.Settings1'
path=Path(os.environ['XDG_STATE_HOME'])/'aurora/clipboard.json'

def config(on):
    def call(method,args):
        return bus.call_sync(name,'/org/aurora/Settings1',name,method,args,None,Gio.DBusCallFlags.NONE,4000,None).unpack()
    rev=call('Read',None)[0]
    call('Apply',GLib.Variant('(ss)',(rev,'[privacy]\nclipboard_entries=2\nclipboard_max_bytes=256\nclipboard_persist='+str(on).lower())))

def wait(pred,desc):
    end=time.monotonic()+8
    while time.monotonic()<end:
        ctx=GLib.MainContext.default()
        for _ in range(64):
            if not ctx.iteration(False):break
        if proc.poll() is not None:raise AssertionError('history exited')
        if result:=pred():return result
        time.sleep(.03)
    raise AssertionError(desc)

def node(label):
    for app in pyatspi.Registry.getDesktop(0):
        try:
            item=pyatspi.findDescendant(app,lambda n:n.name==label and n.getState().contains(pyatspi.STATE_SHOWING))
            if item:return item
        except (RuntimeError,LookupError):pass

def offer(value,private=False):
    providers=[Gdk.ContentProvider.new_for_bytes('text/plain;charset=utf-8',GLib.Bytes.new(value))]
    if private:providers.append(Gdk.ContentProvider.new_for_bytes('application/x-keepassxc',GLib.Bytes.new(b'1')))
    assert clip.set_content(Gdk.ContentProvider.new_union(providers));clip.get_display().flush()

def click(label):
    button=wait(lambda:node(label),label);assert button.queryAction().doAction(0)

def values():
    try:return [v for _,v in json.loads(path.read_text())]
    except FileNotFoundError:return []

config(False)
proc=sp.Popen([*json.loads(os.environ.get('AURORA_TEST_EXEC_PREFIX','[]')),sys.argv[1]],stdin=sp.DEVNULL)
try:
    def focus():
        r=sp.run([os.environ.get('AURORA_TEST_XDOTOOL','xdotool'),'search','--onlyvisible','--name','^Clipboard history$'],capture_output=True)
        if not r.returncode:sp.run([os.environ.get('AURORA_TEST_XDOTOOL','xdotool'),'windowfocus','--sync',r.stdout.splitlines()[-1]],check=True,timeout=3);return True
    wait(focus,'mapped window');wait(lambda:node('Keep current text'),'accessible Keep')
    offer(b'fixture');click('Keep current text');wait(lambda:node('Kept in history'),'explicit keep');assert not path.exists()
    config(True);wait(lambda:values()==['fixture'],'opt-in saves previous in-memory text')
    offer(b'private',True);click('Keep current text');wait(lambda:node('No eligible plain text selection'),'sensitive hint');assert values()==['fixture']
    offer(b'z'*257);click('Keep current text');wait(lambda:node('Too large to keep'),'bounded transfer')
    for value in ('second','fixture','third'):
        offer(value.encode());click('Keep current text');wait(lambda:values()[:1]==[value],'saved manual selection')
    assert values()==['third','fixture'] and path.stat().st_mode & 0o777 == 0o600
    proc.terminate();proc.wait(timeout=4)
    proc=sp.Popen([*json.loads(os.environ.get('AURORA_TEST_EXEC_PREFIX','[]')),sys.argv[1]],stdin=sp.DEVNULL);wait(focus,'reopened window')
    mime,text=json.loads(path.read_text())[0];offer(b'different owner text');click(text+' · '+mime)
    observed=[]
    def copied(c,res):observed.append(c.read_text_finish(res))
    # AT-SPI activation is dispatched asynchronously. Wait for the X11
    # ownership change before issuing the single external read; otherwise
    # GDK can legitimately return this test process's previous offer.
    wait(lambda:not clip.is_local(),'history claimed external selection')
    clip.read_text_async(None,copied);wait(lambda:observed and observed[0]==text,'restored selection ownership')
    click('Clear history');wait(lambda:not path.exists(),'erased persisted history')
finally:
    proc.terminate();proc.wait(timeout=4)
print('External clipboard/AT-SPI history contract passed:',Path(sys.argv[1]).name)
