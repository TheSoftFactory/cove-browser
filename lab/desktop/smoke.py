"""Observe the packaged GPUI / Chromium round trip using disposable local pages."""

import http.server
import os
import pathlib
import subprocess
import sys
import tempfile
import threading
import time

from check_paint import CASES, COLORS, sample

hits = set()


class Page(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path not in ("/start", "/next", "/private", "/isolated"):
            self.send_error(404)
            return
        hits.add(self.path)
        word = "first" if self.path == "/start" else self.path[1:]
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        color = COLORS.get(word,0x553387)
        self.wfile.write(f"<!doctype html><title>Cove {word} check</title><style>html{{background:#{color:06x}}}</style>".encode())
        print("Loopback", self.path, flush=True)


def check(exe, root, url, home=False):
    hits.clear()
    passed = set()
    result = root / "CoveLabDesktop" / "result.txt"
    result.unlink(missing_ok=True)
    trace = result.with_suffix(".trace")
    trace.unlink(missing_ok=True)
    env = dict(os.environ, COVE_LAB_ROOT=str(root), COVE_TEST_DESKTOP="1")
    if home:
        env["COVE_TEST_HOME"] = "1"
    print("Testing Start Page" if home else "Testing launch URL", flush=True)
    if not home:
        profile = result.parent / "Default"
        result.parent.mkdir(mode=0o700)
        profile.mkdir(mode=0o700)
        (profile / "Preferences").write_text('{"extensions":{"pinned_extensions":["opjciplnnhjcihlmfbhacgfiaelhilck"]}}')
    with subprocess.Popen([exe, url], env=env) as child:
        try:
            deadline = time.monotonic() + 160
            status = None
            while child.poll() is None and time.monotonic() < deadline:
                if result.exists() and result.stat().st_size:
                    break
                paint = result.with_suffix(".paint")
                if not home and paint.exists():
                    sample(paint, passed)
                folder = result.parent
                if folder.is_dir():
                    stage = sorted(item.name for item in folder.iterdir() if not item.name.startswith("."))
                    if stage != status:
                        status = stage
                        if "CoveDesk" in stage:
                            deadline = min(deadline, time.monotonic() + (45 if home else 80))
                time.sleep(0.25)
            if not result.exists() or result.read_text() != "PASS":
                for native in result.parent.glob("native-*.trace"):
                    print(native.name, native.read_text(errors="replace")[-1200:],flush=True)
            if trace.exists():
                for line in list(dict.fromkeys(trace.read_text().splitlines()))[-25:]:
                    print(line, flush=True)
            if not result.exists() or result.read_text() != "PASS":
                if result.exists():
                    print(result.read_text()[:350])
                if sys.platform.startswith("linux"):
                    subprocess.run(["ps","--ppid",str(child.pid),"-o","stat,comm,wchan:28,pcpu"],check=False)
                raise RuntimeError(f"Desktop probe failed, exit={child.poll()}, pages={sorted(hits)}")
            expected = {"/start", "/next"} if home else {"/start", "/next", "/private", "/isolated"}
            if hits != expected:
                raise RuntimeError("Missing a page request")
            try:
                exit_code = child.wait(20)
            except subprocess.TimeoutExpired:
                if sys.platform.startswith("linux"):
                    subprocess.run(["ps","--ppid",str(child.pid),"-o","stat,comm,wchan:28,pcpu"],check=False)
                for native in result.parent.glob("native-*.trace"):
                    print(native.name, native.read_text(errors="replace")[-180:],flush=True)
                raise
            if exit_code != 0:
                raise RuntimeError("GPUI failed to exit cleanly")
        finally:
            if child.poll() is None:
                child.kill()
    for _ in range(50):
        if not (result.parent/"SingletonLock").is_symlink():
            break
        time.sleep(.2)
    if not home:
        if passed != set(CASES):
            raise RuntimeError(f"Missing document color at GPUI boundary in {set(CASES)-passed}")
        workspace = (result.parent / "CoveDesk" / "session.json").read_text()
        if "/private" in workspace or "/isolated" in workspace:
            raise RuntimeError("Private URL reached the workspace")
        print("PASS pinned extension, distinct regular windows, private navigation, fullscreen and workspace isolation", flush=True)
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
