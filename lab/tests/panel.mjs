import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {createHash} from 'node:crypto';
const manifest=JSON.parse(readFileSync('sidebar/manifest.json'));
assert.deepEqual(manifest.permissions.sort(),['nativeMessaging','tabs']);
assert.equal(manifest.host_permissions,undefined);
const id = createHash('sha256').update(Buffer.from(manifest.key,'base64')).digest('hex')
    .slice(0,32).replace(/./g, x => String.fromCharCode(97+parseInt(x,16)));
assert.equal(id,'opjciplnnhjcihlmfbhacgfiaelhilck');
const event=()=>({addListener(fn){this.fn=fn}});
const sent=[],actions=[];
const port={onMessage:event(),onDisconnect:event(),postMessage:x=>sent.push(x)};
const ops=new Proxy({}, {get:(_,k)=>async(...a)=>actions.push([k,...a])});
const chrome={runtime:{connectNative:()=>port,onStartup:event(),onInstalled:event()},
    action:{onClicked:event()},windows:{...ops,onFocusChanged:event(),update:ops.focus},
    tabs:{query:async()=>[{id:3,active:true,windowId:7,title:'Example',url:'https://example.org/private?token=redacted'},
        {id:8,windowId:7,incognito:true,title:'private'}],
        onActivated:event(),onCreated:event(),onRemoved:event(),onUpdated:event(),onMoved:event(),onAttached:event(),
        create:ops.create,update:ops.update,remove:ops.remove,reload:ops.reload}};
const ctx={chrome,URL,console,setTimeout,clearTimeout};
runInNewContext(readFileSync('sidebar/worker.js','utf8'),ctx);
await new Promise(r=>setTimeout(r,120));
const state=sent.at(-1);
assert.equal(state.tabs.length,1);
assert.equal(state.tabs[0].site,'example.org');
assert(!JSON.stringify(state).includes('private'));
for (const message of [{op:'close',id:8},{op:'close',id:-2},{op:'navigate',url:'file:///tmp'},{op:'eval'},null])
    await port.onMessage.fn(message);
assert.equal(actions.length,0);
await port.onMessage.fn({op:'select',id:3});
await port.onMessage.fn({op:'pin',id:3});
await port.onMessage.fn({op:'close',id:3});
await port.onMessage.fn({op:'extensions'});
assert.deepEqual(actions.map(a=>a[0]),['update','focus','update','remove','create','focus']);
assert.equal(actions[2][2].pinned,true);
assert.equal(actions[4][1].url,'chrome://extensions/');
console.log('Panel permissions, state minimization, private exclusions and command checks passed');
const example='abcdefghijklmnopabcdefghijklmnop';
const detail='https://chromewebstore.google.com/detail/a-tool/'+example;
for(const bad of ['http://chromewebstore.google.com/detail/'+example,
    'https://chromewebstore.google.com.evil.test/detail/'+example,
    'https://example.org/?id='+example,detail+'/extra',detail+'z',detail.replace('https://','https://name@')])
    assert.equal(ctx.listing(bad),'');
assert.equal(ctx.listing(detail+'?hl=en'),example);
assert.equal(ctx.listing('https://chromewebstore.google.com/detail/'+example),example);
assert.equal(ctx.listing('https://chromewebstore.google.com/detail/'+example+'/report'),'');
console.log('Store URL validation passed');
const demo={id:42,active:true,windowId:7,title:'Listing',url:detail};
chrome.tabs.query=async()=>[demo];
chrome.tabs.get=async()=>({...demo,url:'https://example.org/'});
await ctx.refresh();
const before=actions.length;
const request={op:'package',id:42,listing:example};
await port.onMessage.fn(request);
assert.equal(actions.length,before);
chrome.tabs.get=async()=>demo;
await port.onMessage.fn({...request,listing:example.replaceAll('a','b')});
assert.equal(actions.length,before);
await port.onMessage.fn(request);
assert.equal(actions.length,before+1);
const endpoint=new URL(actions.at(-1)[1].url);
assert.equal(endpoint.origin,'https://clients2.google.com');
assert.equal(endpoint.searchParams.get('x'),'id='+example+'&installsource=ondemand&uc');
console.log('On-demand download, wrong ID and stale page checks passed');
