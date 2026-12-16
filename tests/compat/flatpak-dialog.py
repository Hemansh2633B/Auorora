"""Drive only the host chooser; the sandbox has no display, home or network grant."""
import os
from pathlib import Path
import subprocess as sp
import sys
import time

path = Path(os.environ['HOME'], 'private-document.txt')
path.write_bytes(b'Aurora portal fixture\n')
for mode in ('cancel', 'open'):
    with sp.Popen(['flatpak', 'run', '--env=AURORA_DENIED_PATH='+str(path), sys.argv[1], mode]) as p:
        try:
            end = time.monotonic() + 12
            while time.monotonic() < end and p.poll() is None:
                window = sp.run(['xdotool', 'search', '--onlyvisible', '--name', '^Aurora — Open file$'], capture_output=True)
                if window.returncode == 0:
                    break
                time.sleep(.05)
            else:
                raise AssertionError('sandbox did not open a mapped host chooser')
            def xd(*args):
                sp.run(['xdotool', *args], check=True, timeout=4)
            xd('windowfocus', '--sync', window.stdout.splitlines()[-1])
            if mode == 'cancel':
                xd('key', 'Escape')
            else:
                xd('key', 'ctrl+l')
                xd('type', '--delay', '5', str(path))
                xd('key', 'Return')
            assert p.wait(timeout=15) == 0, mode
        finally:
            if p.poll() is None:
                p.kill()
print('PASS: real Flatpak denied ungranted path, cancellation and authorized document read')
