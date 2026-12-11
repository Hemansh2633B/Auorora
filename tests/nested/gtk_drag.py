"""Separate real GTK3 XDG roles, source and destination of a MIME text drag."""
import sys
import gi
gi.require_version('Gtk','3.0')
gi.require_version('Gdk','3.0')
from gi.repository import Gdk, Gtk

source=sys.argv[1]=='source'
window=Gtk.Window()
window.set_decorated(False)
window.set_default_size(128 if source else 190,96)
box=Gtk.EventBox()
window.add(box)
color=Gdk.RGBA();color.parse('#2473b9' if source else '#e58b32')
box.override_background_color(Gtk.StateFlags.NORMAL,color)
targets=[Gtk.TargetEntry.new('text/plain;charset=utf-8',0,0)]
if source:
    box.drag_source_set(Gdk.ModifierType.BUTTON1_MASK,targets,Gdk.DragAction.COPY)
    box.connect('drag-begin',lambda *_: print('begin',flush=True))
    box.connect('drag-end',lambda *_: print('end',flush=True))
    box.connect('drag-data-get',lambda _,ctx,data,i,t: data.set_text('Synthetic drag',-1))
else:
    box.add_events(Gdk.EventMask.BUTTON_PRESS_MASK)
    box.connect('button-press-event',lambda *_:print('click',flush=True) or False)
    box.drag_dest_set(Gtk.DestDefaults.ALL,targets,Gdk.DragAction.COPY)
    def received(_,ctx,x,y,data,info,t):
        if data.get_text()=='Synthetic drag':print('received',flush=True)
    box.connect('drag-data-received',received)
    box.connect('drag-motion',lambda *_: print('over',flush=True) or False)
window.show_all();Gtk.main()
