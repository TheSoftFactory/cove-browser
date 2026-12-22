"""Exercise the packaged workspace in a throwaway browser. No user data or debugging port."""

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

contents = Path(sys.argv[1]).resolve() / "Contents"
origin = "chrome-extension://opjciplnnhjcihlmfbhacgfiaelhilck/"
source = (Path(__file__).resolve().parents[1] / "src/main.rs").read_text()
flags = re.findall(
    r'"(--[^"]+)"', source.split("const BROWSER_FLAGS:")[1].split("];")[0]
)


class Private(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path == "/private":
            self.server.visited = True
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b"<title>Private window</title>")


with (
    tempfile.TemporaryDirectory() as tmp,
    http.server.ThreadingHTTPServer(("127.0.0.1", 0), Private) as server,
):
    server.visited = False
    threading.Thread(target=server.serve_forever, daemon=True).start()
    root = Path(tmp).resolve()
    home = root / "profile"
    hosts = home / "NativeMessagingHosts"
    hosts.mkdir(parents=True)
    for role, exe in [("panel", "cove-lab"), ("desk", "cove-desk")]:
        name = "org.cove." + role
        host = {
            "name": name,
            "description": "Cove test",
            "type": "stdio",
            "path": str(contents / "MacOS" / exe),
            "allowed_origins": [origin],
        }
        (hosts / (name + ".json")).write_text(json.dumps(host))
    ext = root / "sidebar"
    shutil.copytree(contents / "Resources/sidebar", ext)
    with (ext / "workspace.html").open("a") as html:
        html.write('<script src="fixture.js"></script>')
    # Drive only the packaged extension's local UI in this temporary copy.
    (ext / "fixture.js").write_text(
        """
async function check() {
    const pause=ms=>new Promise(done=>setTimeout(done,ms));
    for(let i=0;i<50 && !s;i++)await pause(100);
    if(!s || !$('list').children.length) throw Error('Initial render');
    if(typeof Uint8Array.fromHex!=='function')throw Error('Byte stream unavailable');
    send('addSpace',{text:'Lab test'});
    await pause(300);
    if(s.spaces.at(-1).name!=='Lab test')throw Error('Space');
    send('addFolder',{text:'Saved'});
    send('capture',{text:'https://example.org/one',title:'Check'});
    send('saveBoard',{id:0,board:{id:0,title:'Canvas',cards:[],strokes:[]}});
    send('saveRule',{rule:{kind:'domain',pattern:'example.org',source:'Mail',target:'space',space:2,enabled:true}});
    await pause(500);
    if(!s.boards.length||!s.rules.length||!s.tabs.some(t=>t.title==='Check'))throw Error('Model');
    openTools('traffic');
    await pause(100);
    if(!$('dialog').innerText.length)throw Error('Tools');
    dismiss();
    send('addFolder',{text:'Rendered'});
    const w=await chrome.windows.getCurrent();
    const first=await chrome.tabs.create({windowId:w.id,url:'about:blank'});
    const second=await chrome.tabs.create({windowId:w.id,splitWithTabId:first.id,url:'about:blank'});
    await pause(300);
    const a=await chrome.tabs.get(first.id), b=await chrome.tabs.get(second.id);
    if(!(a.splitViewId>=0 && a.splitViewId===b.splitViewId))throw Error('Split');
    await chrome.tabs.unsplit(a.splitViewId);
    await chrome.tabs.remove([first.id,second.id]);
    send('addFolder',{text:'Split'});
    const target='http://127.0.0.1:PORT/private';
    await chrome.windows.create({url:target,incognito:true});
    await pause(1200);
    if((await chrome.tabs.query({})).some(t=>t.url===target))throw Error('Private visible to extension');
    send('addFolder',{text:'Done'});
}
check().catch(e=>send('addFolder',{text:'Error '+e.message}));
""".replace("PORT", str(server.server_port))
    )
    if len(sys.argv) == 2:
        with (ext / "worker.js").open("a") as worker:
            worker.write(
                "\nchrome.runtime.onInstalled.addListener(()=>chrome.tabs.create({url:deskURL}));\n"
            )
    engine = contents / "Helpers/Chromium.app/Contents/MacOS/Chromium"
    if len(sys.argv) > 2:
        engine = Path(sys.argv[2]).resolve()
    session = root / "desk" / "session.json"
    with (root / "output").open("wb") as output:
        process = subprocess.Popen(
            [
                str(engine),
                "--user-data-dir=" + str(home),
                "--load-extension=" + str(ext),
                "--use-mock-keychain",
                *flags,
                "about:blank",
            ],
            stdin=subprocess.DEVNULL,
            stdout=output,
            stderr=output,
            env=dict(os.environ, COVE_WORKSPACE=str(session.parent)),
        )
        try:
            names = []
            for _ in range(130):
                time.sleep(0.1)
                if session.exists():
                    model = json.loads(session.read_bytes())
                    names = [item["name"] for item in model["spaces"][-1]["folders"]]
                    if any(x == "Done" or x.startswith("Error") for x in names):
                        break
            print("Workspace markers", names)
            assert server.visited, "Private window failed to navigate"
            assert names == ["Saved", "Rendered", "Split", "Done"]
        finally:
            if process.poll() is None:
                process.terminate()
            process.wait(12)
            server.shutdown()
    if len(sys.argv) > 2:
        layouts = [
            line
            for line in (root / "output").read_text(errors="replace").splitlines()
            if line.startswith("layout ")
        ]
        print(*layouts, sep="\n")
        assert len(layouts) == 4 and all("visible=1 mounted=1" in x for x in layouts)
        assert "{284, 716}" in layouts[2] and "{816, 750}" in layouts[2]
    import sqlite3

    with sqlite3.connect(
        (home / "Default/History").as_uri() + "?mode=ro", uri=True
    ) as db:
        assert not db.execute(
            "SELECT 1 FROM urls WHERE url LIKE '%/private'"
        ).fetchall()
    print(
        "Private page reached loopback, hidden from extension and absent from regular history"
    )
