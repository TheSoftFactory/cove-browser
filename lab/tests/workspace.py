"""Instrumented native window, lifecycle and privacy checks using disposable data."""

import http.server
import json
import os
import re
import shutil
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
        self.server.hits.add(self.path)
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        title = {
            "/typed": "Typing in the address bar",
            "/first": "Cove window test",
            "/after": "Cove window test",
            "/close": "Temporary tab",
        }.get(self.path, "Test page")
        self.wfile.write(
            (
                "<title>"
                + title
                + "</title><main><b>COVE &nbsp; / &nbsp; LOCAL TEST</b><h1>Browser window</h1><p>Click anywhere on this page to check the pointer position.</p><output></output></main><style>body{font:16px system-ui;margin:0;background:#faf9fc;color:#32304a}main{padding:12% 10%}b{font-size:11px;letter-spacing:2px;color:#534a9d}h1{font-size:40px;letter-spacing:-1.3px;margin:14px 0}p{color:#66627a}</style><script>document.addEventListener('click',e=>fetch('/clicked/'+e.clientX+'/'+e.clientY));</script>"
            ).encode()
        )


with (
    tempfile.TemporaryDirectory() as directory,
    http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site) as site,
):
    threading.Thread(target=site.serve_forever, daemon=True).start()
    site.hits = set()
    base = "http://127.0.0.1:" + str(site.server_port)
    tmp = Path(directory).resolve()
    contents = Path(sys.argv[1]).resolve() / "Contents"
    sidebar = tmp / "sidebar"
    shutil.copytree(contents / "Resources/sidebar", sidebar)
    if len(sys.argv) > 2:
        shutil.copyfile(Path("sidebar/worker.js"), sidebar / "worker.js")
    assert not list(sidebar.glob("*.html"))
    with (sidebar / "worker.js").open("a") as worker:
        worker.write(
            """
const testBase='BASE';
const wait=ms=>new Promise(done=>setTimeout(done,ms));
chrome.runtime.onInstalled.addListener(async()=>{
    const one=(await chrome.windows.getAll({windowTypes:['normal']}))[0];
    await wait(5850);
    const a=await chrome.tabs.create({windowId:one.id,url:testBase+'/first'});
    await wait(850);
    await chrome.tabs.update(a.id,{url:testBase+'/after',pinned:true});
    const b=await chrome.tabs.create({windowId:one.id,url:testBase+'/close'});
    await wait(600);
    await chrome.tabs.remove(b.id);
    await wait(800);
    const two=await chrome.windows.create({type:'normal',url:testBase+'/second',width:1030,height:724,left:230,top:128});
    await wait(900);
    const extra=await chrome.tabs.create({windowId:two.id,url:testBase+'/extra'});
    await wait(500);
    await chrome.tabs.move(extra.id,{windowId:one.id,index:-1});
    await chrome.tabs.create({windowId:one.id,url:testBase+'/return?code=synthetic&state=marker',active:false});
    await wait(550);
    await chrome.windows.create({incognito:true,url:testBase+'/private'});
    await wait(1300);
    await chrome.windows.remove(two.id);await chrome.windows.update(one.id,{focused:true});
});
""".replace("BASE", base)
        )
    launch = fixture(contents, tmp / "test", sidebar)
    if len(sys.argv) > 2:
        launch[0] = sys.argv[2]
    with (tmp / "errors").open("wb") as out:
        p = subprocess.Popen(
            launch + (["--disable-gpu"] if os.environ.get("COVE_TEST_ART") else []),
            env=dict(
                os.environ,
                COVE_WORKSPACE=str(tmp / "desk"),
                COVE_TEST_LINK=base + "/typed",
            ),
            stdout=out,
            stderr=out,
        )
        try:
            for _ in range(213):
                if p.poll() is not None:
                    break
                time.sleep(0.1)
            alive = p.poll() is None
        finally:
            if p.poll() is None:
                p.terminate()
            p.wait(15)
            site.shutdown()
    lines = (tmp / "errors").read_text(errors="replace").splitlines()
    print("Browser alive", alive, "loopback", sorted(site.hits))
    print(
        "\n".join(
            s[:200]
            for s in lines
            if s.startswith(("COVE", "backing", "thread", "fatal", "panicked", "dyld"))
        )
    )
    assert alive
    raw = (tmp / "desk/session.json").read_text()
    state = json.loads(raw)
    pages = [
        (t["url"].replace(base, ""), t["pin"] is not None)
        for t in state["tabs"]
        if t["url"].startswith(base)
    ]
    print("Stored local pages", pages)
    assert ("/after", True) in pages and all(path != "/first" for path, _ in pages)
    assert "/private" in site.hits and "/private" not in raw and "synthetic" not in raw
    assert [p for p, pinned in pages].count("/extra") == 1
    assert any(t["url"] == base + "/close" for t in state["archive"])
    if len(sys.argv) > 2:
        snapshots = [
            re.match(
                r"COVE window=(\d+) second=(\d+) key=\d linked=(\d) tabs=(\d+) panel=(\d+) page=(\d+) frame=(\d+)",
                s,
            )
            for s in lines
        ]
        windows = [list(map(int, m.groups())) for m in snapshots if m]
        assert all(row[2] and row[4] + row[5] + 7 == row[6] for row in windows)
        assert len({row[0] for row in windows}) >= 3
        assert any(row[0] == 2 and row[3] > 0 for row in windows)
        assert all(row[3] == 0 for row in windows if row[0] == 3)
        assert "/clicked/140/121" in site.hits
        assert "COVE chrome 40 visible=1" in lines
        assert any(
            line.startswith("COVE font .SystemUIFont")
            and not line.endswith("coverage=0")
            for line in lines
        )
        assert ("/typed", True) in pages
        assert any(
            t["url"] == base + "/typed"
            and t["folder"] == state["spaces"][0]["folders"][0]["id"]
            for t in state["tabs"]
        )
        if os.environ.get("COVE_TEST_ART"):
            assert any("COVE render=1 mode=1" in line for line in lines)
            assert any("COVE render=1 mode=2" in line for line in lines)
    print("PASS")
