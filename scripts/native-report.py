#!/usr/bin/env python3
"""Summarize private opt-in evidence. No EDID, addresses, input names or raw key events."""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import subprocess


def query(*args):
    try:
        r = subprocess.run(args, capture_output=True, text=True, timeout=3)
        return r.stdout.strip() if r.returncode == 0 else None
    except (OSError, subprocess.TimeoutExpired):
        return None


def inventory():
    drm = Path('/sys/class/drm')
    cards = [p for p in drm.glob('card*') if re.fullmatch(r'card\d+', p.name)]
    connectors = {}
    for status in drm.glob('card*-*/status'):
        try:
            connectors[status.parent.name] = {'status': status.read_text().strip(),
                'modes': (status.parent/'modes').read_text().splitlines()[:128]}
        except OSError:
            connectors[status.parent.name] = {'status':'unavailable'}
    session = os.environ.get('XDG_SESSION_ID')
    return {'schema':1,'kernel':platform.release(), 'distribution':platform.freedesktop_os_release().get('PRETTY_NAME'),
            'mesa_rpm':query('rpm','-q','mesa-libEGL'), 'seat_provider_requested':os.environ.get('LIBSEAT_BACKEND','auto'),
            'login_active':query('loginctl','show-session',session,'-p','Active','--value') if session else None,
            'cards':{p.name:{k:v for k,v in [line.split('=',1) for line in (p/'device/uevent').read_text().splitlines() if '=' in line] if k in ('DRIVER','PCI_ID')} for p in cards if (p/'device/uevent').is_file()},
            'connectors':connectors, 'connected_count':sum(c['status']=='connected' for c in connectors.values()),
            'input_event_count':len(list(Path('/sys/class/input').glob('event*')))}


def summarize(directory, rc):
    report = inventory()
    report['checks'] = {k:'NOT RUN' for k in ('startup','shutdown','visible_pixels','input','hotplug','preview_rollback','seat_resume','suspend_resume')}
    if rc is not None:
        log = directory/'compositor.log'
        ready = False; intervals=[]; selected={}; submissions=0
        if log.exists():
            with log.open(errors='replace') as f:
                for line in f:
                    ready |= bool(re.match(r'^AURORA_READY=wayland-\d+',line))
                    line=re.sub(r'\x1b\[[0-9;]*m','',line)
                    if m:=re.search(r'kernel_flip_interval_us=(\d+)',line):
                        if len(intervals)<4096: intervals.append(int(m[1]))
                    if 'queued KMS frame' in line: submissions+=1
                    if 'physical output enabled' in line:
                        name=re.search(r'connector=(\S+)',line)
                        mode=re.search(r'width_px=(\d+).*height_px=(\d+).*refresh_mhz=(\d+)',line)
                        if name and mode:selected[name[1]]=list(map(int,mode.groups()))
        report.update(supervisor_exit=rc,submitted_frames=submissions,first_flip_intervals_us=intervals,observed_enabled_modes=selected,
                      resources_file='resources.log' if (directory/'resources.log').exists() else None)
        report['checks'].update(startup='PASS' if ready else 'FAIL', shutdown=('PASS' if rc==0 else 'FAIL') if ready else 'NOT RUN')
    return report

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--directory',type=Path,default=Path('.'));parser.add_argument('--exit-code',type=int)
    args=parser.parse_args();print(json.dumps(summarize(args.directory,args.exit_code),indent=2))
