"""Exercise local adaptive playback, WebGPU, tab switching and post-close memory."""

import argparse
import contextlib
import json
import math
import os
import secrets
import shutil
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import bench
from fixture import fixture

HERE = Path(__file__).resolve().parent
ORIGIN = "chrome-extension://opjciplnnhjcihlmfbhacgfiaelhilck"
MEMORY_STAGES = ("baseline", "loaded", "closed", "settled", "gpu_start", "gpu_end")
TABS = {f"tab{i}" for i in range(10)}


def motion_page(seconds, audio_count):
    # Reuse the reference viewport, timing and shader without changing playback.py.
    template = (HERE / "playback.html").read_text()
    header = template[: template.index("async function send(")]
    scene = template[
        template.index("function suspension(") : template.index(
            "async function simultaneous("
        )
    ]
    duration = "(mixed?60000:12000)"
    if scene.count(duration) != 1:
        raise ValueError("Review the changed playback timing loop")
    scene = scene.replace(duration, str(1000 * seconds))
    test = (HERE / "endurance.js").read_text().replace("AUDIO_COUNT", str(audio_count))
    return header.replace("BENCH_MIXED", "false") + scene + test + "</script>"


def extension(contents, destination, options):
    shutil.copytree(contents / "Resources/sidebar", destination)
    manifest = destination / "manifest.json"
    source = json.loads(manifest.read_text())
    source["host_permissions"] = ["http://127.0.0.1/*"]
    source["permissions"].append("debugger")
    manifest.write_text(json.dumps(source))
    trial = (HERE / "endurance-worker.js").read_text()
    with (destination / "worker.js").open("a") as worker:
        worker.write("\n" + trial.replace("ENDURANCE_OPTIONS", json.dumps(options)))
    return source["version"]


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def route(self):
        s = self.server
        if self.headers.get("Host") == s.host and self.path.startswith(s.prefix):
            return self.path[len(s.prefix) :]

    def do_GET(self):
        s, name = self.server, self.route()
        rate = None
        if name in TABS or name == "motion":
            nonce = secrets.token_hex(16)
            page = s.motion if name == "motion" else s.tab
            body = page.replace("BENCH_NONCE", nonce).encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header(
                "Content-Security-Policy",
                f"default-src 'self'; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'; "
                "media-src blob:; frame-ancestors 'none'; base-uri 'none'",
            )
        elif name in s.media:
            body = (s.clips / name).read_bytes()
            if name.startswith(("seg-0-", "seg-1-")):
                # Apply a real throughput change independently of the chosen tier.
                rate = 2 if name.endswith(("-3.m4s", "-4.m4s")) else 16
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
        else:
            self.send_error(404)
            return
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        start = time.monotonic()
        for pos in range(0, len(body), 32768):
            end = min(pos + 32768, len(body))
            if rate:
                time.sleep(max(0, start + end * 8 / (1e6 * rate) - time.monotonic()))
            self.wfile.write(body[pos:end])

    def do_POST(self):
        s = self.server
        if self.route() != "report" or self.headers.get("Origin") != ORIGIN:
            print("Rejected local measurement request", file=sys.stderr, flush=True)
            self.send_error(404)
            return
        size = self.headers.get("Content-Length", "")
        if not size.isdecimal() or not 0 < int(size) <= 262144:
            self.send_error(400)
            return
        try:
            message = json.loads(self.rfile.read(int(size)))
            stage, data = message["stage"], message["data"]
            if stage in MEMORY_STAGES:
                s.capture(stage)
            s.results[stage] = data
            note = data if stage in ("error", "picture", "pointer") else ""
            print(stage, note, file=sys.stderr, flush=True)
        except (KeyError, ValueError, TypeError, RuntimeError, OSError) as exc:
            s.results["error"] = {"reason": str(exc)}
            stage = "error"
        self.send_response(204)
        self.end_headers()
        if stage in ("error", "done"):
            s.done.set()


class Server(ThreadingHTTPServer):
    def configure(self, tmp, seconds):
        self.host = "127.0.0.1:" + str(self.server_port)
        self.prefix = "/" + secrets.token_hex(24) + "/"
        self.clips = tmp / "clips"
        self.clips.mkdir()
        subprocess.run(
            ["sh", HERE / "endurance.sh", self.clips], check=True, timeout=60
        )
        self.media = {
            p.name for p in self.clips.iterdir() if p.suffix in (".mp4", ".m4s")
        }
        self.motion = motion_page(seconds, len(list(self.clips.glob("seg-2-*.m4s"))))
        self.tab = (HERE / "endurance-tab.html").read_text()
        self.results = {}
        self.done = threading.Event()
        self.lock = threading.Lock()
        self.samples = []

    def capture(self, stage):
        with self.lock:
            if stage == "during_gpu" and "gpu_end" in self.results:
                return
            snapshot = bench.sample(self.pid)
            detail = bench.details[-1]
            sample = {
                "stage": stage,
                "time_s": round(snapshot[0] - self.start, 3),
                "footprint_mib": detail["footprint_mib"],
                "footprint_roles": detail["footprint_roles"],
                "processes": bench.mem(snapshot)["hosts"],
            }
            if stage == "gpu_start":
                self.graphics = snapshot
            if stage == "gpu_end":
                sample["cpu"] = bench.usage(self.graphics, snapshot)
            self.samples.append(sample)


def distribution(values):
    ordered = sorted(values)
    return {
        "median": round(statistics.median(ordered), 2),
        "p95": ordered[math.ceil(len(ordered) * 0.95) - 1],
        "max": ordered[-1],
    }


def summarize(results, samples, args):
    if "error" in results:
        return {"failures": [results["error"]["reason"]]}
    failures = []

    def require(condition, label):
        if not condition:
            failures.append(label)

    switches = results["loaded"]["switches"]
    require(len(switches) == 10 * args.rounds, "switch count")
    memory = {s["stage"]: s["footprint_mib"] for s in samples}
    for s in samples:
        require(s["processes"].get("Native bridge"), "missing native bridge")
    require(all(memory.get(k) for k in MEMORY_STAGES), "incomplete memory observations")
    media = results["finish"]
    widths = [r["width"] for r in media["adaptive"]]
    require(widths == [640, 1280, 640, 1280], "adaptive decoder transitions")
    require(
        len(media["segments"]) == 8 and media["duration"] >= 15.95, "incomplete stream"
    )
    require(not media["hidden"], "hidden video")
    require(
        [r["tier"] for r in media["segments"]] == [0, 1, 1, 0, 0, 1, 1, 1],
        "adaptive download decisions",
    )
    require(
        [s["target"] for s in media["seeks"]] == [2.25, 12.25]
        and all(abs(s["displayed"] - s["target"]) < 0.2 for s in media["seeks"]),
        "first frame after seeking",
    )
    pulses = media["pulses"]
    offsets = [abs(p["video_minus_marker_ms"]) for p in pulses]
    require(
        sum(p["epoch"] == 0 for p in pulses) >= 6
        and {p["epoch"] for p in pulses} == {0, 1, 2},
        "insufficient decoded audio markers before or after seeking",
    )
    require(offsets and max(offsets) <= 180, "audio marker timing")
    gpu = results["gpu_end"]
    require(
        not gpu["hidden"] and gpu["fallback"] is False, "WebGPU visibility or adapter"
    )
    require(
        gpu["elapsed_ms"] >= args.gpu_seconds * 1000 and gpu["frames"] > 0,
        "GPU duration",
    )
    return {
        "failures": failures,
        "capabilities": {k: results[k]["status"] for k in ("picture", "pointer")},
        "visible_ms": distribution([s["visible_ms"] for s in switches]),
        "second_frame_ms": distribution([s["second_frame_ms"] for s in switches]),
        "absolute_marker_offset_ms": distribution(offsets) if offsets else None,
        "settled_minus_baseline_mib": round(memory["settled"] - memory["baseline"], 2)
        if memory["settled"] and memory["baseline"]
        else None,
    }


def run(args):
    contents = Path(bench.app("lab")).parents[1]
    with (
        tempfile.TemporaryDirectory() as td,
        Server(("127.0.0.1", 0), Handler) as server,
    ):
        tmp = Path(td).resolve()
        server.configure(tmp, args.gpu_seconds)
        options = {
            "base": "http://" + server.host + server.prefix,
            "rounds": args.rounds,
            "settle": args.settle,
        }
        sidebar = tmp / "sidebar"
        version = extension(contents, sidebar, options)
        profile = tmp / "CoveChromiumLab3"
        env = dict(
            os.environ, COVE_LAB_ROOT=str(tmp), COVE_WORKSPACE=str(profile / "CoveDesk")
        )
        cmd = fixture(contents, profile, sidebar)
        server.start = time.monotonic()
        process = subprocess.Popen(
            cmd, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
        )
        server.pid = process.pid
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            timeout = args.gpu_seconds + args.settle + args.rounds * 5 + 65
            next_sample = None
            while not server.done.wait(0.5):
                if process.poll() is not None:
                    raise RuntimeError("Lab exited")
                now = time.monotonic()
                if not server.results and now - server.start > 20:
                    raise TimeoutError("No baseline report from local workspace worker")
                if now - server.start > timeout:
                    raise TimeoutError("Local endurance fixture did not finish")
                if "gpu_start" in server.results:
                    if next_sample is None:
                        next_sample = now + 15
                    elif now >= next_sample:
                        server.capture("during_gpu")
                        next_sample = now + 15
            report = {
                "version": version,
                "settings": vars(args),
                "samples": server.samples,
                "results": server.results,
                "summary": summarize(server.results, server.samples, args),
            }
            print(json.dumps(report), flush=True)
            if report["summary"]["failures"]:
                raise SystemExit(
                    "Failed checks: " + ", ".join(report["summary"]["failures"])
                )
        finally:
            if process.poll() is None:
                with contextlib.suppress(ProcessLookupError):
                    process.terminate()
                process.wait(12)
            server.shutdown()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("browser", choices=["lab"])
    parser.add_argument("--gpu-seconds", type=int, default=180)
    parser.add_argument("--rounds", type=int, choices=range(1, 11), default=3)
    parser.add_argument("--settle", type=int, default=30)
    args = parser.parse_args()
    if not 5 <= args.gpu_seconds <= 3600 or not 1 <= args.settle <= 300:
        parser.error("Use 5–3600 GPU seconds and 1–300 seconds to settle")
    run(args)
