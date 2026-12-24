"""macOS kernel process counters. No titles or process arguments are read here."""

import ctypes as C
from collections import Counter


class Usage(C.Structure):
    _fields_ = [("uuid", C.c_uint8 * 16)] + [
        (name, C.c_uint64)
        for name in (
            "user",
            "system",
            "idle_wakeups",
            "interrupt_wakeups",
            "pageins",
            "wired",
            "resident",
            "footprint",
            "start",
            "exit",
            "child_user",
            "child_system",
            "child_idle",
            "child_interrupt",
            "child_pageins",
            "child_elapsed",
            "bytes_read",
            "bytes_written",
        )
    ]


resource = C.CDLL("/usr/lib/libproc.dylib").proc_pid_rusage
resource.argtypes = [C.c_int, C.c_int, C.POINTER(Usage)]
resource.restype = C.c_int


def detail(snapshot):
    footprints = Counter()
    resident = Counter()
    host_wakes = None
    missing = 0
    for pid, (role, cpu, rss) in snapshot[1].items():
        item = Usage()
        resident[role] += rss
        if resource(pid, 2, C.byref(item)):
            missing += 1
            continue
        if role == "host":
            host_wakes = item.interrupt_wakeups
        footprints[role] += item.footprint / 1048576
    return {
        "footprint_mib": round(sum(footprints.values()), 2) if not missing else None,
        "host_wakes": host_wakes,
        "missing": missing,
        "footprint_roles": {k: round(v, 2) for k, v in footprints.items()},
        "rss_roles": {k: round(v, 2) for k, v in resident.items()},
    }
