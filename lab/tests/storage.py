"""Use the real launcher, a temporary profile and a synthetic loopback cookie."""

import http.server
import os
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.send_response(200)
        if self.path == "/first":
            self.send_header(
                "Set-Cookie",
                "demo=cove-only; SameSite=Lax; HttpOnly; Max-Age=600; Path=/",
            )
        if self.path in ["/first", "/next", "/other"]:
            self.server.hits[self.path] = "demo=cove-only" in self.headers.get(
                "Cookie", ""
            )
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(b"<title>Cove storage test</title>")


with (
    tempfile.TemporaryDirectory() as d,
    http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site) as web,
):
    threading.Thread(target=web.serve_forever, daemon=True).start()
    web.hits = {}
    for step, app in zip(
        ["/first", "/other", "/next"], [sys.argv[1], sys.argv[-1], sys.argv[-1]]
    ):
        contents = Path(app).resolve() / "Contents"
        native = contents / "Helpers/Chromium.app/Contents"
        binary = native / "MacOS/Chromium"
        deps = subprocess.check_output(["otool", "-L", str(binary)], text=True)
        assert "CoveEngine.dylib" in deps and "112/Chromium Framework (" not in deps
        with (native / "Frameworks/CoveEngine.dylib").open("rb") as src:
            import mmap

            with mmap.mmap(src.fileno(), 0, access=mmap.ACCESS_READ) as data:
                assert (
                    data.find(b"\0Cove Lab Safe Storage\0") >= 0
                    and data.find(b"\0Chromium Safe Storage\0") < 0
                )
        env = dict(
            os.environ,
            COVE_LAB_ROOT=str(Path(d).resolve()),
            COVE_LAB_IDENTITY="9" if step == "/other" else "0",
        )
        with (Path(d) / "output").open("wb") as out:
            p = subprocess.Popen(
                [
                    str(contents / "MacOS/cove-lab"),
                    f"http://127.0.0.1:{web.server_port}" + step,
                ],
                env=env,
                stdout=out,
                stderr=out,
            )
            try:
                start = time.monotonic()
                for _ in range(1500):
                    if step in web.hits or p.poll() is not None:
                        break
                    time.sleep(0.1)
                print(
                    step,
                    "loaded",
                    step in web.hits,
                    "after",
                    round(time.monotonic() - start, 2),
                    "seconds",
                    flush=True,
                )
                assert step in web.hits, "Navigation stalled"
                time.sleep(1.8)
            finally:
                if p.poll() is None:
                    p.terminate()
                p.wait(12)
    web.shutdown()
    print("Synthetic cookie present", web.hits)
    assert web.hits == {"/first": False, "/other": False, "/next": True}
