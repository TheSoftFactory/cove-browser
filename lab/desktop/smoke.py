"""Observe the packaged GPUI / Chromium round trip using disposable local pages."""

import http.server
import os
import pathlib
import subprocess
import sys
import tempfile
import threading
import time

hits = set()


class Page(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path not in ("/start", "/next"):
            self.send_error(404)
            return
        hits.add(self.path)
        word = "first" if self.path == "/start" else "next"
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(f"<!doctype html><title>Cove {word} check</title>".encode())
        print("Loopback", self.path, flush=True)


def check(exe, root, url, home=False):
    hits.clear()
    result = root / "CoveLabDesktop" / "result.txt"
    result.unlink(missing_ok=True)
    trace = result.with_suffix(".trace")
    trace.unlink(missing_ok=True)
    env = dict(os.environ, COVE_LAB_ROOT=str(root), COVE_TEST_DESKTOP="1")
    if home:
        env["COVE_TEST_HOME"] = "1"
    print("Testing Start Page" if home else "Testing launch URL", flush=True)
    with subprocess.Popen([exe, url], env=env) as child:
        try:
            deadline = time.monotonic() + 160
            status = None
            while child.poll() is None and time.monotonic() < deadline:
                if result.exists() and result.stat().st_size:
                    break
                folder = result.parent
                if folder.is_dir():
                    stage = sorted(item.name for item in folder.iterdir() if not item.name.startswith("."))
                    if stage != status:
                        print("Profile", stage, flush=True)
                        status = stage
                        if "CoveDesk" in stage:
                            deadline = min(deadline, time.monotonic() + 45)
                time.sleep(0.25)
            if trace.exists():
                for line in list(dict.fromkeys(trace.read_text().splitlines()))[-25:]:
                    print(line, flush=True)
            if not result.exists() or result.read_text() != "PASS":
                if result.exists():
                    print(result.read_text()[:350])
                raise RuntimeError(f"Desktop probe failed, exit={child.poll()}, pages={sorted(hits)}")
            if hits != {"/start", "/next"}:
                raise RuntimeError("Missing a page request")
            if child.wait(20) != 0:
                raise RuntimeError("GPUI failed to exit cleanly")
        finally:
            if child.poll() is None:
                child.kill()
    for _ in range(50):
        if not (result.parent/"SingletonLock").is_symlink():
            break
        time.sleep(.2)
    print("PASS GPUI child viewport, live tab and address change", flush=True)


if __name__ == "__main__":
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
            test = (pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(tmp),
                    f"http://127.0.0.1:{server.server_port}/start")
            check(*test)
            time.sleep(3)
            check(*test, home=True)
            if sys.platform.startswith("linux"):
                time.sleep(3)
                check(*test, home=True)
        server.shutdown()
