"""Emit one actual Super+F10 chord on the private Xvfb host (not a shell RPC)."""

import ctypes as C


def panel_chord():
    x = C.CDLL("libX11.so.6")
    test = C.CDLL("libXtst.so.6")
    ptr = C.c_void_p
    x.XOpenDisplay.argtypes = [C.c_char_p]
    x.XOpenDisplay.restype = ptr
    x.XKeysymToKeycode.argtypes = [ptr, C.c_ulong]
    x.XKeysymToKeycode.restype = C.c_ubyte
    x.XkbKeycodeToKeysym.argtypes = [ptr, C.c_uint, C.c_int, C.c_int]
    x.XkbKeycodeToKeysym.restype = C.c_ulong
    x.XSync.argtypes = [ptr, C.c_int]
    x.XCloseDisplay.argtypes = [ptr]
    test.XTestFakeKeyEvent.argtypes = [ptr, C.c_uint, C.c_int, C.c_ulong]
    display = x.XOpenDisplay(None)
    if not display:
        raise RuntimeError("cannot open private X host")
    try:
        codes = []
        for sym in (0xFFEB, 0xFFC7):
            code = x.XKeysymToKeycode(display, sym)
            assert (
                code and x.XkbKeycodeToKeysym(display, code, 0, 0) == sym
            ), "fixture needs level-zero Super_L and F10"
            codes.append(code)
        for code, down in [(codes[0], 1), (codes[1], 1), (codes[1], 0), (codes[0], 0)]:
            assert test.XTestFakeKeyEvent(display, code, down, 12)
        x.XSync(display, 0)
    finally:
        x.XCloseDisplay(display)
