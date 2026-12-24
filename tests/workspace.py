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


FIRST_CLICKS = {"/clicked/140/130/843/663", "/clicked/140/655/843/663"}


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.server.hits.add(self.path)
        if self.path.startswith("/clicked/") and FIRST_CLICKS <= self.server.hits:
            self.server.first_clicks.set()
        if self.path == "/wait-for-clicks":
            # A timeout must still fail the coordinate assertions below.
            self.server.first_clicks.wait(2)
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        if self.path == "/typed" and os.environ.get("COVE_TEST_GESTURES"):
            self.wfile.write(
                b'<a style="display:block;height:100px" href="/peek">Peek</a><a style="display:block;height:100px" href="/split">Split</a>'
            )
            return
        if self.path == "/typed-external":
            self.wfile.write(
                b'<a style="display:block;height:100px" target="_blank" href="/blank">New tab</a>'
            )
            return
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
                + "</title><main><b>COVE &nbsp; / &nbsp; LOCAL TEST</b><h1>Browser window</h1><p>Click anywhere on this page to check the pointer position.</p><output style='position:fixed;bottom:0;right:8px;color:#6457a5;font-size:11px'>Page edge</output></main><style>body{font:16px system-ui;margin:0;background:#faf9fc;color:#32304a}main{padding:12% 10%}b{font-size:11px;letter-spacing:2px;color:#534a9d}h1{font-size:40px;letter-spacing:-1.3px;margin:14px 0}p{color:#66627a}</style><script>window.onresize=()=>fetch('/viewport/'+innerWidth+'/'+innerHeight);window.onresize();document.addEventListener('click',e=>fetch('/clicked/'+e.clientX+'/'+e.clientY+'/'+innerWidth+'/'+innerHeight));</script>"
            ).encode()
        )


with (
    tempfile.TemporaryDirectory() as directory,
    http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site) as site,
):
    site.hits = set()
    site.first_clicks = threading.Event()
    threading.Thread(target=site.serve_forever, daemon=True).start()
    base = "http://127.0.0.1:" + str(site.server_port)
    tmp = Path(directory).resolve()
    contents = Path(sys.argv[1]).resolve() / "Contents"
    sidebar = tmp / "sidebar"
    shutil.copytree(contents / "Resources/sidebar", sidebar)
    if len(sys.argv) > 2:
        shutil.copytree("sidebar", sidebar, dirs_exist_ok=True)
    if len(sys.argv) > 2:
        import hashlib

        action = tmp / "action"
        action.mkdir()
        shutil.copyfile("art/boost.png", action / "reader.png")
        (action / "manifest.json").write_text(
            json.dumps(
                {
                    "name": "Sample Reader",
                    "version": "1",
                    "manifest_version": 3,
                    "action": {
                        "default_title": "Read article",
                        "default_icon": "reader.png",
                    },
                    "background": {"service_worker": "worker.js"},
                    "host_permissions": ["http://127.0.0.1/*"],
                }
            )
        )
        (action / "worker.js").write_text(
            "chrome.action.onClicked.addListener(()=>fetch('"
            + base
            + "/pinned-action'));"
        )
        pin = hashlib.sha256(str(action).encode()).hexdigest()[:32]
        eid = "".join(chr(97 + int(i, 16)) for i in pin)
    assert not list(sidebar.glob("*.html"))
    with (sidebar / "worker.js").open("a") as worker:
        worker.write(
            """
const testBase='BASE';
const wait=ms=>new Promise(done=>setTimeout(done,ms));
chrome.runtime.onInstalled.addListener(async()=>{
    if(gesturesOnly){
        const applyChange=changeProtection;
        changeProtection=async(t,m)=>{
            await applyChange(t,m);
            const rules=await chrome.declarativeNetRequest.getDynamicRules();
            const exception=rules.find(rule=>rule.id===siteAllow);
            if(m.op==='allowTrackers'&&exception?.condition.topDomains?.join(',')==='127.0.0.1')
                await fetch(testBase+'/verified/allow');
            if(m.op==='blockTrackers'&&!exception)
                await fetch(testBase+'/verified/restore');
        };
        chrome.tabs.onUpdated.addListener(async(id,change,t)=>{
            if(change.status!=='complete'||!t.url?.startsWith(testBase))return;
            if(t.url===testBase+'/peek'||t.url===testBase+'/split'){
                await wait(300);
                const tab=await chrome.tabs.get(id);
                await fetch(testBase+'/verified'+t.url.slice(testBase.length)+'/'+(tab.splitViewId>=0)+'/'+temporary.has(id));
            }
        });
        return;
    }
    const one=(await chrome.windows.getAll({windowTypes:['normal']}))[0];
    // The native surface can start later than the worker on a cold build.
    if (instrumented) {
        const ready=async()=> (await chrome.tabs.query({windowId:one.id})).some(t=>t.url===testBase+'/typed');
        for(let i=0;i<350 && !(await ready());i++)await wait(50);
        if(!(await ready()))return;
        await wait(720);
    } else await wait(1000);
    const a=await chrome.tabs.create({windowId:one.id,url:testBase+'/first'});
    await wait(850);
    await chrome.tabs.update(a.id,{url:testBase+'/after',pinned:true});
    const b=await chrome.tabs.create({windowId:one.id,url:testBase+'/close',active:false});
    await wait(600);
    await chrome.tabs.remove(b.id);
    // Creating the second window can steal focus during the two pointer checks.
    if(instrumented)await fetch(testBase+'/wait-for-clicks',{mode:'no-cors'});
    else await wait(800);
    const two=await chrome.windows.create({type:'normal',url:testBase+'/second',width:1030,height:724,left:230,top:128});
    await wait(900);
    const extra=await chrome.tabs.create({windowId:two.id,url:testBase+'/extra'});
    await wait(500);
    await chrome.tabs.move(extra.id,{windowId:one.id,index:-1});
    await chrome.tabs.create({windowId:one.id,url:testBase+'/return?code=synthetic&state=marker',active:false});
    await wait(550);
    await chrome.windows.remove(two.id);
    await chrome.windows.update(one.id,{focused:true});
    await chrome.windows.create({incognito:true,url:testBase+'/private'});
});
""".replace("gesturesOnly", json.dumps(bool(os.environ.get("COVE_TEST_GESTURES"))))
            .replace("BASE", base)
            .replace("instrumented", json.dumps(len(sys.argv) > 2))
        )
    launch = fixture(contents, tmp / "test", sidebar)
    if len(sys.argv) > 2:
        launch[0] = sys.argv[2]
        launch[2] += "," + str(action)
        (tmp / "test/Default").mkdir(exist_ok=True)
        (tmp / "test/Default/Preferences").write_text(
            json.dumps({"extensions": {"pinned_extensions": [eid]}})
        )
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
            for _ in range(700 if len(sys.argv) > 2 else 130):
                if p.poll() is not None:
                    break
                time.sleep(0.1)
                if (
                    len(sys.argv) > 2
                    and _ > (70 if os.environ.get("COVE_TEST_GESTURES") else 300)
                    and _ % 5 == 0
                    and b"COVE toolbar editor=" in (tmp / "errors").read_bytes()
                ):
                    break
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
    if len(sys.argv) > 2:
        assert "COVE panel buffers=2" in lines
    raw = (tmp / "desk/session.json").read_text()
    state = json.loads(raw)
    if os.environ.get("COVE_TEST_GESTURES"):
        released = lines.index("COVE scene released")
        assert "COVE scene decoded" in lines[:released]
        assert "COVE scene decoded" in lines[released + 1 :]
        assert {"/typed-external", "/blank"} <= site.hits
        assert {
            "/typed",
            "/verified/peek/true/true",
            "/verified/split/true/false",
            "/verified/allow",
            "/verified/restore",
        } <= site.hits
        assert not any(
            t["url"] == base + "/peek" for t in state["tabs"] + state["archive"]
        )
        assert any(t["url"] == base + "/split" for t in state["tabs"])
        print("PASS")
        sys.exit(0)
    pages = [
        (t["url"].replace(base, ""), t["pin"] is not None)
        for t in state["tabs"]
        if t["url"].startswith(base)
    ]
    print("Stored local pages", pages)
    assert ("/after", True) in pages and all(path != "/first" for path, _ in pages)
    assert "/private" in site.hits and "private" not in raw and "synthetic" not in raw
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
        assert all(
            row[2] and row[4] + row[5] + 7 == row[6]
            for row in windows
            if row[1] not in [16, 21, 24, 28]
        )
        assert len({row[0] for row in windows}) >= 3
        assert any(row[0] == 2 and row[3] > 0 for row in windows)
        assert all(row[3] == 0 for row in windows if row[0] == 3)
        assert FIRST_CLICKS <= site.hits, FIRST_CLICKS - site.hits
        assert "COVE chrome 87 visible=1" in lines
        assert {"/typed-private", "/typed-private-tab", "/pinned-action"} <= site.hits
        narrow = next(s for s in lines if s.startswith("COVE narrow "))
        match = re.match(r"COVE narrow key=1 width=(\d+) height=(\d+)", narrow)
        assert match, narrow
        width, height = map(int, match.groups())
        assert 280 <= width <= 710 and height > 260
        assert f"/clicked/140/130/{width}/{height}" in site.hits
        assert "COVE toolbar editor=1" in lines
        assert "COVE privateRows=2 switched=1" in lines
        fullscreen = [
            re.match(
                r"COVE full=1 private=(\d) stripHidden=1 visible=1 width=(\d+) height=(\d+) sidebar=(\d+)",
                line,
            )
            for line in lines
        ]
        modes = set()
        for match in filter(None, fullscreen):
            private, width, height, inset = map(int, match.groups())
            modes.add((private, inset))
            assert f"/clicked/150/{height - 23}/{width}/{height}" in site.hits
        assert modes == {(1, 250), (0, 0)}
        if os.environ.get("COVE_TEST_FULLSCREEN_RESET"):
            for private in (0, 1):
                assert f"COVE fullscreen reset private={private}" in lines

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
