"""Test the packaged engine with a local-only extension in a disposable profile.
Usage: python3 tests/runtime.py '/absolute/path/Cove Lab.app' [--ubol verified-uBOL-folder]
Never pass a personal profile. No remote debugging, personal profiles or real credentials.
"""

import argparse
import base64
import hashlib
import http.server
import json
import os
import re
import shutil
import subprocess
import tempfile
import threading
import time
import urllib.parse
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("app", type=Path)
parser.add_argument("--ubol", type=Path)
parser.add_argument(
    "--idle", type=int, help="Measure a clean idle NetLog instead, in seconds"
)
args = parser.parse_args()
contents = args.app.resolve() / "Contents"
engine = contents / "Helpers/Chromium.app/Contents/MacOS/Chromium"
bridge = contents / "Resources/sidebar"
host = contents / "MacOS/cove-lab"
main = (Path(__file__).resolve().parents[1] / "src/main.rs").read_text()
flags = re.findall(r'"(--[^"]+)"', main.split("const BROWSER_FLAGS:")[1].split("];")[0])
assert "--disable-background-networking" in flags
key = json.loads((bridge / "manifest.json").read_text())["key"]
eid = "".join(
    chr(97 + int(c, 16)) for c in hashlib.sha256(base64.b64decode(key)).hexdigest()[:32]
)
origin = "chrome-extension://" + eid + "/"


class TestSite(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        path = self.path.partition("?")[0]
        self.server.hits.add(path)
        self.send_response(200)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        if path == "/":
            self.wfile.write(
                b"<title>Cove local test</title><main>Extension fixture</main>"
            )
            self.wfile.write(
                (
                    f'<img src="http://ad.doubleclick.net:{self.server.server_port}/unit.png">'
                ).encode()
            )


def fixture(path, root):
    path.mkdir()
    manifest = {
        "name": "Cove local extension test",
        "version": "1.0",
        "manifest_version": 3,
        "action": {"default_popup": "popup.html"},
        "background": {"service_worker": "background.js"},
        "permissions": [
            "tabs",
            "storage",
            "scripting",
            "management",
            "declarativeNetRequest",
            "webRequest",
        ],
        "host_permissions": ["http://127.0.0.1/*", "http://ad.doubleclick.net/*"],
        "content_scripts": [{"matches": ["http://127.0.0.1/*"], "js": ["content.js"]}],
    }
    (path / "manifest.json").write_text(json.dumps(manifest))
    (path / "popup.html").write_text("<title>Test action</title><p>Local popup</p>")
    (path / "content.js").write_text("""
if(location.pathname === '/') chrome.runtime.sendMessage('test').then(r=>{
    if(r==='ok') fetch('/content-ok');
});
""")
    (path / "background.js").write_text(
        """
const send = path => fetch('ENDPOINT'+path);
chrome.webRequest.onErrorOccurred.addListener(d=>{
    if (d.error==='net::ERR_BLOCKED_BY_CLIENT') send('blocked');
}, {urls:['http://ad.doubleclick.net/*']});
chrome.runtime.onMessage.addListener((msg,sender,reply)=>{
    if(msg!=='test'||!sender.tab) return;
    (async()=>{
        const tabId=sender.tab.id;
        await chrome.storage.local.set({fixture:1});
        if ((await chrome.storage.local.get('fixture')).fixture===1) await send('storage');
        const rows=await chrome.scripting.executeScript({target:{tabId},func:()=>document.title});
        if(rows[0].result==='Cove local test') await send('scripting');
        if((await chrome.tabs.get(tabId)).id===tabId) await send('tabs');
        const popup=await chrome.action.getPopup({tabId});
        if(popup.endsWith('popup.html')) await send('action');
        if((await chrome.management.getAll()).some(x=>x.enabled&&x.name.includes('uBlock Origin Lite')))
            await send('ubol');
        const w=await chrome.windows.get(sender.tab.windowId);
        for(let i=0;i<20;i++) {
            const [size]=await chrome.scripting.executeScript({target:{tabId},func:()=>innerWidth});
            const inset=w.width-size.result;
            if(inset>=245 && inset<280) {await send('layout');break;}
            await new Promise(done=>setTimeout(done,100));
        }
        await chrome.declarativeNetRequest.updateDynamicRules({removeRuleIds:[1],addRules:[{
            id:1,action:{type:'block'},condition:{urlFilter:'ENDPOINTdeny',resourceTypes:['xmlhttprequest']}
        }]});
        if((await chrome.declarativeNetRequest.getDynamicRules()).length===1) await send('rules');
        reply('ok');
    })().catch(()=>send('worker-error'));
    return true;
});
""".replace("ENDPOINT", root)
    )


def check_net(log):
    data = json.loads(log.read_bytes())
    kinds = {v: k for k, v in data["constants"]["logEventTypes"].items()}
    hosts = set()
    addresses = set()
    for event in data["events"]:
        params = event.get("params", {})
        for key in ("url", "original_url", "new_url"):
            if key in params:
                url = urllib.parse.urlsplit(params[key])
                if url.scheme in ("http", "https", "ws", "wss") and url.hostname:
                    hosts.add(url.hostname)
        if kinds[event["type"]] in (
            "TCP_CONNECT_ATTEMPT",
            "UDP_CONNECT",
            "UDP_CONNECTED",
            "QUIC_SESSION",
        ):
            for key in ("address", "peer_address", "remote_address"):
                if key in params:
                    addresses.add(params[key])
    print(
        "NetLog",
        len(data["events"]),
        "events. Network hosts",
        sorted(hosts),
        "socket destinations",
        sorted(addresses),
    )
    assert not hosts and not addresses


with (
    tempfile.TemporaryDirectory() as td,
    http.server.ThreadingHTTPServer(("127.0.0.1", 0), TestSite) as server,
):
    tmp = Path(td).resolve()
    profile = tmp / "data"
    messaging = profile / "NativeMessagingHosts"
    messaging.mkdir(parents=True)
    (messaging / "org.cove.panel.json").write_text(
        json.dumps(
            {
                "name": "org.cove.panel",
                "description": "Cove GPUI sidebar",
                "type": "stdio",
                "path": str(host),
                "allowed_origins": [origin],
            }
        )
    )
    server.hits = set()
    root = f"http://127.0.0.1:{server.server_port}/"
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    load = [shutil.copytree(bridge, profile / "CoveWorkspace")]
    opts = []
    if args.idle:
        opts += ["--log-net-log=" + str(tmp / "net.json")]
    else:
        fixture(tmp / "check", root)
        load.append(tmp / "check")
        if args.ubol:
            load.append(args.ubol.resolve())
        # No requests go to the real ad network. A control run must reach the loopback server.
        opts += [
            "--no-proxy-server",
            "--host-resolver-rules=MAP ad.doubleclick.net 127.0.0.1",
        ]
    assert all("," not in str(p) for p in load)
    cmd = [
        str(engine),
        "--user-data-dir=" + str(profile),
        "--load-extension=" + ",".join(map(str, load)),
        "--use-mock-keychain",
        *flags,
        *opts,
    ]
    with (tmp / "output").open("wb") as out:
        p = subprocess.Popen(
            cmd,
            stderr=out,
            stdout=out,
            env=dict(os.environ, COVE_WORKSPACE=str(tmp / "desk")),
        )
        try:
            time.sleep(4)
            assert p.poll() is None
            if args.idle:
                time.sleep(args.idle)
            else:
                subprocess.run(
                    cmd + [root], stdout=out, stderr=out, timeout=12, check=True
                )
                time.sleep(6)
                print("Loopback paths", sorted(server.hits), flush=True)
                assert {
                    "/tabs",
                    "/scripting",
                    "/action",
                    "/content-ok",
                    "/rules",
                    "/storage",
                    "/layout",
                } <= server.hits
                if args.ubol:
                    assert {
                        "/ubol",
                        "/blocked",
                    } <= server.hits and "/unit.png" not in server.hits
                else:
                    assert "/unit.png" in server.hits
            children = subprocess.check_output(
                ["ps", "-ax", "-o", "ppid=,comm="], text=True
            )
            assert any(
                line.strip().split(None, 1) == [str(p.pid), str(host)]
                for line in children.splitlines()
            )
        finally:
            if p.poll() is None:
                p.terminate()
            p.wait(15)
            server.shutdown()
    if args.idle:
        check_net(tmp / "net.json")
    print("PASS")
