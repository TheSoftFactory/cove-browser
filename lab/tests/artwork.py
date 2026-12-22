"""Build static GPUI artwork from the original offline Cove drawing functions."""

import base64
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

source = Path("../ui/app.js").read_text()
script = source[source.index("const paths =") : source.index("const host =")]
with tempfile.TemporaryDirectory() as d:
    html = Path(d) / "art.html"
    html.write_text(
        """<!doctype html><meta charset=utf-8><canvas style="width:1200px;height:900px" id=scene></canvas><script>const $=id=>document.getElementById(id);"""
        + Path("../ui/scene.js").read_text()
        + script
        + """
paint();
let assets={landscape:$('scene').toDataURL('image/png')};
let arr=Object.keys(paths).map(k=>[k,icon(k)]).concat(Object.entries(favicons).map(([key,val])=>[key,svg(val)]));
for(const [key,body] of [...arr])if(['cove','tools','sliders','import','x','search'].includes(key))arr.push([key+'-light',body.replaceAll('currentColor','#ffffff')]);
Promise.all(arr.map(async([key,body])=>{
 const raw=body.replace('<svg ','<svg xmlns="http://www.w3.org/2000/svg" width="72" height="72" ').replaceAll('currentColor','#292638');
 const pic=new Image();pic.src='data:image/svg+xml;base64,'+btoa(raw);await pic.decode();
 const c=document.createElement('canvas');c.width=c.height=72;c.getContext('2d').drawImage(pic,0,0);assets[key]=c.toDataURL();
})).then(()=>{document.body.textContent=JSON.stringify(assets);}).catch(e=>document.body.textContent='error'+e);
</script>"""
    )
    data = subprocess.check_output(
        [
            str(Path(sys.argv[1]).resolve() / "Contents/MacOS/Chromium"),
            "--headless",
            "--no-first-run",
            "--disable-background-networking",
            "--use-mock-keychain",
            "--user-data-dir=" + str(Path(d) / "test"),
            "--force-device-scale-factor=1.5",
            "--virtual-time-budget=3000",
            "--dump-dom",
            html.as_uri(),
        ],
        timeout=20,
        stderr=subprocess.DEVNULL,
    )
    body = data.decode().split("<body>")[-1].split("</body>")[0]
    if not body.startswith("{"):
        print(body[:140])
        raise SystemExit(1)
    assets = json.loads(body)
    for k, src in assets.items():
        assert re.fullmatch(r"[a-z0-9.-]+", k)
        (Path("art") / (k + ".png")).write_bytes(base64.b64decode(src.split(",")[1]))
    print(len(assets), "native assets")
