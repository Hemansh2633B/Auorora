"""Frame pixels anchor coordinates; verify accepted drop and Escape cancellation."""
import os
from pathlib import Path
import signal
import subprocess as sp
import sys
from PIL import ImageGrab


def run(stack,work,binary,runtime,start,until):
    comp,_=start(stack,'drag-server',[binary],os.environ.copy())
    ws=until('drag display',lambda:next((p for p in runtime.glob('wayland-*') if p.is_socket()),None),comp)
    def host(*args):sp.run(['xdotool',*map(str,args)],check=True,timeout=4)
    host('search','--onlyvisible','--name','^Smithay$','windowfocus','--sync')
    env=dict(os.environ,GDK_BACKEND='wayland',WAYLAND_DISPLAY=ws.name)
    probe=Path(__file__).with_name('gtk_drag.py')
    def pixel(x,y):return ImageGrab.grab().convert('RGB').getpixel((x,y))
    src,a=start(stack,'drag-source',[sys.executable,probe,'source'],env)
    until('source pixels',lambda:pixel(45,45)==(36,115,185),src)
    dst,b=start(stack,'drag-target',[sys.executable,probe,'target'],env)
    until('destination pixels',lambda:pixel(205,110)==(229,139,50),dst)
    for number in (1,2,3):
        before=b.stat().st_size
        host('mousemove',45,45,'mousedown',1,'sleep','.08','mousemove',61,48)
        until('source initiated drag',lambda:a.read_text().count('begin')>=number,src)
        host('mousemove',205,110,'sleep','.05','mousemove',209,110)
        until('target negotiated drag',lambda:b'over' in b.read_bytes()[before:],dst)
        if number==3:
            src.kill();src.wait(timeout=3)
            host('mouseup',1,'mousemove',215,115,'click',1)
            until('destination accepts normal input after drag source death',lambda:b'click' in b.read_bytes()[before:],dst)
            break
        if number==2:host('key','Escape')
        host('mouseup',1)
        until('source released drag',lambda:a.read_text().count('end')>=number,src)
        if number==1:until('drop transferred text',lambda:'received' in b.read_text(),dst)
    assert b.read_text().count('received')==1
    comp.send_signal(signal.SIGINT);assert comp.wait(timeout=5)==0
