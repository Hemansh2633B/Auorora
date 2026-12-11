"""Additional commands for the v3 native XDG probe. Coordinates refer to Xvfb pixels."""
import os
import re
from pathlib import Path
import subprocess
import time


samples = []


def record(*parts):
    samples.append(' '.join(map(str, parts)))


def pss(pid):
    fields = Path(f'/proc/{pid}/smaps_rollup').read_text().splitlines()
    return int(next(s for s in fields if s.startswith('Pss:')).split()[1])


def cpu(pid):
    stat = Path(f'/proc/{pid}/stat').read_text().rsplit(')', 1)[1].split()
    return (int(stat[11]) + int(stat[12])) / os.sysconf('SC_CLK_TCK')


def mouse(*args):
    subprocess.run(['xdotool', *map(str, args)], check=True, timeout=8)


def run(pid, command, pixels, log, wait, assert_quiescent):
    pink, green = (222, 49, 114), (33, 179, 84)
    blue, amber = (33, 52, 223), (255, 188, 17)
    command('o')
    wait('paint extends beyond declared window geometry', lambda: pixels(27, 29, pink))
    mouse('mousemove', 45, 45, 'click', 1)
    command('g')
    wait('popup relative to parent', lambda: pixels(52, 49, blue) and pixels(48, 46, pink))
    command('n')
    wait('nested over parent popup', lambda: log.read_text().count('popup frame') >= 2 and pixels(62, 57, amber) and pixels(52, 49, blue))
    assert_quiescent()
    record('two_popups_pss_kib', pss(pid))
    command('t')
    wait('reposition token and nested tree follow', lambda: 'repositioned 73' in log.read_text()
         and pixels(114, 60, blue) and pixels(124, 68, amber) and pixels(52, 49, pink))
    mouse('mousemove', 600, 600, 'click', 1)
    wait('outside click dismisses both live popup resources', lambda: 'popup done 0' in log.read_text()
         and 'popup done 1' in log.read_text() and pixels(114, 60, pink))
    command('d')
    before = log.stat().st_size
    command('v')
    wait('invalid serial dismissed without mapping', lambda: 'popup done 0' in log.read_text()[before:]
         and 'popup geometry' not in log.read_text()[before:])
    command('dOI')

    # Abort one live move by moving X11 keyboard focus off the Winit window.
    root = re.search(r'Window id: (0x[0-9a-f]+)', subprocess.check_output(
        ['xwininfo', '-root'], text=True))[1]
    mouse('mousemove', 45, 45, 'keydown', 'Super_L', 'mousedown', 1,
          'sleep', '.05', 'mousemove', 80, 75)
    wait('in-flight move', lambda: pixels(80, 75, pink) and not pixels(45, 45, pink))
    mouse('windowfocus', root, 'mouseup', 1, 'keyup', 'Super_L')
    wait('blur cancels move at press geometry', lambda: pixels(45, 45, pink))
    mouse('search', '--onlyvisible', '--name', '^Smithay$', 'windowfocus', '--sync')
    command('p')
    wait('transient before move', lambda: pixels(52, 49, blue))

    def drag(label, origin, delta, button, modifier):
        mouse('mousemove', *origin)
        if modifier:
            mouse('keydown', 'Super_L')
        before = cpu(pid), time.monotonic(), log.read_text().count('configure ')
        args = ['mousedown', button, 'sleep', '.1']
        for n in range(1, 21):
            args.extend(['mousemove', origin[0]+delta[0]*n//20, origin[1]+delta[1]*n//20, 'sleep', '.035'])
        mouse(*args, 'mouseup', button)
        if modifier:
            mouse('keyup', 'Super_L')
        dt = time.monotonic()-before[1]
        record(f'{label}: {100*(cpu(pid)-before[0])/dt:.1f}% CPU, '
              f'{(log.read_text().count("configure ")-before[2])/dt:.1f} configures/s over {dt:.2f}s')

    drag('move', (50, 50), (100, 60), 1, True)
    wait('modifier move', lambda: pixels(134, 94, pink) and not pixels(45, 45, pink))
    wait('popup follows dragged parent', lambda: pixels(152, 109, blue))
    command('d')
    drag('resize', (254, 182), (72, 44), 3, True)
    wait('modifier southeast resize', lambda: pixels(330, 230, green) and not pixels(332, 232, green))
    command('a')
    wait('arm client move', lambda: 'armed move' in log.read_text())
    drag('xdg_move', (150, 110), (20, 20), 1, False)
    wait('client move', lambda: pixels(154, 114, pink) and not pixels(134, 94, pink))
    command('b')
    wait('arm client resize', lambda: 'armed resize' in log.read_text())
    drag('xdg_resize', (160, 120), (-20, -12), 1, False)
    wait('client northwest resize anchored opposite', lambda: pixels(133, 101, pink) and pixels(351, 251, green))

    def mode(c, event, fullscreen):
        before = log.stat().st_size
        command(c)
        wait(event, lambda: event in log.read_text()[before:] and pixels(2, 2, pink) == fullscreen
             and pixels(1278, 798, green) == fullscreen)
    mode('M', 'mode 0 1', True)
    mode('F', 'mode 1 1', True)
    command('p')
    wait('popup on fullscreen window', lambda: pixels(20, 17, blue))
    command('e')
    wait('flip horizontally and slide vertically inside output', lambda: pixels(1215, 748, blue))
    command('S')
    wait('resize popup to remaining two by five pixels', lambda: 'popup geometry 1278 795 2 5' in log.read_text()
         and pixels(1279, 799, blue) and not pixels(1277, 799, blue))
    command('d')
    mode('f', 'mode 0 1', True)
    mode('z', 'mode 0 0', False)
    wait('restore floating rectangle', lambda: pixels(133, 101, pink) and pixels(351, 251, green))
    mouse('mousemove', 140, 110, 'click', 1)
    command('g')
    wait('grabbed popup before parent destruction', lambda: pixels(152, 117, blue))
    before = log.stat().st_size
    command('X')
    wait('destroy parent role while popup still exists', lambda: 'popup done 0' in log.read_text()[before:]
         and not pixels(152, 117, blue) and not pixels(133, 101, pink))
