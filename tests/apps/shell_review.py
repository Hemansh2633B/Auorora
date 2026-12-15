"""GTK-shell-only contract, run under session.py's private bus and Xvfb."""
import os
import signal
from pathlib import Path
from PIL import ImageGrab


def run(wait, named, node, key, type_text, supervisor, descendants, out):
    import pyatspi

    def panels():
        # Only top-levels owned by the panel client. Don't count desktop entries
        # or windows of unrelated clients with similar accessible names.
        return [w for a in pyatspi.Registry.getDesktop(0) for w in a
                if w and w.name == 'Aurora panel' and
                w.getState().contains(pyatspi.STATE_SHOWING)]

    wait(lambda: len(panels()) == 2, 'two accessible panel windows')
    wait(lambda: node(lambda n: n.name == 'Applications' and
                      n.getRole() == pyatspi.ROLE_PUSH_BUTTON), 'Applications button')
    key('Super_L+F10')
    wait(lambda: node(lambda n: n.name == 'Applications' and
                      n.getState().contains(pyatspi.STATE_FOCUSED)), 'keyboard focus enters panel')
    key('Tab')
    wait(lambda: node(lambda n: n.getState().contains(pyatspi.STATE_FOCUSED) and
                      n.name != 'Applications'), 'panel focus advances')
    key('Escape')
    def visible_panels():
        # AT-SPI publication can precede the first GTK frame. Each half must
        # independently contain glyphs/controls, not just the compositor clear.
        frame = ImageGrab.grab().convert('RGB')
        w, _ = frame.size
        return frame if all(frame.crop((x+4, 2, x+w//3, 31)).getcolors(4) is None
                            for x in (0, w//2)) else None
    wait(visible_panels, 'rendered panel pixels on both outputs').save(out / 'gtk-panels.png')
    key('Super_L+d')
    wait(lambda: node(lambda n: n.getRole() in (pyatspi.ROLE_TEXT, pyatspi.ROLE_ENTRY) and n.getState().contains(pyatspi.STATE_FOCUSED)), 'launcher search has keyboard focus')
    type_text('Aurora Terminal')
    wait(lambda: named('Aurora Terminal'), 'search result by accessible name')
    ImageGrab.grab().save(out / 'gtk-launcher.png')
    key('Return')
    wait(lambda: named('New tab'), 'launched Terminal window')
    key('alt+Tab')
    wait(lambda: named('Switch windows'), 'task chooser opened')
    wait(lambda: node(lambda n: 'Terminal' in n.name and ' · ' in n.name), 'task identity')
    ImageGrab.grab().save(out / 'gtk-switcher.png')
    key('Escape')
    wait(lambda: not named('Switch windows'), 'task chooser dismissed')
    # Verify input actually returns to the pre-existing PTY.
    marker = Path.home() / 'restored'
    type_text(': > ~/restored'); key('Return')
    wait(marker.exists, 'restored PTY keyboard focus')
    key('Super_L+Shift_L+o'); wait(lambda: len(panels()) == 1, 'removed panel')
    key('Super_L+Shift_L+o'); wait(lambda: len(panels()) == 2, 'recreated panel')
    def shell_pid():
        for pid in descendants(supervisor.pid):
            try:
                if Path(os.readlink(f'/proc/{pid}/exe')).name == 'aurora-gtk-shell':
                    return pid
            except (FileNotFoundError, PermissionError):
                pass
    pid = wait(shell_pid, 'GTK shell PID')
    os.kill(pid, signal.SIGTERM)
    wait(lambda: shell_pid() not in (None, pid) and len(panels()) == 2,
         'supervised GTK panel replacement')
    assert named('New tab')
    print('GTK panel, launcher, task chooser, focus, reconnect and shell restart passed')
