"""Check actual browser loading of visible, nearby and distant lazy content."""

import argparse
import http.server
import json
import os
import secrets
import subprocess
import tempfile
import threading
from pathlib import Path

from fixture import fixture

HTML = b"""<!doctype html>
<title>Loading check</title>
<meta name="viewport" content="width=device-width">
<style>body{margin:0;height:4500px}img,iframe{position:absolute;width:100px;height:100px}</style>
<img src="hero" loading="lazy" alt="visible">
<img src="near" style="top:calc(100vh + 120px)" loading="lazy" alt="near">
<img id="far" src="far" style="top:calc(100vh + 1080px)" loading="lazy" alt="far">
<iframe id="embed" loading="lazy" style="top:calc(100vh + 1950px)" src="embed"></iframe>
<img src="eager" style="top:calc(100vh + 2700px)" loading="eager" alt="eager">
<script>
const wait=ms=>new Promise(resolve=>setTimeout(resolve,ms));
window.addEventListener('load',async()=>{
    await wait(1900);
    await fetch('initial');
    const far=document.getElementById('far');
    const embed=document.getElementById('embed');
    far.scrollIntoView({block:'center'});
    await wait(850);
    embed.scrollIntoView({block:'center'});
    await wait(850);
    if(Array.from(document.images).every(x=>x.complete && x.naturalWidth>0) &&
        embed.contentDocument?.title==='Frame ready' && !document.hidden)
        await fetch('complete');
});
</script>"""
IMAGE = b'<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><circle fill="teal" cx="50" cy="50" r="40"/></svg>'


class Request(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        s = self.server
        if self.headers.get("Host") != s.host or not self.path.startswith(s.route):
            self.send_error(404)
            return
        name = self.path[len(s.route) :]
        mime = "text/html"
        body = b""
        if not name:
            body = HTML
        elif name == "initial":
            s.initial = sorted(s.hits)
        elif name == "complete":
            s.done.set()
        elif name in ("near", "far", "hero", "eager", "embed"):
            s.hits.add(name)
            if name == "embed":
                body = b"<title>Frame ready</title>"
            else:
                body = IMAGE
                mime = "image/svg+xml"
        else:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Content-Type", mime)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def check(bundle, old):
    with (
        tempfile.TemporaryDirectory() as tmp,
        http.server.ThreadingHTTPServer(("127.0.0.1", 0), Request) as s,
    ):
        s.hits = set()
        s.initial = None
        s.done = threading.Event()
        s.host = "127.0.0.1:" + str(s.server_port)
        s.route = "/" + secrets.token_hex(20) + "/"
        threading.Thread(target=s.serve_forever, daemon=True).start()
        home = Path(tmp).resolve() / "test"
        cmd = fixture(bundle.resolve() / "Contents", home, lab035=old)
        proc = subprocess.Popen(
            cmd + ["http://" + s.host + s.route],
            env=dict(os.environ, COVE_WORKSPACE=str(home / "desk")),
            stderr=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
        )
        try:
            complete = s.done.wait(16)
            print(
                json.dumps(
                    {
                        "initial": s.initial,
                        "after_scroll": sorted(s.hits),
                        "complete": complete,
                    }
                ),
                flush=True,
            )
            assert complete and len(s.hits) == 5
            assert {"eager", "near", "hero"} <= set(s.initial)
            if not old:
                assert "far" not in s.initial and "embed" not in s.initial
        finally:
            if proc.poll() is None:
                proc.terminate()
            proc.wait(10)
            s.shutdown()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--lab-035", action="store_true")
    args = parser.parse_args()
    check(args.bundle, args.lab_035)
