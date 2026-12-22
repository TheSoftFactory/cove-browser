"""Warm ten-page trial. Only disposable app profiles are queried for test page titles."""

import json
import os
import secrets
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from collections import Counter
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import psutil
from groups import members
from metrics import detail

work = Path(__file__).resolve().parent


def app(build):
    bundle = Path(os.environ[{"cove": "COVE_APP", "lab": "LAB_APP"}[build]]).resolve()
    exe = bundle / "Contents" / "MacOS" / ("cove" if build == "cove" else "cove-lab")
    if not exe.is_file():
        raise FileNotFoundError(exe)
    return str(exe)


def tree(pid):
    if sys.argv[1] != "lab":
        return members(pid)
    root = psutil.Process(pid)
    result = {pid: "host"}
    for child in root.children(recursive=True):
        try:
            name = child.name()
            role = (
                "GPUI"
                if name == "cove-lab"
                else (
                    "Renderer"
                    if "Renderer" in name
                    else "GPU"
                    if "GPU" in name
                    else "Helper"
                )
            )
            result[child.pid] = role
        except psutil.NoSuchProcess:
            pass
    return result


details = []
urls = (work / "urls.txt").read_text().splitlines()
assert len(set(urls)) == len(urls) == 10 and all(u.startswith("https://") for u in urls)


def sample(pid):
    a = {}
    for key, role in tree(pid).items():
        try:
            p = psutil.Process(key)
            a[key] = (role, sum(p.cpu_times()[:2]), p.memory_info().rss / 1048576)
        except (psutil.NoSuchProcess, psutil.ZombieProcess):
            pass
    if pid not in a:
        raise RuntimeError("host exited")
    snap = time.monotonic(), a
    details.append(detail(snap))
    return snap


def mem(s):
    roles = Counter(q[0] for q in s[1].values())
    return {"rss_mib": round(sum(q[2] for q in s[1].values()), 1), "hosts": roles}


def usage(start, end):
    a, p = start
    b, q = end
    roles = Counter()
    for k, v in q.items():
        change = v[1] - (p[k][1] if k in p else 0)
        roles[v[0]] += change
    return {
        "total": round(sum(roles.values()) * 100 / (b - a), 3),
        "elapsed": round(b - a, 3),
        "roles": {k: round(v * 100 / (b - a), 3) for k, v in roles.items()},
        "departed": len(p.keys() - q.keys()),
    }


class Redirect(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        s = self.server
        if self.path not in s.routes or self.headers.get("Host") != s.authority:
            self.send_error(404)
            return
        index = s.routes[self.path]
        s.hits.setdefault(index, time.monotonic())
        self.send_response(302)
        self.send_header("Location", urls[index])
        self.send_header("Cache-Control", "no-store")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Content-Length", "0")
        self.end_headers()


def probe(build):
    with (
        tempfile.TemporaryDirectory() as tmp,
        ThreadingHTTPServer(("127.0.0.1", 0), Redirect) as web,
    ):
        web.hits = {}
        web.authority = "127.0.0.1:" + str(web.server_port)
        web.routes = {"/" + secrets.token_hex(12): i for i in range(10)}
        inputs = ["http://" + web.authority + k for k in web.routes]
        threading.Thread(target=web.serve_forever, daemon=True).start()
        process = None
        try:
            if build == "safari":
                live = [
                    p
                    for p in psutil.process_iter(["name"])
                    if p.info["name"] == "Safari"
                ]
                if len(live) != 1:
                    raise RuntimeError("Need one running Safari")
                pid = live[0].pid
            else:
                home = Path(tmp).resolve() / "data"
                env = dict(os.environ, COVE_PROFILE=str(home), COVE_LAB_ROOT=str(home))
                process = subprocess.Popen(
                    [app(build)],
                    env=env,
                    stderr=subprocess.DEVNULL,
                    stdout=subprocess.DEVNULL,
                )
                pid = process.pid
            time.sleep(5)
            a = sample(pid)
            time.sleep(6)
            b = sample(pid)

            def dispatch(batch):
                if build == "safari":
                    subprocess.run(
                        ["/usr/bin/open", "-a", "/Applications/Safari.app", *batch],
                        check=True,
                        timeout=10,
                    )
                else:
                    subprocess.run(
                        [app(build), *batch],
                        env=env,
                        stdout=subprocess.DEVNULL,
                        check=True,
                        timeout=10,
                    )

            dispatch(inputs[:-1])
            time.sleep(max(0, b[0] + 2 - time.monotonic()))
            dispatch(inputs[-1:])

            def wait_to(n):
                time.sleep(max(0, b[0] + n - time.monotonic()))

            wait_to(15)
            c = sample(pid)
            print(
                "Received",
                len(web.hits),
                "of 10 redirects,",
                mem(c),
                file=sys.stderr,
                flush=True,
            )
            wait_to(25)
            settled = [sample(pid)]
            titles = []
            if build == "cove":
                state = json.loads((home / "session.json").read_text())
                titles = [q["title"][:120] for q in state["tabs"][-10:]]
                print("Cove test page titles:", titles, file=sys.stderr, flush=True)
            for n in [35, 45, 55]:
                wait_to(n)
                settled.append(sample(pid))
            means = [mem(x)["rss_mib"] for x in settled]
            result = {
                "build": build,
                "baseline": mem(b),
                "base_cpu": usage(a, b),
                "requested": len(web.hits),
                "dispatch_ms": [
                    round(1000 * (web.hits[k] - b[0])) for k in sorted(web.hits)
                ],
                "first15": usage(b, c),
                "titles": titles,
                "loaded": mem(settled[-1]),
                "settled": usage(settled[0], settled[-1]),
                "windows": [
                    usage(settled[j - 1], settled[j])["total"]
                    for j in range(1, len(settled))
                ],
                "memory": means,
                "median_mib": statistics.median(means),
                "delta_mib": round(statistics.median(means) - mem(b)["rss_mib"], 1),
            }
            if extended:
                late = [settled[-1]]
                for n in range(65, 116, 10):
                    wait_to(n)
                    late.append(sample(pid))
                result["late_55_115"] = usage(late[0], late[-1])
                result["late_windows"] = [
                    usage(late[j - 1], late[j])["total"] for j in range(1, len(late))
                ]
                result["late_rss_mib"] = [mem(s)["rss_mib"] for s in late]
            result["resources"] = details
            result["steady_host_cpu"] = usage(
                settled[0], late[-1] if extended else settled[-1]
            )["roles"]["host"]
            result["steady_s"] = round(
                (late[-1] if extended else settled[-1])[0] - settled[0][0], 3
            )
            if details[-1]["host_wakes"] != None and details[3]["host_wakes"] != None:
                result["host_interrupt_wakes_per_s"] = round(
                    (details[-1]["host_wakes"] - details[3]["host_wakes"])
                    / result["steady_s"],
                    2,
                )
            if build == "cove":
                final = json.loads((home / "session.json").read_text())
                result["still_loaded"] = titles == [
                    q["title"][:120] for q in final["tabs"][-10:]
                ]
                result["foreground"] = next(
                    t["title"]
                    for t in final["tabs"]
                    if t["id"]
                    == next(
                        space["active"]
                        for space in final["spaces"]
                        if space["id"] == final["current"]
                    )
                )
            if build == "lab":
                # Only the disposable experiment's profile. Never open Safari or an existing profile database.
                import sqlite3

                src = home / "CoveChromiumLab" / "Default" / "History"
                with sqlite3.connect(src.as_uri() + "?mode=ro", uri=True) as db:
                    result["titles"] = [
                        r[0][:120]
                        for r in db.execute(
                            "SELECT title FROM urls WHERE url LIKE 'https://%' AND title!='' ORDER BY last_visit_time DESC LIMIT 20"
                        )
                    ]
                print("Test page titles", result["titles"], file=sys.stderr, flush=True)
                assert all(r["footprint_roles"].get("GPUI") for r in details[3:7]), (
                    "Missing native sidebar"
                )
            assert len(web.hits) == 10
            print(json.dumps(result), flush=True)
        finally:
            if process and process.poll() is None:
                process.terminate()
                process.wait(10)
            web.shutdown()


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in {"safari", "cove", "lab"}:
        raise SystemExit("Usage: python3 bench.py [cove | lab | safari]")
    extended = True
    probe(sys.argv[1])
