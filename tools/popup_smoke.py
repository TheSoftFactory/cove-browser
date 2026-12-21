"""Test native popup semantics in a temporary Cove profile with two loopback sites."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
from urllib.parse import urlsplit

MARKER = 'SYNTHETIC_0F542'
events = []
finished = threading.Event()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        size = min(80, int(self.headers.get("Content-Length", "0")))
        if self.path != '/grant' or self.rfile.read(size) != b'step=local':
            self.send_error(400)
            return
        events.append('/post')
        self.do_GET()

    def do_GET(self):
        path = urlsplit(self.path).path
        if path != '/favicon.ico':
            events.append(path)
        html = ''
        cookie = ''
        code = 200
        if path == '/start':
            cookie = 'demo=sandbox; Path=/; HttpOnly; SameSite=Lax'
            html = """<script>
            const provider='PROVIDER';
            let child;
            window.addEventListener('message', e=>{
              if(e.source!==child || e.origin!==location.origin || e.data!=='verified') return;
              fetch('/message');
              const watch=setInterval(()=>{
                if(child.closed){clearInterval(watch);fetch('/closed')}
              },150);
            });
            setTimeout(()=>{
              if('INITIAL'==='noopener'){
                window.open(provider+'/separate','_blank','popup,noopener');
                return
              }
              child=window.open('INITIAL'==='form'?'about:blank':'INITIAL','coveSignIn','popup,width=480,height=640');
              if(!child){fetch('/null');return}
              fetch('/handle');
              if(window.open(provider+'/extra'))fetch('/too-many');
              if('INITIAL'==='about:blank')child.location=provider+'/grant';
              if('INITIAL'==='form'){
                const form=document.createElement('form');
                form.method='post';form.target='coveSignIn';form.action=provider+'/grant';
                form.innerHTML='<input name=step value=local>';
                document.body.append(form);form.submit();
              }
            },600);
            </script>""".replace('PROVIDER', provider).replace('INITIAL', initial)
        elif path == '/separate':
            html = """<script>fetch(opener===null?'/disconnected':'/unexpected-opener')</script>"""
        elif path == '/grant':
            if 'demo=' in self.headers.get('Cookie', ''):
                events.append('/wrong-cookie')
            html = """<script>
              try { void opener.document.body;fetch('/read-cross-origin') }
              catch(e){ if(e.name==='SecurityError') fetch('/cross-origin-blocked'); }
              setTimeout(()=>location.replace('CALLBACK'),300);
            </script>""".replace('CALLBACK', origin + '/cb?code=' + MARKER + '&state=fixture')
        elif self.path == '/cb?code=' + MARKER + '&state=fixture':
            if self.headers.get('Cookie') == 'demo=sandbox':
                events.append('/cookie')
            html = """<script>if(window.opener){
                opener.postMessage('verified',location.origin);
                setTimeout(()=>window.close(),450);
              }else{fetch('/no-opener')}</script>"""
        else:
            code = 204
        self.send_response(code)
        if cookie:
            self.send_header('Set-Cookie', cookie)
        self.send_header('Cache-Control', 'no-store')
        self.send_header('Content-Type', 'text/html')
        self.end_headers()
        if code == 200:
            self.wfile.write(('<!doctype html><title>Popup test</title>' + html).encode())
        if path in ['/closed', '/disconnected']:
            finished.set()


def run(exe, root):
    events.clear()
    finished.clear()
    proc = subprocess.Popen([exe, origin + '/start'], env=dict(os.environ, COVE_PROFILE=str(root)))
    try:
        finished.wait(12)
        time.sleep(1.3)
        assert proc.poll() is None
        expected = {'/start', '/handle', '/grant', '/cross-origin-blocked',
                    '/cb', '/cookie', '/message', '/closed'}
        if initial == 'form':
            expected.add('/post')
        if initial == 'noopener':
            expected = {'/start', '/separate', '/disconnected'}
        assert set(events) == expected, events
        for p in root.glob('*.json'):
            assert MARKER not in p.read_text()
        assert not any('/cb' in t['url'] for t in json.loads((root / 'session.json').read_text())['tabs'])
        print('PASS', initial, sorted(expected), 'session privacy', flush=True)
    finally:
        if proc.poll() is None:
            proc.terminate()
        proc.wait(10)


if __name__ == '__main__':
    with ThreadingHTTPServer(('127.0.0.1', 0), Handler) as server, tempfile.TemporaryDirectory() as temp:
        origin = f'http://127.0.0.1:{server.server_port}'
        provider = f'http://localhost:{server.server_port}'
        threading.Thread(target=server.serve_forever, daemon=True).start()
        for n, initial in enumerate([provider + '/grant', 'about:blank', 'form', 'noopener']):
            run(Path(sys.argv[1]).resolve(), Path(temp).resolve() / str(n))
        server.shutdown()
