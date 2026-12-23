// Invoked by features.py only. The pipe is private to this disposable browser.
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {createServer} from 'node:http';
import {readFileSync, writeFileSync, existsSync} from 'node:fs';
import {resolve} from 'node:path';
import {once} from 'node:events';
import {setTimeout as delay} from 'node:timers/promises';

const [engine, ...args] = process.argv.slice(2);
assert(args.includes('--user-data-dir=' + resolve('data')));
assert(args.includes('--use-mock-keychain'));
assert.equal(process.env.COVE_WORKSPACE, resolve('desk'));
const pass = test => console.log('PASS', test);
async function until(description, attempt, timeout = 8000) {
    const end = Date.now() + timeout;
    while (Date.now() < end) {
        const value = await attempt();
        if (value) return value;
        await delay(60);
    }
    throw Error('Timed out waiting for ' + description);
}

function install(version) {
    writeFileSync('extra/manifest.json', JSON.stringify({
        manifest_version:3, name:'Local disable test', version,
        content_scripts:[{matches:['http://127.0.0.1/*'],js:['content.js']}]
    }));
    writeFileSync('extra/content.js', 'document.documentElement.dataset.extra="yes";');
    writeFileSync('action/manifest.json', JSON.stringify({
        manifest_version:3, name:'Local feature action', version,
        permissions:['tabs','storage'], background:{service_worker:'worker.js'},
        action:{default_popup:'popup.html'},
        content_scripts:[{matches:['http://127.0.0.1/*'],js:['content.js']}]
    }));
    writeFileSync('action/worker.js', 'chrome.runtime.onInstalled.addListener(()=>{});');
    writeFileSync('action/content.js', 'document.documentElement.dataset.version=chrome.runtime.getManifest().version;');
    writeFileSync('action/popup.html', '<!doctype html><title>Local action</title><body><script src="popup.js"></script>');
    writeFileSync('action/popup.js', `
        chrome.tabs.query({active:true,currentWindow:true}).then(([tab])=>{
            document.body.textContent = tab.title;
            chrome.storage.local.set({popup:{id:tab.id,win:tab.windowId,url:tab.url}});
        });
    `);
}

// Use one request and response stream inherited over descriptors 3 and 4.
// No debugging port, log files, network captures or real browser profiles.
function protocol(child) {
    let counter = 0, buffer = '';
    const pending = new Map();
    const listeners = new Set();
    child.stdio[4].setEncoding('utf8').on('data', data => {
        const frames = (buffer + data).split('\0');
        buffer = frames.pop();
        for (const frame of frames) {
            const message = JSON.parse(frame);
            if (message.id) {
                pending.get(message.id)?.(message);
                pending.delete(message.id);
            } else for (const callback of listeners) callback(message);
        }
    });
    const call = (method, params={}, sessionId) => new Promise((fulfil, reject) => {
        const id = ++counter;
        const timeout = Error('No reply to ' + method);
        const timer = setTimeout(() => {
            pending.delete(id);
            reject(timeout);
        }, 15000);
        pending.set(id, ({error,result}) => {
            clearTimeout(timer);
            if (error) reject(Error(method + ': ' + error.message));
            else fulfil(result);
        });
        child.stdio[3].write(JSON.stringify({method,params,sessionId,id}) + '\0');
    });
    const targets = async () => (await call('Target.getTargets')).targetInfos;
    async function attach(predicate) {
        const target = await until('browser target', async () => (await targets()).find(predicate));
        const {sessionId} = await call('Target.attachToTarget', {targetId:target.targetId,flatten:true});
        const send = (name, params) => call(name,params,sessionId);
        async function evaluate(expression) {
            const {result,exceptionDetails} = await send('Runtime.evaluate', {
                expression, returnByValue:true, awaitPromise:true
            });
            if (exceptionDetails) throw Error(exceptionDetails.exception?.description || exceptionDetails.text);
            return result.value;
        }
        return {evaluate,send,target,sessionId};
    }
    return {call,targets,attach,listeners};
}

let shop, provider, requests = 0;
const completed = {login:0,checkout:0};
const server = createServer((req, res) => {
    const path = req.url;
    res.setHeader('Cache-Control','no-store');
    res.setHeader('Content-Type','text/html; charset=utf-8');
    if (path === '/tracker.js') {
        requests++;
        res.setHeader('Content-Type','text/javascript');
        return res.end('window.trackerRan=true;');
    }
    if (req.method==='POST' && ['/login','/checkout'].includes(path)) {
        if (req.headers.origin!==shop || (path==='/checkout' && completed.login!==1)) {
            res.writeHead(403);
        } else {
            completed[path.slice(1)]++;
            res.writeHead(204);
        }
        return res.end();
    }
    if (path === '/start') {
        res.writeHead(302, {Location:provider+'/identity'});
        return res.end();
    }
    if (path === '/identity') return res.end(`
        <title>Local sign-in</title>
        <a id="ok" href="${shop}/callback?code=local-marker-only">Return</a>`);
    if (path === '/callback?code=local-marker-only') return res.end('<title>Local callback</title>Returned');
    if (path === '/login' || path === '/checkout') return res.end(`
        <title>Test provider</title>
        <button id="ok" onclick="finish('ok')">Complete</button>
        <button id="cancel" onclick="finish('cancel')">Cancel</button>
        <script>
            function finish(choice) {
                opener.postMessage(location.pathname+':'+choice, '${shop}');
                window.close();
            }
        </script>`);
    if (['/','/next','/other'].includes(path)) return res.end(`
        <!doctype html><title>Local store</title>
        <script src="${provider}/tracker.js"></script>
        <a id="redirect" href="/start">Redirect</a>
        <button id="login" onclick="begin('/login')">Sign in</button>
        <button id="checkout" onclick="begin('/checkout')">Sandbox checkout</button>
        <button id="accept" onclick="localStorage.consent='yes'">Accept</button>
        <button id="decline" onclick="localStorage.consent='no'">Decline</button>
        <input id="upload" type="file">
        <script>
            let child;
            function begin(path) {
                window.reply='';
                child=open('${provider}'+path, '_blank', 'popup,width=520,height=440');
            }
            onmessage=async e=>{
                if (e.origin!=='${provider}' || e.source!==child) return;
                if (['/login:ok','/checkout:ok'].includes(e.data)) {
                    const reply=await fetch(e.data.split(':')[0],{method:'POST'});
                    if (!reply.ok) return;
                }
                window.reply=e.data;
            };
        </script>`);
    res.writeHead(404);
    res.end();
});

async function click(page, id) {
    // Navigation can finish before the new document is ready for hit testing.
    const point = await page.evaluate(`(async()=>{
        await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)));
        const target=document.querySelector('#${id}');
        const r=target.getBoundingClientRect();
        if (document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)!==target)
            throw Error('Test control is obscured');
        return {x:r.x+r.width/2,y:r.y+r.height/2};
    })()`);
    for (const type of ['mousePressed','mouseReleased'])
        await page.send('Input.dispatchMouseEvent', {type,...point,button:'left',clickCount:1});
}

async function ready(page, url) {
    await until('loaded page ' + url, async () => {
        try {
            return await page.evaluate(`location.href===${JSON.stringify(url)} && document.readyState==='complete'`);
        } catch (e) {
            if (!/context/i.test(e.message)) throw e;
        }
    });
}
async function go(page, url) {
    const {errorText} = await page.send('Page.navigate', {url});
    assert(!errorText,errorText);
    await ready(page, url);
}

async function checks(browser,prior) {
    const {attach,targets} = browser;
    const page = await attach(t=>t.type==='page' && t.url.startsWith(shop));
    await ready(page, shop+'/');
    const {evaluate:worker} = await attach(t=>t.type==='service_worker' && t.url.includes('opjciplnnhjcihlmfbhacgfiaelhilck'));
    await until("worker startup", () => worker("!!globalThis.chrome?.tabs"));
    const tab = await until('active local page',()=>worker(`chrome.tabs.query({active:true,lastFocusedWindow:true}).then(rows=>rows.find(t=>t.url==='${shop}/'))`));
    assert.equal(tab.url, shop+'/');
    if (prior) {
        pass('profile reopened at test site');
        return extensions(browser,worker,page,tab,prior);
    }
    const saved = () => existsSync('desk/session.json') && readFileSync('desk/session.json','utf8');
    await until('native workspace write', () => saved() && saved().includes(shop+'/'));
    assert(await worker('!!port'));
    pass('native messaging and workspace write');
    assert.equal(requests,0);
    const change = op => worker(`command({event:'browser',value:{
        op:'${op}',live:${tab.id},win:${tab.windowId},site:'127.0.0.1',exception:'127.0.0.1'
    }})`);
    await change('allowTrackers');
    await go(page, shop+'/next');
    assert.equal(await page.evaluate('window.trackerRan'),true);
    assert.equal(requests,1);
    await change('blockTrackers');
    await go(page, shop+'/');
    assert.equal(await page.evaluate('!!window.trackerRan'),false);
    assert.equal(requests,1);
    pass('third-party script blocked, allowed for site and blocked again');
    for (const [id,choice,url] of [['accept','yes','/next'],['decline','no','/']]) {
        await click(page,id);
        await until('consent changed before navigation',async()=>await page.evaluate('localStorage.consent')===choice);
        await go(page,shop+url);
        assert.equal(await page.evaluate('localStorage.consent'),choice);
    }
    pass('accept and decline consent persisted across navigation');
    await click(page,'redirect');
    await ready(page,provider+'/identity');
    await click(page,'ok');
    await ready(page,shop+'/callback?code=local-marker-only');
    await worker('refresh()');
    await until('callback snapshot',()=>worker("previous.includes('local-marker-only')"));
    await delay(200);
    assert(!saved().includes('local-marker-only'));
    await go(page,shop+'/');
    await until('native return from sign-in', () => saved().includes(shop+'/'));
    pass('cross-origin redirect, return and workspace callback filtering');
    for (const kind of ['login','checkout']) {
        for (const choice of ['cancel','ok']) {
            await click(page,kind);
            const url = provider+'/'+kind;
            const popup = await attach(t=>t.type==='page' && t.url===url);
            await ready(popup,url);
            assert.equal(popup.target.openerId,page.target.targetId);
            await click(popup,choice);
            await until('popup response',async()=>await page.evaluate('window.reply')==='/'+kind+':'+choice);
            await until('popup close',async()=>!(await targets()).some(t=>t.targetId===popup.target.targetId));
            assert.equal(await page.evaluate('location.href'),shop+'/');
            assert.equal(completed[kind],choice==='ok'?1:0);
            pass('local '+kind+' popup '+choice);
        }
    }
    assert.equal(requests,1);
    await webauthn(page);
    await dialogs(browser,page);
    return extensions(browser,worker,page,tab);
}

// Exercise only synthetic credentials on our own loopback origin.
async function webauthn(page) {
    await go(page,provider+'/identity');
    await page.send('WebAuthn.enable',{enableUI:false});
    try {
        for (const transport of ['internal','usb']) {
            const platform = transport === 'internal';
            const {authenticatorId} = await page.send('WebAuthn.addVirtualAuthenticator',{
                options:{protocol:'ctap2',transport,hasResidentKey:platform,
                    hasUserVerification:platform,isUserVerified:platform,automaticPresenceSimulation:true}
            });
            try {
                const ok = await page.evaluate(`(async()=>{
                    if (location.origin!==${JSON.stringify(provider)}) return false;
                    const platform=${platform};
                    const random=()=>crypto.getRandomValues(new Uint8Array(32));
                    const userVerification=platform?'required':'discouraged';
                    const user={id:random(),name:'local',displayName:'Local test'};
                    const key=await navigator.credentials.create({publicKey:{
                        challenge:random(),rp:{id:'localhost',name:'Local test'},user,
                        pubKeyCredParams:[{type:'public-key',alg:-7}],timeout:6000,
                        authenticatorSelection:{authenticatorAttachment:platform?'platform':'cross-platform',
                            residentKey:platform?'required':'discouraged',userVerification}
                    }});
                    const reply=await navigator.credentials.get({publicKey:{
                        rpId:'localhost',challenge:random(),timeout:6000,userVerification,
                        allowCredentials:platform?[]:[{type:'public-key',id:key.rawId,transports:['usb']}]
                    }});
                    const data=JSON.parse(new TextDecoder().decode(reply.response.clientDataJSON));
                    return key.id===reply.id && data.type==='webauthn.get' && data.origin===location.origin &&
                        reply.response.signature.byteLength>0 && (!platform ||
                            user.id.every((b,i)=>b===new Uint8Array(reply.response.userHandle)[i]));
                })()`);
                assert.equal(ok,true);
                pass(platform?'virtual platform passkey registration and use':'virtual USB security key registration and use');
            } finally {
                await page.send('WebAuthn.removeVirtualAuthenticator',{authenticatorId});
            }
        }
    } finally {
        await page.send('WebAuthn.disable');
    }
    await go(page,shop+'/');
}

async function dialogs({call,listeners},page) {
    const status = () => page.evaluate("navigator.permissions.query({name:'notifications'}).then(p=>p.state)");
    const before = await status();
    assert.equal(before,'prompt');
    for (const state of ['denied','granted']) {
        await call('Browser.setPermission',{permission:{name:'notifications'},setting:state,origin:shop});
        assert.equal(await status(),state);
        await go(page,provider+'/identity');
        assert.equal(await status(),'prompt');
        await go(page,shop+'/');
        assert.equal(await status(),state);
    }
    await call('Browser.resetPermissions');
    assert.equal(await status(),before);
    pass('per-origin notification permission states, isolation and reset');

    const filename = resolve('local.txt');
    writeFileSync(filename,'local upload');
    await page.send('Page.enable');
    await page.evaluate("document.querySelector('#upload').oncancel=()=>window.cancelled=true; true");
    await page.send('Page.setInterceptFileChooserDialog',{enabled:true,cancel:true});
    await click(page,'upload');
    await until('upload cancellation',()=>page.evaluate('window.cancelled'));
    assert.equal(await page.evaluate("document.querySelector('#upload').files.length"),0);
    let chooser;
    const observe = event => {
        if (event.sessionId===page.sessionId && event.method==='Page.fileChooserOpened') chooser=event.params;
    };
    listeners.add(observe);
    await page.send('Page.setInterceptFileChooserDialog',{enabled:true,cancel:false});
    await click(page,'upload');
    await until('file chooser event',()=>chooser);
    listeners.delete(observe);
    assert.equal(chooser.mode,'selectSingle');
    await page.send('DOM.setFileInputFiles',{backendNodeId:chooser.backendNodeId,files:[filename]});
    assert.equal(await page.evaluate("document.querySelector('#upload').files[0].text()"),'local upload');
    await page.send('Page.setInterceptFileChooserDialog',{enabled:false});
    pass('intercepted upload cancellation and file selection');

    const {data} = await page.send('Page.printToPDF');
    const bytes = Buffer.from(data,'base64');
    assert.equal(bytes.subarray(0,5).toString(),'%PDF-');
    assert(bytes.subarray(-64).includes('%%EOF'));
    pass('PDF printing in memory');

    const folder = resolve('downloads');
    await call('Browser.setDownloadBehavior',{behavior:'allow',downloadPath:folder});
    await page.evaluate(`document.body.insertAdjacentHTML('afterbegin','<a id="save" download="copy.txt" href="data:text/plain,sample">Save</a>')`);
    await click(page,'save');
    await until('saved download',()=>existsSync(folder+'/copy.txt'));
    assert.equal(readFileSync(folder+'/copy.txt','utf8'),'sample');
    pass('download in temporary profile');
}

async function extensions({attach,targets},worker,page,tab,prior) {
    const sample = await worker("chrome.management.getAll().then(list=>list.find(x=>x.name==='Local feature action'))");
    assert.equal(sample.version,prior?'1.1':'1.0');
    assert.equal(sample.installType,'development');
    const id = sample.id;
    const root = 'chrome-extension://'+id+'/';
    const action = await attach(t=>t.type==='service_worker' && t.url===root+'worker.js');
    await until('action worker startup',()=>action.evaluate('!!globalThis.chrome?.action'));
    const version = page=>page.evaluate('document.documentElement.dataset.version');
    await until('content injection',async()=>await version(page)===sample.version);
    async function open(tab,url) {
        await action.evaluate("chrome.storage.local.remove('popup')");
        await action.evaluate('chrome.action.openPopup({windowId:'+tab.windowId+'})');
        const seen = await until('popup report',()=>action.evaluate("chrome.storage.local.get('popup').then(x=>x.popup)"));
        assert.deepEqual(seen,{id:tab.id,win:tab.windowId,url});
        const popup = await attach(t=>t.url===root+'popup.html');
        await popup.evaluate('setTimeout(()=>window.close(),10);true');
        await until('popup closed',async()=>!(await targets()).some(t=>t.url===root+'popup.html'));
    }
    if (prior) {
        assert.equal(prior,id);
        assert.equal(await action.evaluate("chrome.storage.local.get('persist').then(x=>x.persist)"),42);
        await open(tab,shop+'/');
        pass('unpacked extension update at restart, storage, content and popup');
        await action.evaluate('setTimeout(()=>chrome.management.uninstallSelf({showConfirmDialog:false}),50);true');
        await until('extension removal',()=>worker(`chrome.management.getAll().then(rows=>!rows.some(x=>x.id==='${id}'))`));
        await go(page,shop+'/next');
        assert.equal(await version(page),undefined);
        pass('extension self-removal and stop content injection');
        return;
    }
    await open(tab,shop+'/');
    await go(page,shop+'/next');
    await open(tab,shop+'/next');
    const other = await worker(`chrome.windows.create({url:'${shop}/other',focused:true}).then(w=>w.tabs[0])`);
    const second = await attach(t=>t.type==='page' && t.url===shop+'/other');
    await ready(second,shop+'/other');
    await open(other,shop+'/other');
    await worker('chrome.windows.remove('+other.windowId+')');
    await page.send('Page.bringToFront');
    pass('action popup active tab after navigation and in a second window');

    const extra=await worker("chrome.management.getAll().then(list=>list.find(x=>x.name==='Local disable test'))");
    assert.equal(extra.installType,'development');
    assert.equal(await page.evaluate('document.documentElement.dataset.extra'),'yes');
    await worker(`chrome.management.setEnabled('${extra.id}',false)`);
    assert.equal(await worker(`chrome.management.get('${extra.id}').then(x=>x.enabled)`),false);
    await go(page,shop+'/');
    assert.equal(await page.evaluate('document.documentElement.dataset.extra'),undefined);
    pass('disable extension and stop content injection');
    await action.evaluate('chrome.storage.local.set({persist:42})');
    assert.equal(await action.evaluate("chrome.storage.local.get('persist').then(x=>x.persist)"),42);
    return id;
}

server.listen(0,'127.0.0.1');
await once(server,'listening');
shop = 'http://127.0.0.1:'+server.address().port;
provider = 'http://localhost:'+server.address().port;
async function launch(version,prior) {
    install(version);
    const child = spawn(engine,[...args,'--remote-debugging-pipe',shop+'/'],{
        stdio:['ignore','ignore','ignore','pipe','pipe']
    });
    const done = once(child,'exit');
    let closing = false;
    try {
        const browser = protocol(child);
        const result = await checks(browser,prior);
        await browser.call('Browser.close');
        closing = true;
        return result;
    } finally {
        const timer = setTimeout(()=>child.kill('SIGKILL'),15000);
        if (!closing) child.kill();
        const [code] = await done;
        clearTimeout(timer);
        if (closing) assert.equal(code,0,'unclean browser exit');
    }
}
try {
    const prior = await launch('1.0');
    assert(prior);
    await launch('1.1',prior);
} finally {
    server.close();
}
