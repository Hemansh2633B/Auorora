"""Read an actual ICCCM INCR response; a second invocation tests recovery after early exit."""
import sys
from Xlib import X, display

conn=display.Display()
w=conn.screen().root.create_window(0,0,1,1,0,0,X.InputOnly,X.CopyFromParent,event_mask=X.PropertyChangeMask)
clip,target,prop,incr=map(conn.intern_atom,('CLIPBOARD','UTF8_STRING','AURORA_TEST_TRANSFER','INCR'))
w.convert_selection(clip,target,prop,X.CurrentTime);conn.flush()
started=False; total=0;expected=20*1024*1024
while True:
    event=conn.next_event()
    if event.type==X.SelectionNotify:
        assert not started and event.property==prop
        header=w.get_full_property(prop,X.AnyPropertyType)
        assert header is not None and header.property_type==incr and header.value[0]==expected
        if sys.argv[1]=='disconnect':
            conn.close(); print('disconnected before first ACK',flush=True);break
        started=True;w.delete_property(prop);conn.flush()
    elif started and event.type==X.PropertyNotify and event.atom==prop and event.state==X.PropertyNewValue:
        part=w.get_full_property(prop,X.AnyPropertyType)
        assert part.property_type==target and part.format==8
        data=part.value;total+=len(data)
        assert total<=expected and data.count(b'Z')==len(data)
        w.delete_property(prop);conn.flush()
        if not data:
            assert total==expected
            print('reverse INCR verified',flush=True);break
