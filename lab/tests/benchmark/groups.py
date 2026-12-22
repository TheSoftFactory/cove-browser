"""macOS read-only process counters for the requested browsers."""

import ctypes as C

import psutil

pidinfo = C.CDLL("/usr/lib/libproc.dylib").proc_pidinfo
pidinfo.argtypes = [C.c_int, C.c_int, C.c_uint64, C.c_void_p, C.c_int]
pidinfo.restype = C.c_int


def group(pid):
    ids = (C.c_uint64 * 8)()
    size = pidinfo(pid, 20, 0, C.byref(ids), C.sizeof(ids))
    return int(ids[0]) if size >= 8 else None


def members(host):
    root = group(host)
    if not root:
        raise RuntimeError("No app accounting group")
    result = {}
    for p in psutil.process_iter(["name"]):
        name = p.info.get("name", "") or ""
        if p.pid == host:
            role = "host"
        elif name.startswith("com.apple.WebKit."):
            role = name.split(".")[3]
        elif name.startswith("com.apple.Safari."):
            role = "Safari service"
        else:
            continue
        if group(p.pid) == root:
            result[p.pid] = role
    return result
