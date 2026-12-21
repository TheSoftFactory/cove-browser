"""Exercise browser login behavior using two loopback origins and synthetic data only."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time
from urllib.parse import urlsplit

MARKER = "SYNTHETIC_CALLBACK_9530"
COOKIE = "demo_session=synthetic"
checks = set()
finished = threading.Event()


def passed(name):
    if name not in checks:
        checks.add(name)
        print(f"PASS {name}", flush=True)


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def reply(self, markup="", cookie="", redirect=""):
        self.send_response(303 if redirect else 200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Cache-Control", "no-store")
        if cookie:
            self.send_header("Set-Cookie", cookie + "; Path=/; HttpOnly; SameSite=Lax")
        if redirect:
            self.send_header("Location", redirect)
        self.end_headers()
        self.wfile.write(("<!doctype html><title>Cove local sign-in test</title>" + markup).encode())

    def do_POST(self):
        body = self.rfile.read(min(128, int(self.headers.get("Content-Length", "0"))))
        if self.path == "/submit" and body == b"demo=local_fixture":
            passed("password-form POST")
            self.reply("""<form method=post action=/step>
                <input autocomplete=one-time-code name=step value=fixture></form>
                <script>document.forms[0].submit()</script>""", "challenge=ok")
        elif self.path == "/step" and body == b"step=fixture" and "challenge=ok" in self.headers.get("Cookie", ""):
            passed("second form with challenge cookie")
            self.reply(cookie=COOKIE + "; Max-Age=600", redirect=identity + "/redirect")
        else:
            self.send_error(400)

    def do_GET(self):
        path = urlsplit(self.path).path
        logged_in = COOKIE in self.headers.get("Cookie", "")
        if path == "/login" and not logged_in:
            passed("clean temporary profile")
            self.reply("""<form method=post action=/submit>
                <input type=password name=demo autocomplete=off value=local_fixture></form>
                <script>document.forms[0].submit()</script>""")
        elif path == "/redirect" and not logged_in:
            passed("cookie isolated on other hostname")
            self.reply(redirect=origin + "/callback?code=" + MARKER + "&state=test")
        elif self.path == "/callback?code=" + MARKER + "&state=test" and logged_in:
            passed("cross-site redirect with callback and SameSite=Lax cookie")
            self.reply("""<script>if (!document.cookie.includes('demo_session'))
                setTimeout(()=>location.replace('/finish'),1200)</script>""")
        elif path == "/finish" and logged_in:
            passed("HttpOnly cookie hidden from page script")
            self.reply()
            finished.set()
        elif path == "/resume" and logged_in:
            passed("persistent session after restart")
            self.reply(cookie="demo_session=; Max-Age=0", redirect="/signed-out")
        elif path == "/signed-out" and not logged_in:
            passed("logout clears session")
            self.reply()
            finished.set()
        elif path == "/fresh" and not logged_in:
            passed("second profile starts clean")
            self.reply()
            finished.set()
        else:
            self.send_error(404)


def run(profile, path):
    finished.clear()
    proc = subprocess.Popen([str(executable), origin + path], env=dict(os.environ, COVE_PROFILE=str(profile)),
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        if not finished.wait(20):
            raise RuntimeError(f"Timed out on {path}")
        time.sleep(1.7)
    finally:
        if proc.poll() is None:
            proc.terminate()
        proc.wait(10)
    assert (profile / "session.json").is_file()
    for file in profile.glob("*.json"):
        if any(token in file.read_text() for token in (MARKER, "local_fixture", "demo_session")):
            raise RuntimeError("Synthetic data found in saved JSON")
    passed("callback and form data excluded from Cove session JSON")


if __name__ == "__main__":
    executable = Path(sys.argv[1]).resolve()
    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server, tempfile.TemporaryDirectory() as tmp:
        origin = f"http://127.0.0.1:{server.server_port}"
        identity = f"http://localhost:{server.server_port}"
        threading.Thread(target=server.serve_forever, daemon=True).start()
        root = Path(tmp).resolve()
        run(root / "test", "/login")
        run(root / "other", "/fresh")
        run(root / "test", "/resume")
        server.shutdown()
        assert len(checks) == 10
