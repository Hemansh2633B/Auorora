"""Drive real GTK field bindings through the revisioned service on a private profile."""
from pathlib import Path
import os
import runpy
import sys
import time
import tomllib

from gi.repository import GLib
root = Path(__file__).resolve().parents[2] / 'services/settings'
sys.path.insert(0, str(root))
ui = runpy.run_path(str(root/'aurora-settings'))['Settings']()
ctx = GLib.MainContext.default()


def wait(predicate):
    deadline = time.monotonic() + 7
    while time.monotonic() < deadline:
        for _ in range(32):
            if not ctx.iteration(False):
                break
        if predicate():
            return
        time.sleep(.01)
    raise AssertionError('settings window did not finish the transaction')


def setter(key):
    return next(put for _, name, _, _, put in ui.inputs if name == key)


wait(lambda: ui.rev and not ui.busy)
# Query the actual accessibility objects rather than matching visible labels.
from gi.repository import Atk, Gtk
keyboard=ui.pages['Keyboard']
tabs=keyboard.get_ancestor(Gtk.Notebook)
tabs.set_current_page(tabs.page_num(keyboard.get_ancestor(Gtk.ScrolledWindow)))
access=ui.window.get_accessible()
def tree(node):
    yield node
    for i in range(node.get_n_accessible_children()):
        child=node.ref_accessible_child(i)
        if child is not None: yield from tree(child)
wait(lambda:any(n.get_name()=='Open launcher' and n.ref_state_set().contains_state(Atk.StateType.EDITABLE) for n in tree(access)))
old = ui.rev
setter('default_workspace_count')(4)
setter('launcher')('mod+return')
ui.save()
wait(lambda: ui.rev != old and not ui.busy)
path = Path(os.environ['XDG_CONFIG_HOME'])/'aurora/config.toml'
data = path.read_bytes()
profile = tomllib.loads(data.decode())
assert profile['window_management']['default_workspace_count'] == 4
assert profile['keybindings']['bindings']['launcher'] == 'mod+return'
setter('launcher')('mod+f')  # conflicts with fullscreen; do not mutate authoritative data
ui.save()
wait(lambda: not ui.busy and 'Rejected' in ui.note.get_text())
assert path.read_bytes() == data
ui.read(); wait(lambda: not ui.busy)
assert next(get() for _, key, _, get, _ in ui.inputs if key == 'launcher') == 'mod+return'
ui.mixer.close()
print('GTK workspace and shortcut editing, conflict rejection and reload passed')
