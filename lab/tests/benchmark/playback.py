"""Play local paced clips and render a WebGPU scene in a real browser window."""

import argparse
import contextlib
import http.server
import json
import os
import re
import secrets
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

import bench
import psutil
from fixture import fixture

CLIPS = {"motion.mp4": 16, "motion.webm": 16, "large.mp4": 40}
SUSTAINED = {"sustained.mp4": 16}


class Server(http.server.ThreadingHTTPServer):
    daemon_threads = True

    def handle_error(self, request, client_address):
        if not isinstance(sys.exc_info()[1], (BrokenPipeError, ConnectionResetError)):
            super().handle_error(request, client_address)


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def local(self):
        return self.headers.get("Host") == self.server.host and self.path.startswith(
            self.server.route
        )

    def do_GET(self):
        if not self.local():
            self.send_error(404)
            return
        name = self.path[len(self.server.route) :]
        if not name:
            nonce = secrets.token_hex(16)
            page = (
                Path(__file__)
                .with_name("playback.html")
                .read_bytes()
                .replace(b"BENCH_NONCE", nonce.encode())
                .replace(b"BENCH_MIXED", json.dumps(self.server.mixed).encode())
            )
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header(
                "Content-Security-Policy",
                f"default-src 'self'; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'; frame-ancestors 'none'; base-uri 'none'",
            )
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(page)))
            self.end_headers()
            self.wfile.write(page)
            return
        if name not in self.server.rates:
            self.send_error(404)
            return
        with (self.server.clips / name).open("rb") as f:
            size = os.fstat(f.fileno()).st_size
            part = self.headers.get("Range")
            start, end = 0, size - 1
            if part:
                match = re.fullmatch(r"bytes=(\d{1,15})-(\d{0,15})", part)
                if not match:
                    self.send_error(416)
                    return
                start = int(match[1])
                if match[2]:
                    end = min(end, int(match[2]))
                if start > end:
                    self.send_error(416)
                    return
            self.send_response(206 if part else 200)
            if part:
                self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Content-Type", "video/" + name.split(".")[1])
            self.send_header("Cache-Control", "no-store")
            length = end - start + 1
            self.send_header("Content-Length", str(length))
            self.end_headers()
            f.seek(start)
            began = time.monotonic()
            sent = 0
            # Limit each HTTP response independently, including range requests.
            while sent < length:
                chunk = f.read(min(65536, length - sent))
                if not chunk:
                    break
                self.wfile.write(chunk)
                sent += len(chunk)
                target = began + sent * 8 / (self.server.rates[name] * 1e6)
                time.sleep(max(0, target - time.monotonic()))

    def do_POST(self):
        s = self.server
        if not self.local() or self.headers.get("Origin") != "http://" + s.host:
            self.send_error(404)
            return
        path = self.path[len(s.route) :]
        size = int(self.headers.get("Content-Length", 0))
        if path not in ("begin", "end", "finish") or not 0 < size <= 8192:
            self.send_error(400)
            return
        message = json.loads(self.rfile.read(size))
        if path == "finish":
            s.done.set()
        elif message.get("name") in s.stages:
            snap = bench.sample(s.pid)
            if path == "begin":
                s.start = snap
            else:
                message["cpu"] = bench.usage(s.start, snap)
                message["footprint_mib"] = bench.details[-1]["footprint_mib"]
                s.results.append(message)
                print(json.dumps(message), file=sys.stderr, flush=True)
        else:
            self.send_error(400)
            return
        self.send_response(204)
        self.end_headers()


def open_background(cmd, env):
    with bench.TestServer(("127.0.0.1", 0), bench.Redirect) as sites:
        sites.hits = {}
        sites.authority = "127.0.0.1:" + str(sites.server_port)
        sites.routes = {"/" + secrets.token_hex(12): i for i in range(9)}
        threading.Thread(target=sites.serve_forever, daemon=True).start()
        try:
            subprocess.run(
                cmd + ["http://" + sites.authority + path for path in sites.routes],
                env=env,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                timeout=10,
                check=True,
            )
            time.sleep(10)
            if len(sites.hits) != 9:
                raise RuntimeError("Incomplete background workload")
        finally:
            sites.shutdown()


def run(args):
    with tempfile.TemporaryDirectory() as tmp, Server(("127.0.0.1", 0), Handler) as s:
        s.clips = args.clips.resolve()
        s.mixed = args.mixed
        s.rates = SUSTAINED if s.mixed else CLIPS
        s.stages = ["mixed"] if s.mixed else list(CLIPS)
        if not s.mixed and not args.count_frames:
            s.stages.append("webgpu")
        assert all((s.clips / name).is_file() for name in s.rates)
        s.host = "127.0.0.1:" + str(s.server_port)
        s.route = "/" + secrets.token_hex(24) + "/"
        url = "http://" + s.host + s.route
        if args.count_frames:
            url += "#count"
        s.done = threading.Event()
        s.results = []
        threading.Thread(target=s.serve_forever, daemon=True).start()
        process = None
        try:
            if args.browser == "safari":
                [s.pid] = [
                    p.pid
                    for p in psutil.process_iter(["name"])
                    if p.info["name"] == "Safari"
                ]
                subprocess.run(
                    ["/usr/bin/open", "-a", "/Applications/Safari.app", url], check=True
                )
            else:
                home = Path(tmp).resolve() / "home"
                env = dict(os.environ, COVE_PROFILE=str(home), COVE_LAB_ROOT=str(home))
                cmd = [bench.app(args.browser)]
                if args.browser == "lab":
                    env["COVE_WORKSPACE"] = str(home / "CoveDesk")
                    cmd = fixture(Path(cmd[0]).parents[1], home, lab035=args.lab_035)
                process = subprocess.Popen(
                    cmd, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
                )
                s.pid = process.pid
                time.sleep(4)
                if args.multitask:
                    open_background(cmd, env)
                subprocess.run(
                    cmd + [url],
                    env=env,
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    timeout=10,
                    check=True,
                )
            if not s.done.wait(133):
                raise TimeoutError("Timed out waiting for foreground playback")
            time.sleep(0.4)
            assert [row["name"] for row in s.results] == s.stages
            print(
                json.dumps(
                    {
                        "browser": args.browser,
                        "lab035": args.lab_035,
                        "background_requests": 9 if args.multitask else 0,
                        "stages": s.results,
                    }
                )
            )
        finally:
            if process and process.poll() is None:
                with contextlib.suppress(ProcessLookupError):
                    process.terminate()
                process.wait(12)
            s.shutdown()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("browser", choices=["lab", "cove", "safari"])
    parser.add_argument("clips", type=Path)
    parser.add_argument("--lab-035", action="store_true")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--mixed", action="store_true", help="Play video over WebGPU for one minute"
    )
    mode.add_argument(
        "--count-frames",
        action="store_true",
        help="Cross-check the three video counters with compositor callbacks",
    )
    parser.add_argument(
        "--multitask",
        action="store_true",
        help="Open nine public sites before the playback tests in disposable profiles",
    )
    options = parser.parse_args()
    if options.lab_035 and options.browser != "lab":
        parser.error("--lab-035 requires lab")
    if options.multitask and options.browser == "safari":
        parser.error("Use --multitask only with a disposable profile")
    run(options)
