"""macOS matched CPU comparison. Supply two release executable paths."""
import argparse
import json
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import threading
import time

from benchmark import Handler, ThreadingHTTPServer


def counters(host=None):
    # No command arguments, page identities or process IDs in saved output.
    by_pid = {}
    lines = subprocess.check_output(["ps", "-axo", "pid=,rss=,time=,comm="], text=True)
    for line in lines.splitlines():
        fields = line.split(None, 3)
        if len(fields) != 4:
            continue
        pid, rss, cpu, name = fields
        if int(pid) == host:
            role = "host"
        elif "com.apple.WebKit." in name:
            role = next((key for key in ("WebContent", "Networking", "GPU")
                         if "com.apple.WebKit." + key in name), "other")
        else:
            continue
        days, _, clock = cpu.rpartition("-")
        seconds = 86400 * int(days or 0) + sum(
            float(x) * 60**i for i, x in enumerate(reversed(clock.split(":"))))
        by_pid[int(pid)] = role, seconds, int(rss) / 1024
    return time.monotonic(), by_pid


def trial(executable, tabs, animated, startup=False):
    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server, tempfile.TemporaryDirectory() as directory:
        server.ready, server.fps = {}, []
        threading.Thread(target=server.serve_forever, daemon=True).start()
        urls = [f"http://127.0.0.1:{server.server_port}/{i}" + ("?active" if animated else "")
                for i in range(tabs)]
        _, before = counters()
        home = Path(directory).resolve() / "test"
        start = time.monotonic()
        app = subprocess.Popen([executable, *urls], env=dict(os.environ, COVE_PROFILE=str(home)),
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            while len(server.ready) != tabs:
                if time.monotonic() - start > 30 or app.poll() is not None:
                    raise RuntimeError("Could not load every test tab")
                time.sleep(.03)
            time.sleep(3)
            t0, first = counters(app.pid)
            time.sleep(5)
            t1, mid = counters(app.pid)
            if not startup:
                time.sleep(12)
            t2, last = counters(app.pid)
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(10)
            server.shutdown()
        time.sleep(1.5)
        _, after = counters()
        pids = (first.keys() & mid.keys() & last.keys()) - before.keys() - after.keys()
        if app.pid not in pids:
            raise RuntimeError("Browser host absent")
        roles = [last[p][0] for p in pids]
        counts = {r: roles.count(r) for r in sorted(set(roles))}

        if startup:
            # Include the entire launch in a second experiment. Report CPU
            # milliseconds so time shifted between sample windows still counts.
            def elapsed(snapshot):
                result = {role: round(1000 * sum(snapshot[p][1] for p in pids
                                              if snapshot[p][0] == role)) for role in counts}
                return dict(result, total=sum(result.values()))
            return dict(tabs=tabs, counts=counts, startup_ms=elapsed(first),
                        through_early_ms=elapsed(mid), elapsed_ms=round(1000 * (t1 - start)))

        def usage(a, b, duration):
            result = {}
            for role in counts:
                delta = sum(b[p][1] - a[p][1] for p in pids if b[p][0] == role)
                result[role] = round(100 * delta / duration, 3)
            return dict(result, total=round(sum(result.values()), 3))

        return dict(tabs=tabs, animated=animated, counts=counts,
                    rss=round(sum(last[p][2] for p in pids), 1),
                    ready_ms=round((max(t for t, _ in server.ready.values()) - start) * 1000),
                    fps=round(statistics.median(server.fps), 1) if server.fps else None,
                    early=usage(first, mid, t1 - t0), settled=usage(mid, last, t2 - t1),
                    full=usage(first, last, t2 - t0))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executables", type=Path, nargs=2)
    parser.add_argument("--pairs", type=int, default=4)
    parser.add_argument("--workload", choices=["both", "idle", "active"], default="both")
    parser.add_argument("--startup", action="store_true",
                        help="Count process CPU milliseconds from launch to 3 and 8 s after readiness")
    args = parser.parse_args()
    if args.pairs < 1:
        parser.error("--pairs must be positive")
    for pair in range(args.pairs):
        for active in [False, True]:
            if args.workload != "both" and active != (args.workload == "active"):
                continue
            for side in ((1, 0) if pair % 2 else (0, 1)):
                row = trial(args.executables[side].resolve(), 1 if active else 10, active, args.startup)
                print(json.dumps(dict(row, pair=pair+1, build="AB"[side])), flush=True)
