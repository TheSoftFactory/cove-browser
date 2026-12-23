"""Check timer scheduling and tab resumption on a disposable local page."""

import argparse
import http.server
import json
import os
import secrets
import shutil
import subprocess
import tempfile
import threading
from pathlib import Path

from fixture import COUNT_REFRESHES, fixture

# Keep the form out of the first paint until the tab becomes hidden. Blink
# uses the loading state at the visibility change to pick the grace period.
# A separate worker selects the tab. The page reports only on return.
PAGE = b"""<!doctype html><title>Background scheduling check</title>
<input hidden id="draft"><script>
const field = document.getElementById('draft');
field.value = 'unsaved local edit';
let hidden = document.hidden;
let early = 0, late = 0, shown = 0, resumed = 0, frozen = 0;
let work = 0, titles = 0;
let start = performance.now();
if (hidden) field.hidden = false;
document.addEventListener('freeze', () => frozen++);
setInterval(() => {
  const age = (performance.now()-start)/1000;
  if (CHURN && document.hidden && age >= 4 && age < 36)
    document.title = 'Poll '+(++titles);
  // Only this local test page simulates a site doing work on each poll.
  if (EXPENSIVE && document.hidden && age > 2) {
    const began = performance.now();
    while (performance.now() - began < 12) {}
    if (age >= 20 && age < 36) work += performance.now() - began;
  }
  if (!document.hidden) shown++;
  else if (age >= 4 && age < 12) early++;
  else if (age >= 20 && age < 36) late++;
}, 100);
document.addEventListener('visibilitychange', () => {
  if (document.hidden) {
    hidden = true;
    start = performance.now();
    field.hidden = false;
    return;
  }
  if (!hidden || resumed) return;
  resumed = performance.now();
  const before = shown;
  setTimeout(() => fetch(location.pathname+'/result', {
    method:'POST', body:JSON.stringify({
      hidden, early, late, frozen, titles, discarded:document.wasDiscarded, work_ms:Math.round(work),
      retained:field.value==='unsaved local edit',
      hidden_ms:Math.round(resumed-start), foreground_ticks:shown-before
    })
  }), 1500);
});
</script>"""

WORKER = (
    COUNT_REFRESHES
    + """
chrome.runtime.onInstalled.addListener(async () => {
    await new Promise(resolve => setTimeout(resolve, 1500));
    const [initialTab] = await chrome.tabs.query({active:true, currentWindow:true});
    const createdHidden = CREATED_HIDDEN;
    const tab = await chrome.tabs.create({url:TEST_URL, active:!createdHidden});
    if (!createdHidden) {
        await new Promise(resolve => setTimeout(resolve, 1100));
        await chrome.tabs.update(initialTab.id, {active:true});
    }
    await new Promise(resolve => setTimeout(resolve, 3000));
    scans = 0;
    await new Promise(resolve => setTimeout(resolve, 37000));
    const hiddenScans = scans;
    await chrome.tabs.update(tab.id, {active:true});
    if (CHURN) {
        await new Promise(resolve => setTimeout(resolve, 400));
        const current = JSON.parse(previous).tabs.find(t=>t.id===tab.id);
        const title = /^Poll (\\d+)$/.exec(current?.title)?.[1];
        if (current?.active && title) await fetch(TEST_URL+'/scans/'+hiddenScans+'/'+title);
    }
});
"""
)


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if (
            self.server.churn
            and self.headers.get("Host") == self.server.authority
            and self.path.startswith(self.server.route + "/scans/")
        ):
            self.server.scans, self.server.title = map(int, self.path.split("/")[-2:])
            self.send_response(204)
            self.end_headers()
            return
        if (
            self.path != self.server.route
            or self.headers.get("Host") != self.server.authority
        ):
            self.send_error(404)
            return
        self.server.visits += 1
        self.send_response(200)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(self.server.page)

    def do_POST(self):
        if (
            self.path != self.server.route + "/result"
            or self.headers.get("Host") != self.server.authority
            or self.headers.get("Origin") != "http://" + self.server.authority
        ):
            self.send_error(404)
            return
        size = int(self.headers.get("Content-Length", "0"))
        if not 0 < size < 1024:
            self.send_error(400)
            return
        self.server.result = json.loads(self.rfile.read(size))
        self.send_response(204)
        self.end_headers()
        self.server.done.set()


def check(app, lab033, created_hidden, lab034, expensive, churn):
    contents = app.resolve() / "Contents"
    with (
        tempfile.TemporaryDirectory() as tmp,
        http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site) as web,
    ):
        root = Path(tmp).resolve()
        web.authority = "127.0.0.1:" + str(web.server_port)
        web.route = "/" + secrets.token_hex(16)
        web.done = threading.Event()
        web.visits = 0
        web.churn = churn
        web.scans = web.title = None
        web.page = PAGE.replace(b"EXPENSIVE", json.dumps(expensive).encode()).replace(
            b"CHURN", json.dumps(churn).encode()
        )
        url = "http://" + web.authority + web.route
        sidebar = root / "sidebar"
        shutil.copytree(contents / "Resources/sidebar", sidebar)
        if churn:
            manifest = sidebar / "manifest.json"
            data = json.loads(manifest.read_bytes())
            data["host_permissions"] = ["http://127.0.0.1/*"]
            manifest.write_text(json.dumps(data))
        with (sidebar / "worker.js").open("a") as worker:
            worker.write(
                WORKER.replace("TEST_URL", json.dumps(url))
                .replace("CREATED_HIDDEN", json.dumps(created_hidden))
                .replace("CHURN", json.dumps(churn))
            )
        profile = root / "test"
        cmd = fixture(contents, profile, sidebar, lab033=lab033, lab034=lab034)
        threading.Thread(target=web.serve_forever, daemon=True).start()
        proc = subprocess.Popen(
            cmd,
            env=dict(os.environ, COVE_WORKSPACE=str(profile / "desk")),
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            assert web.done.wait(59), f"No result after {web.visits} page loads"
            result = web.result
            if churn:
                result.update(hidden_scans=web.scans, selected_title_number=web.title)
            print(json.dumps(dict(result, loads=web.visits)), flush=True)
            if churn:
                assert result["titles"] >= 26 and result["titles"] == web.title
                assert web.scans and (lab033 or lab034 or web.scans <= 18)
            assert web.visits == 1 and result["hidden"] and result["retained"]
            assert not result["discarded"] and not result["frozen"]
            assert result["hidden_ms"] >= 36500 and result["early"] > 0
            assert result["foreground_ticks"] >= 8
            if not lab033 and not created_hidden:
                # A minute boundary can permit a wakeup in this interval.
                assert result["late"] <= 2
        finally:
            if proc.poll() is None:
                proc.terminate()
            proc.wait(timeout=12)
            web.shutdown()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path)
    control = parser.add_mutually_exclusive_group()
    control.add_argument("--lab-033", action="store_true")
    control.add_argument("--lab-034", action="store_true")
    parser.add_argument("--created-hidden", action="store_true")
    parser.add_argument(
        "--expensive",
        action="store_true",
        help="Simulate 12 ms of local work per hidden timer callback",
    )
    parser.add_argument(
        "--churn",
        action="store_true",
        help="Count sidebar reads during repeated hidden title changes",
    )
    args = parser.parse_args()
    if args.churn and not args.created_hidden:
        parser.error("--churn requires --created-hidden")
    check(
        args.app,
        args.lab_033,
        args.created_hidden,
        args.lab_034,
        args.expensive,
        args.churn,
    )
