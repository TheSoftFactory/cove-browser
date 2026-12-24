"""Exercise packaged Chromium's rule matcher and preference persistence in isolation."""

import http.server
import json
import os
import secrets
import shutil
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

from fixture import fixture

# These URLs are inputs to the browser's local matcher. None is fetched.
PROBE = r"""
(async()=>{
    const base=TEST_URL,dnr=chrome.declarativeNetRequest;
    const ok=(condition,message)=>{if(!condition)throw Error(message)};
    const page=await chrome.tabs.create({url:base,active:true});
    for(let i=0;i<50;i++){
        const t=await chrome.tabs.get(page.id);
        if(t.status==='complete'&&t.url===base)break;
        await new Promise(r=>setTimeout(r,100));
    }
    const tracker='https://www.google-analytics.com/analytics.js';
    async function blocked(url,initiator=base,type='script',topUrl=initiator){
        const result=await dnr.testMatchOutcome({url,initiator,type,topUrl,tabId:page.id});
        return result.matchedRules.some(rule=>rule.rulesetId==='tracking');
    }
    const change=(op,site='127.0.0.1')=>command({event:'browser',
        value:{op,site,exception:site,live:page.id,win:page.windowId}});
    const phase=await (await fetch(base+'phase')).text();
    if(phase==='first'){
        ok(dnr,'Missing network rules');
        ok(await blocked(tracker),'Third-party analytics ran by default');
        ok(await blocked('https://connect.facebook.net/en_US/fbevents.js'),'Pixel ran');
        ok(await blocked('https://www.googletagmanager.com/gtm.js?id=example'),'Tag manager ran');
        ok(!await blocked(tracker,'https://www.google-analytics.com/'),'First-party script blocked');
        for(const url of ['https://connect.facebook.net/en_US/sdk.js','https://accounts.google.com/gsi/client',
            'https://js.stripe.com/v3/','https://www.youtube.com/iframe_api',
            'https://www.google-analytics.com.example.org/analytics.js',
            'https://example.org/?domain=www.google-analytics.com']){
            ok(!await blocked(url),'Unexpected block '+url);
        }
        for(const type of ['image','media','xmlhttprequest','sub_frame','main_frame']){
            ok(!await blocked(tracker,base,type),'Blocked '+type);
        }
        await change('allowTrackers','example.org');
        ok(await blocked(tracker),'A stale click bypassed protection');
        await change('allowTrackers');
        ok(!await blocked(tracker),'Site exception failed');
        ok(!await blocked(tracker,'https://frame.example/','script',base),'Frame lost site exception');
        ok(await blocked(tracker,'https://other.example/'),'Exception leaked to another site');
        await change('trackingOff');
        ok(!await blocked(tracker,'https://other.example/'),'Profile switch failed');
    }else{
        ok(!await blocked(tracker,'https://other.example/'),'Profile setting lost on restart');
        await change('trackingOn');
        ok(await blocked(tracker,'https://other.example/'),'Could not turn blocking back on');
        ok(!await blocked(tracker),'Profile switch or restart erased site exception');
        await change('blockTrackers');
        ok(await blocked(tracker),'Could not remove site exception');
    }
    await fetch(base+'result',{method:'POST',body:'PASS'});
})().catch(e=>fetch(TEST_URL+'result',{method:'POST',body:String(e)}));
"""


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        s = self.server
        if self.path not in (s.route, s.route + "phase"):
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Content-Type", "text/plain")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(s.phase.encode())

    def do_POST(self):
        s = self.server
        size = int(self.headers.get("Content-Length", 0))
        if self.path != s.route + "result" or not 0 < size <= 500:
            self.send_error(404)
            return
        s.result = self.rfile.read(size).decode()
        self.send_response(204)
        self.end_headers()
        s.done.set()


def test(contents, sidebar):
    with (
        tempfile.TemporaryDirectory() as tmp,
        http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler) as web,
    ):
        web.route = "/" + secrets.token_hex(20) + "/"
        url = f"http://127.0.0.1:{web.server_port}{web.route}"
        ext = Path(tmp).resolve() / "sidebar"
        home = ext.parent / "data"
        shutil.copytree(sidebar, ext)
        manifest = ext / "manifest.json"
        data = json.loads(manifest.read_text())
        assert not data.get("host_permissions")
        assert data["incognito"] == "not_allowed"
        data["host_permissions"] = ["http://127.0.0.1/*"]
        manifest.write_text(json.dumps(data))
        with (ext / "worker.js").open("a") as stream:
            stream.write("\n;" + PROBE.replace("TEST_URL", json.dumps(url)))
        cmd = fixture(contents, home, ext)
        threading.Thread(target=web.serve_forever, daemon=True).start()
        try:
            for phase in ("first", "reopen"):
                web.phase = phase
                web.done = threading.Event()
                process = subprocess.Popen(
                    cmd,
                    env=dict(os.environ, COVE_WORKSPACE=str(home / "CoveDesk")),
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                )
                try:
                    assert web.done.wait(18), "No response from the test worker"
                    assert web.result == "PASS", web.result
                    print(phase, web.result, flush=True)
                finally:
                    process.terminate()
                    process.wait(12)
        finally:
            web.shutdown()


if __name__ == "__main__":
    bundle = Path(sys.argv[1]).resolve() / "Contents"
    source = Path("sidebar") if "--source" in sys.argv else bundle / "Resources/sidebar"
    test(bundle, source)
