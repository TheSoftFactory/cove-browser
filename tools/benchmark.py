"""macOS loopback benchmark. Run with the path to Cove.app/Contents/MacOS/cove."""
import argparse
import json
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit, parse_qs

PAGE = b"""<!doctype html><title>Local benchmark</title>
<style>main {display:grid;grid-template-columns:repeat(4,1fr)} article {padding:12px;border-bottom:1px solid #ccc}</style>
<canvas width="640" height="200"></canvas><main></main>
<script>
document.querySelector('main').innerHTML = Array.from({length:200},(_,i) =>
  '<article><b>Entry '+i+'</b><p>Example reading material for a browser tab.</p></article>').join('');
document.addEventListener('DOMContentLoaded',()=>{
  fetch('/ready?id='+location.pathname.slice(1)+'&ms='+performance.now());
});
if (location.search === '?active') {
  const ctx=document.querySelector('canvas').getContext('2d');
  let start=performance.now(), n=0;
  function paint(t){
    ctx.clearRect(0,0,640,200);
    for (let i=0;i<120;i++){
      ctx.fillStyle='hsl('+i*3+',65%,50%)';
      ctx.fillRect(i*5,100+80*Math.sin(t/280+i*.06),4,12);
    }
    n++;
    if (t-start>=1000){
      fetch('/fps?value='+n*1000/(t-start)); start=t; n=0;
    }
    requestAnimationFrame(paint);
  }
  requestAnimationFrame(paint);
}
</script>"""


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        url = urlsplit(self.path)
        params = parse_qs(url.query)
        if url.path == "/ready":
            self.server.ready[params["id"][0]] = (time.monotonic(), float(params["ms"][0]))
        elif url.path == "/fps":
            self.server.fps.append(float(params["value"][0]))
        self.send_response(200 if url.path[1:].isdigit() else 204)
        self.send_header("Content-Type", "text/html")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        if url.path[1:].isdigit():
            self.wfile.write(PAGE)


def sample(host=None):
    # Keep only the host and WebKit helpers. No process arguments.
    processes = {}
    for row in subprocess.check_output(
        ["ps", "-axo", "pid=,rss=,time=,comm="], text=True
    ).splitlines():
        pid, rss, cpu, name = row.strip().split(None, 3)
        if int(pid) != host and "com.apple.WebKit." not in name:
            continue
        elapsed = sum(float(part) * 60**i for i, part in enumerate(reversed(cpu.split(":"))))
        processes[int(pid)] = (int(rss) / 1024, elapsed)
    return processes


def trial(exe, count, active):
    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server, tempfile.TemporaryDirectory() as root:
        server.ready, server.fps = {}, []
        threading.Thread(target=server.serve_forever, daemon=True).start()
        pages = [f"http://127.0.0.1:{server.server_port}/{i}" + ("?active" if active else "")
                 for i in range(count)]
        before = sample()
        launched = time.monotonic()
        app = subprocess.Popen([exe, *pages], env=dict(os.environ, COVE_PROFILE=str(Path(root).resolve() / "profile")),
                               stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        try:
            while len(server.ready) < count:
                if time.monotonic() - launched > 25 or app.poll() is not None:
                    raise RuntimeError(f"Loaded {len(server.ready)}/{count} pages")
                time.sleep(.03)
            time.sleep(3)
            start = time.monotonic()
            first = sample(app.pid)
            time.sleep(5)
            last = sample(app.pid)
            duration = time.monotonic() - start
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(10)
            server.shutdown()
        time.sleep(1.5)
        after = sample()
        pids = (first.keys() & last.keys()) - before.keys() - after.keys()
        assert app.pid in pids and len(pids) > count, "Cannot attribute WebKit processes"
        def cpu(pid):
            return (last[pid][1] - first[pid][1]) * 100 / duration
        ready = [(t - launched) * 1000 for t, _ in server.ready.values()]
        return dict(tabs=count, active=active, helpers=len(pids) - 1,
                    host_mib=round(last[app.pid][0], 2),
                    rss_mib=round(sum(last[p][0] for p in pids), 2),
                    host_cpu=round(cpu(app.pid), 2), cpu=round(sum(map(cpu, pids)), 2),
                    first_ms=round(min(ready), 1) if ready else None,
                    all_ms=round(max(ready), 1) if ready else None,
                    dom_ms=[ms for _, ms in server.ready.values()],
                    fps=round(statistics.median(server.fps), 1) if server.fps else None)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    for _ in range(args.runs):
        for tabs, busy in [(0, False), (1, False), (5, False), (10, False), (1, True)]:
            print(json.dumps(trial(args.executable.resolve(), tabs, busy)), flush=True)
