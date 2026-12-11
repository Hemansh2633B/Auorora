"""Controlled ICCCM selection owner. Force INCR, regardless of X server request size."""
from Xlib import X, Xatom, display, protocol

conn = display.Display()
root = conn.screen().root
win = root.create_window(0,0,1,1,0,0,X.InputOnly,X.CopyFromParent)
clip, targets, incr, utf, mime = map(conn.intern_atom, ('CLIPBOARD','TARGETS','INCR','UTF8_STRING','text/plain;charset=utf-8'))
win.set_selection_owner(clip,X.CurrentTime)
conn.sync()
assert conn.get_selection_owner(clip).id == win.id
print('owner ready',flush=True)
transfer = None
chunk = b'0123456789abcdef' * 1024
while True:
    e=conn.next_event()
    if e.type==X.SelectionRequest:
        prop=e.property or e.target
        if e.target==targets:
            e.requestor.change_property(prop,Xatom.ATOM,32,[targets,utf,mime])
        elif e.target in (utf,mime) and transfer is None:
            e.requestor.change_attributes(event_mask=X.PropertyChangeMask|X.StructureNotifyMask)
            e.requestor.change_property(prop,incr,32,[64*len(chunk)])
            transfer=(e.requestor,prop,e.target,0)
        else: prop=X.NONE
        e.requestor.send_event(protocol.event.SelectionNotify(time=e.time,requestor=e.requestor,
            selection=e.selection,target=e.target,property=prop))
    elif e.type==X.DestroyNotify and transfer and e.window.id==transfer[0].id:
        transfer=None
    elif e.type==X.PropertyNotify and transfer and e.state==X.PropertyDelete:
        dest,prop,target,n=transfer
        if e.window.id==dest.id and e.atom==prop:
            dest.change_property(prop,target,8,chunk if n<64 else b'')
            transfer=(dest,prop,target,n+1) if n<64 else None
            if transfer is None: print('completed 64 chunks',flush=True)
    elif e.type==X.SelectionClear: break
    conn.flush()
