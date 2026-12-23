"""Warm ten-page trial. Only disposable app profiles are queried for test page titles."""

import json
import os
import secrets
import shutil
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
from fixture import COUNT_REFRESHES, fixture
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
                "Native bridge"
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


class SessionCPU:
    """Keep the last observed CPU of processes that exit between samples."""

    def __init__(self, start):
        self.last = {pid: v[1] for pid, v in start[1].items()}
        self.total = Counter()
        self.observations = 0

    def add(self, pid, role, seconds):
        previous = self.last.get(pid, 0)
        self.total[role] += seconds - previous if seconds >= previous else seconds
        self.last[pid] = seconds

    def poll(self, host):
        for pid, role in tree(host).items():
            try:
                self.add(pid, role, sum(psutil.Process(pid).cpu_times()[:2]))
            except psutil.NoSuchProcess:
                continue
        self.observations += 1

    def finish(self, snapshot):
        for pid, (role, seconds, _) in snapshot[1].items():
            self.add(pid, role, seconds)
        return {
            "total": round(sum(self.total.values()), 5),
            "roles": {k: round(v, 5) for k, v in self.total.items()},
            "departed": len(self.last.keys() - snapshot[1].keys()),
            "polls": self.observations,
        }


def sleep_fixture(sidebar, tmp, server):
    """Exercise the panel's manual sleep action only in a throwaway test copy."""
    ext = Path(tmp).resolve() / "sidebar"
    shutil.copytree(sidebar, ext)
    manifest = json.loads((ext / "manifest.json").read_bytes())
    manifest["host_permissions"] = ["http://127.0.0.1/*"]
    (ext / "manifest.json").write_text(json.dumps(manifest))
    server.confirm = "/" + secrets.token_hex(24)
    endpoint = "http://" + server.authority + server.confirm
    with (ext / "worker.js").open("a") as worker:
        worker.write(
            """
setTimeout(async()=>{
    for(const t of (await chrome.tabs.query({})).filter(canSleep))await command({event:'browser',value:{op:'sleep',live:t.id,url:t.url}});
    await new Promise(done=>setTimeout(done,1000));
    const pages=(await chrome.tabs.query({})).filter(web);
    await fetch('ENDPOINT/'+pages.length+'/'+pages.filter(t=>t.discarded).length);
},71000);
""".replace("ENDPOINT", endpoint)
        )
    return ext


def hidden_fixture(sidebar, tmp, server, inputs):
    """Create nine inactive tabs without briefly presenting them in front."""
    ext = Path(tmp).resolve() / "sidebar"
    shutil.copytree(sidebar, ext)
    manifest = json.loads((ext / "manifest.json").read_bytes())
    manifest["host_permissions"] = ["http://127.0.0.1/*"]
    (ext / "manifest.json").write_text(json.dumps(manifest))
    server.start = threading.Event()
    server.gate = "/" + secrets.token_hex(24)
    server.check = "/" + secrets.token_hex(24)
    server.scans = None
    origin = "http://" + server.authority
    with (ext / "worker.js").open("a") as worker:
        worker.write(COUNT_REFRESHES)
        worker.write(
            """
chrome.runtime.onInstalled.addListener(async () => {
    if (!(await fetch(GATE)).ok) return;
    const [front] = await chrome.tabs.query({active:true,currentWindow:true});
    if (!front) return;
    scans = 0;
    const urls = INPUTS;
    const last = urls.pop();
    const selected = new Promise(resolve=>setTimeout(resolve,2000));
    const opened = await Promise.all(urls.map(url=>chrome.tabs.create({
        url,active:false,windowId:front.windowId
    })));
    if (opened.some(t=>t.active)) return;
    await selected;
    await chrome.tabs.update(front.id,{url:last,active:true});
    await new Promise(resolve=>setTimeout(resolve,105000));
    const tabs = await Promise.all([front,...opened].map(t=>chrome.tabs.get(t.id)));
    if (tabs.every((t,i)=>t.active===(i===0) && web(t) && !t.discarded)) {
        await fetch(CHECK+'/'+scans);
    }
});
""".replace("GATE", json.dumps(origin + server.gate))
            .replace("INPUTS", json.dumps(inputs))
            .replace("CHECK", json.dumps(origin + server.check))
        )
    return ext


def unfiltered_fixture(sidebar, tmp, server):
    """Turn off the profile setting in a disposable copy before dispatch."""
    ext = Path(tmp).resolve() / "sidebar"
    shutil.copytree(sidebar, ext)
    manifest = json.loads((ext / "manifest.json").read_bytes())
    manifest["host_permissions"] = ["http://127.0.0.1/*"]
    (ext / "manifest.json").write_text(json.dumps(manifest))
    server.unfiltered = "/" + secrets.token_hex(20)
    server.verified_off = False
    url = "http://" + server.authority + server.unfiltered
    with (ext / "worker.js").open("a") as worker:
        worker.write(
            """
chrome.runtime.onInstalled.addListener(async()=>{
    await new Promise(resolve=>setTimeout(resolve,2000));
    const [tab]=await chrome.tabs.query({active:true});
    await command({event:'browser',value:{op:'trackingOff',live:tab.id,win:tab.windowId}});
    const result=await chrome.declarativeNetRequest.testMatchOutcome({
        url:'https://www.google-analytics.com/analytics.js',type:'script',
        initiator:'https://example.org/',topUrl:'https://example.org/'});
    if(policy?.enabled===false && result.matchedRules.every(r=>r.rulesetId!=='tracking'))
        await fetch(CHECK);
});
""".replace("CHECK", json.dumps(url))
        )
    return ext


class TestServer(ThreadingHTTPServer):
    request_queue_size = 32


class Redirect(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        s = self.server
        if (
            self.path == getattr(s, "unfiltered", None)
            and self.headers.get("Host") == s.authority
        ):
            s.verified_off = True
            self.send_response(204)
            self.end_headers()
            return
        if hasattr(s, "gate") and self.headers.get("Host") == s.authority:
            if self.path == s.gate:
                self.send_response(204 if s.start.wait(20) else 408)
                self.end_headers()
                return
            path, _, count = self.path.rpartition("/")
            if path == s.check and count.isdecimal() and len(count) <= 6:
                s.scans = int(count)
                self.send_response(204)
                self.end_headers()
                return
        if (
            hasattr(s, "confirm")
            and self.path.startswith(s.confirm + "/")
            and self.headers.get("Host") == s.authority
        ):
            count, asleep = map(int, self.path.split("/")[-2:])
            s.sleep_result = (count, asleep, time.monotonic())
            self.send_response(204)
            self.end_headers()
            return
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
        TestServer(("127.0.0.1", 0), Redirect) as web,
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
                cmd = [app(build)]
                if build == "lab":
                    profile = home / "CoveChromiumLab3"
                    env["COVE_WORKSPACE"] = str(profile / "CoveDesk")
                    contents = Path(app(build)).parents[1]
                    ext = None
                    if "--unfiltered" in sys.argv:
                        ext = unfiltered_fixture(
                            contents / "Resources/sidebar", tmp, web
                        )
                    if "--sleep" in sys.argv:
                        ext = sleep_fixture(contents / "Resources/sidebar", tmp, web)
                    if "--created-hidden" in sys.argv:
                        ext = hidden_fixture(
                            contents / "Resources/sidebar", tmp, web, inputs
                        )
                    cmd = fixture(
                        contents,
                        profile,
                        ext,
                        control="--control" in sys.argv,
                        previous="--previous-flags" in sys.argv,
                        lab033="--lab-033" in sys.argv,
                        lab034="--lab-034" in sys.argv,
                        lab035="--lab-035" in sys.argv,
                        lab036="--lab-036" in sys.argv,
                    )
                process = subprocess.Popen(
                    cmd,
                    env=env,
                    stderr=subprocess.DEVNULL,
                    stdout=subprocess.DEVNULL,
                )
                pid = process.pid

            def observe(clock, origin, n):
                period = 0.25 if n <= 25 else 1
                end = origin + n
                at = time.monotonic() + period
                while at < end - 0.05:
                    time.sleep(max(0, at - time.monotonic()))
                    if clock is not None:
                        clock.poll(pid)
                    at = max(at + period, time.monotonic() + 0.01)
                time.sleep(max(0, end - time.monotonic()))

            # Fresh process counters include launch work up to the first poll.
            # An existing Safari session has no comparable launch interval.
            start = time.monotonic()
            launch = SessionCPU((start, {})) if process is not None else None
            observe(launch, start, 5)
            a = sample(pid)
            if launch is not None:
                launch.finish(a)
            observe(launch, start, 11)
            b = sample(pid)
            if "--unfiltered" in sys.argv and not web.verified_off:
                raise RuntimeError(
                    "Could not verify the profile switch before dispatch"
                )
            pre_dispatch = launch.finish(b) if launch is not None else None
            session = SessionCPU(b)

            def wait_to(n):
                # Keep the 2 s foreground navigation on the same schedule.
                observe(session, b[0], n)

            def dispatch(batch):
                if build == "safari":
                    subprocess.run(
                        ["/usr/bin/open", "-a", "/Applications/Safari.app", *batch],
                        check=True,
                        timeout=10,
                    )
                else:
                    subprocess.run(
                        [*cmd, *batch],
                        env=env,
                        stdout=subprocess.DEVNULL,
                        check=True,
                        timeout=10,
                    )

            if "--created-hidden" in sys.argv:
                web.start.set()
            else:
                dispatch(inputs[:-1])
                wait_to(2)
                dispatch(inputs[-1:])

            wait_to(15)
            c = sample(pid)
            loading_cpu = session.finish(c)
            print(
                "Received",
                len(web.hits),
                "of 10 redirects,",
                mem(c),
                file=sys.stderr,
                flush=True,
            )
            if len(web.hits) != 10:
                print(
                    "Missing indices at 15 seconds",
                    sorted(set(range(10)) - web.hits.keys()),
                    file=sys.stderr,
                    flush=True,
                )
                if "--created-hidden" in sys.argv:
                    raise RuntimeError("Incomplete background launch")
            wait_to(25)
            settled = [sample(pid)]
            session.finish(settled[0])
            titles = []
            if build == "cove":
                state = json.loads((home / "session.json").read_text())
                titles = [q["title"][:120] for q in state["tabs"][-10:]]
                print("Cove test page titles:", titles, file=sys.stderr, flush=True)
            for n in [35, 45, 55]:
                wait_to(n)
                settled.append(sample(pid))
                session.finish(settled[-1])
            means = [mem(x)["rss_mib"] for x in settled]
            result = {
                "build": build,
                "control": "--control" in sys.argv,
                "test_keychain": build == "lab",
                "profile_blocking_disabled_for_test": getattr(
                    web, "verified_off", False
                ),
                "tuning": [
                    s
                    for s in cmd
                    if s.startswith(
                        (
                            "--js-flags=",
                            "--disable-features=",
                            "--enable-features=",
                            "--blink-settings=",
                        )
                    )
                ]
                if build == "lab"
                else [],
                "baseline": mem(b),
                "base_cpu": usage(a, b),
                "launch_cpu_seconds": pre_dispatch,
                "requested": len(web.hits),
                "dispatch_ms": [
                    round(1000 * (web.hits[k] - b[0])) for k in sorted(web.hits)
                ],
                "first15": usage(b, c),
                "load_cpu_seconds": loading_cpu,
                "transition_15_25": usage(c, settled[0]),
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
                    session.finish(late[-1])
                result["session_cpu_seconds"] = session.finish(late[-1])
                result["late_55_115"] = usage(late[0], late[-1])
                # Preserve per-role timing so a late burst can be compared
                # with memory released by the corresponding process group.
                timeline = settled + late[1:]
                result["intervals_25_115"] = [
                    usage(timeline[j - 1], timeline[j]) for j in range(1, len(timeline))
                ]
                result["late_windows"] = [
                    usage(late[j - 1], late[j])["total"] for j in range(1, len(late))
                ]
                result["late_rss_mib"] = [mem(s)["rss_mib"] for s in late]
            if "--created-hidden" in sys.argv:
                assert web.scans, (
                    "Could not confirm nine inactive pages and one active page"
                )
                result["created_hidden"] = 9
                result["workspace_reads"] = web.scans
            if "--sleep" in sys.argv:
                count, asleep, when = web.sleep_result
                assert count == 10 and asleep > 0 and 55 < when - b[0] < 75
                result["sleep"] = {
                    "count": count,
                    "discarded": asleep,
                    "confirmed_s": round(when - b[0], 2),
                    "cpu_75_115": usage(late[2], late[-1]),
                    "memory_mib": statistics.median(
                        r["footprint_mib"] for r in details[-5:]
                    ),
                }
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

                # Chromium may hold an exclusive lock. Only read after our test process exits.
                process.terminate()
                process.wait(15)
                print("Redirects", sorted(web.hits), file=sys.stderr)
                src = home / "CoveChromiumLab3" / "Default" / "History"
                with sqlite3.connect(src.as_uri() + "?mode=ro", uri=True) as db:
                    result["titles"] = [
                        r[0][:120]
                        for r in db.execute(
                            "SELECT title FROM urls WHERE url LIKE 'https://%' AND title!='' ORDER BY last_visit_time DESC LIMIT 20"
                        )
                    ]
                print("Test page titles", result["titles"], file=sys.stderr, flush=True)
                assert all(
                    r["footprint_roles"].get("Native bridge") for r in details[3:7]
                ), "Missing native messaging connection"
            assert len(web.hits) == 10
            print(json.dumps(result), flush=True)
        finally:
            if process and process.poll() is None:
                process.terminate()
                process.wait(10)
            web.shutdown()


if __name__ == "__main__":
    if sys.argv[1:] not in (
        ["safari"],
        ["cove"],
        ["lab"],
        ["lab", "--control"],
        ["lab", "--unfiltered"],
        ["lab", "--lab-033"],
        ["lab", "--lab-034"],
        ["lab", "--lab-035"],
        ["lab", "--lab-036"],
        ["lab", "--lab-036", "--created-hidden"],
        ["lab", "--lab-035", "--created-hidden"],
        ["lab", "--created-hidden"],
        ["lab", "--lab-034", "--created-hidden"],
        ["lab", "--previous-flags"],
        ["lab", "--sleep"],
    ):
        raise SystemExit(
            "Usage: python3 bench.py [cove | lab [--control | --unfiltered | --lab-036 [--created-hidden] | --lab-035 [--created-hidden] | --lab-034 [--created-hidden] | --created-hidden | --lab-033 | --previous-flags | --sleep] | safari]"
        )
    extended = True
    probe(sys.argv[1])
