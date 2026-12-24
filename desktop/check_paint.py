"""Check the color of a disposable loopback page inside its GPUI window.

Only compare the indicated points against a known test color. Never collect
a screenshot, a page title, typed input, or the colors of other windows.
"""
import ctypes as c
import sys

COLORS = {"next": 0x288C72, "private": 0x9346CB, "isolated": 0xB76328, "popup": 0x356DC5}
CASES = {"regular": "next", "private": "private", "fullscreen": "private",
         "restored": "isolated", "popup": "popup"}


def function(lib, name, result, *args):
    f = getattr(lib, name)
    f.argtypes = args
    f.restype = result
    return f


P, I, U = c.c_void_p, c.c_int, c.c_ulong
if sys.platform == "win32":
    import ctypes.wintypes as win
    user = c.windll.user32
    user.SetProcessDPIAware()
    foreground = function(user, "GetForegroundWindow", P)
    translate = function(user, "ClientToScreen", I, P, c.POINTER(win.POINT))
    acquire = function(user, "GetDC", P, P)
    release = function(user, "ReleaseDC", I, P, P)
    pixel = function(c.windll.gdi32, "GetPixel", U, P, I, I)
    parent = function(user, "GetAncestor", P, P, I)
    at = function(user, "WindowFromPoint", P, win.POINT)

    def color(window, x, y):
        point = win.POINT(x, y)
        if foreground() != window or not translate(window, c.byref(point)):
            return -1
        if parent(at(point), 2) != window:
            return -1
        dc = acquire(None)
        try:
            n = pixel(dc, point.x, point.y)
            if n == 0xFFFFFFFF:
                return -1
            return (n & 255) << 16 | n & 0xFF00 | n >> 16 & 255
        finally:
            release(None, dc)
else:
    x11 = c.CDLL("libX11.so.6")
    connect = function(x11, "XOpenDisplay", P, c.c_char_p)
    image = function(x11, "XGetImage", P, P, U, I, I, I, I, U, I)
    pixel = function(x11, "XGetPixel", U, P, I, I)
    destroy = function(x11, "XDestroyImage", I, P)
    display = connect(None)
    if not display:
        raise RuntimeError("No X11 display for the loopback paint test")

    def color(window, x, y):
        sample = image(display, window, x, y, 1, 1, U(-1), 2)
        if not sample:
            return -1
        try:
            return pixel(sample, 0, 0) & 0xFFFFFF
        finally:
            destroy(sample)


def sample(path, passed):
    try:
        parts = path.read_text().split()
    except FileNotFoundError:
        return
    if len(parts) != 6 or parts[0] not in CASES or parts[0] in passed:
        return
    case = parts[0]
    window, left, top, width, height = map(int, parts[1:])
    if not window or left < 20 or top < 10 or width < 200 or height < 100:
        return
    expected = COLORS[CASES[case]]
    points = [(left + width//2, top + 5), (left + width//2, top + 96),
              (left + width//2, top - 6), (left - 15, top + 96)]
    match = []
    for x, y in points:
        value = color(window, x, y)
        if value < 0:
            print("Awaiting foreground window",case,flush=True)
            return
        match.append(all(abs((value >> s & 255) - (expected >> s & 255)) <= 6 for s in (0,8,16)))
    if match == [True, True, False, False]:
        print("PASS document at GPUI boundary", case, flush=True)
        passed.add(case)
    else:
        print('Awaiting paint', case, match, flush=True)
