"""Read back a real VLC playback transition, not just a D-Bus method reply."""
import os
from pathlib import Path
import socket
import subprocess as sp
import sys
import tempfile
import time
import wave
from gi.repository import Gio, GLib

bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

def wait(check):
    end = time.monotonic()+8
    while time.monotonic()<end:
        try:
            if value := check(): return value
        except GLib.Error:
            pass
        time.sleep(.05)
    raise AssertionError('expected MPRIS player state did not arrive')

def call(name,path,iface,method,args=None):
    return bus.call_sync(name,path,iface,method,args,None,Gio.DBusCallFlags.NO_AUTO_START,1000,None).unpack()[0]

with tempfile.TemporaryDirectory() as home:
    track = Path(home,'sample.wav')
    with wave.open(str(track),'wb') as audio:
        audio.setparams((1,2,8000,0,'NONE','not compressed'))
        audio.writeframes(b'\0\0'*(8000*30))
    env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=home+'/config', XDG_CACHE_HOME=home+'/cache')
    with sp.Popen(['vlc','--ignore-config','-I','dummy','--extraintf=dbus','--aout=dummy','--vout=dummy',str(track)],env=env) as vlc:
        try:
            name=wait(lambda:next((s for s in call('org.freedesktop.DBus','/org/freedesktop/DBus','org.freedesktop.DBus','ListNames') if s.startswith('org.mpris.MediaPlayer2.vlc')),None))
            def state():
                return call(name,'/org/mpris/MediaPlayer2','org.freedesktop.DBus.Properties','Get',GLib.Variant('(ss)',('org.mpris.MediaPlayer2.Player','PlaybackStatus')))
            wait(lambda:state()=='Playing')
            a,b=socket.socketpair()
            with a,b,sp.Popen([sys.argv[1]],stdin=b,env=env) as worker:
                a.settimeout(5)
                try:
                    for command,expected in [('media_pause','Paused'),('media_play','Playing')]:
                        a.sendall((command+'\nfixture').encode().ljust(96,b'\0')); assert a.recv(1)==b'\x01'
                        wait(lambda:state()==expected)
                finally:
                    a.shutdown(socket.SHUT_WR)
                    worker.wait(timeout=4)
        finally:
            vlc.terminate(); vlc.wait(timeout=5)
print('PASS: packaged VLC reported Playing, Paused and resumed Playing')
