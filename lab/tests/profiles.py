"""Confirm site cookies stay in their Chromium profile using a loopback fixture."""

import http.server
import os
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

from benchmark.fixture import fixture


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.send_response(200)
        if self.path == "/set":
            self.send_header(
                "Set-Cookie",
                "profile=first; Max-Age=300; HttpOnly; SameSite=Strict; Path=/",
            )
        if self.path in ["/set", "/work", "/again"]:
            self.server.seen[self.path] = "profile=first" in self.headers.get(
                "Cookie", ""
            )
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(b"<title>Storage test</title>")


contents = Path(sys.argv[1]).resolve() / "Contents"
with (
    tempfile.TemporaryDirectory() as tmp,
    http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site) as web,
):
    threading.Thread(target=web.serve_forever, daemon=True).start()
    web.seen = {}
    root = "http://127.0.0.1:" + str(web.server_port)
    commands = {key: fixture(contents, Path(tmp).resolve() / key) for key in ["0", "1"]}
    for identity, path in [("0", "/set"), ("1", "/work"), ("0", "/again")]:
        p = subprocess.Popen(
            [*commands[identity], root + path],
            env=dict(
                os.environ, COVE_WORKSPACE=str(Path(tmp).resolve() / identity / "desk")
            ),
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            for _ in range(100):
                if path in web.seen:
                    break
                time.sleep(0.1)
            assert path in web.seen, path
            time.sleep(1.2)
        finally:
            if p.poll() is None:
                p.terminate()
            p.wait(12)
    web.shutdown()
    print("Test cookie seen", web.seen)
    assert web.seen == {"/set": False, "/work": False, "/again": True}
