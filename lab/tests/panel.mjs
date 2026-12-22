import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {createHash} from 'node:crypto';
const manifest=JSON.parse(readFileSync('sidebar/manifest.json'));
assert.deepEqual(manifest.permissions.sort(),['alarms','nativeMessaging','scripting','storage','tabs']);
assert.equal(manifest.host_permissions,undefined);
const id = createHash('sha256').update(Buffer.from(manifest.key,'base64')).digest('hex')
    .slice(0,32).replace(/./g, x => String.fromCharCode(97+parseInt(x,16)));
assert.equal(id,'opjciplnnhjcihlmfbhacgfiaelhilck');
const event=()=>({addListener(fn){this.fn=fn}});
const sent=[],actions=[];
const port={onMessage:event(),onDisconnect:event(),postMessage:x=>sent.push(x)};
const ops=new Proxy({}, {get:(_,k)=>async(...a)=>actions.push([k,...a])});
assert.equal(manifest.incognito,'not_allowed');
assert.equal(manifest.content_scripts,undefined);
assert.equal(manifest.externally_connectable,undefined);
const tabs=[
  {id:3,windowId:7,active:true,title:'Example',url:'https://example.org/'},
  {id:4,windowId:7,url:'chrome://newtab/'},
  {id:5,windowId:7,title:'Idle',url:'https://example.org/',autoDiscardable:true,status:'complete'},
  {id:8,windowId:7,incognito:true,title:'Private marker',url:'https://private.example/'}
];
const chrome={
 runtime:{connectNative:name=>{assert.equal(name,'org.cove.panel');return port},onStartup:event(),onInstalled:event()},
 action:{onClicked:event()},alarms:{onAlarm:event()},commands:{onCommand:event()},
 windows:{onFocusChanged:event(),onBoundsChanged:event(),onCreated:event(),onRemoved:event(),update:ops.focus,
    getAll:async()=>[{type:'normal',id:7,tabs},{id:8,incognito:true,tabs:[tabs[3]]}]},
 tabs:{query:async()=>tabs,get:async id=>tabs.find(t=>t.id===id),
    onActivated:event(),onCreated:event(),onRemoved:event(),onUpdated:event(),onMoved:event(),onAttached:event(),
    create:ops.create,update:ops.update,remove:ops.remove,reload:ops.reload,discard:ops.discard}
};
const ctx={chrome,URL,console,setTimeout,clearTimeout};
runInNewContext(readFileSync('sidebar/worker.js','utf8'),ctx);
const wait=ms=>new Promise(r=>setTimeout(r,ms));
await wait(140);
const state=sent.at(-1);
assert.equal(state.tabs.length,3);
assert.equal(state.windows.length,1);
assert.equal(state.tabs[1].home,true);
assert.equal(state.tabs[0].site,'example.org');
assert.equal(state.tabs[2].sleep,true);
assert(!JSON.stringify(state).toLowerCase().includes('private'));
const send=value=>port.onMessage.fn({event:'browser',value});
for(const m of [{op:'close',live:8},{op:'close',live:-2},{op:'launch',url:'file:///tmp'},
    {op:'launch',url:'https://user:pass@example.org/'},{op:'sleep',live:3,url:tabs[0].url},
    {op:'sleep',live:5,url:'https://changed.example/'},{op:'eval'},null])send(m);
await wait(20);
assert.equal(actions.length,0);
for(const op of ['select','pin','close','extensions'])send({op,live:3,pinned:true});
send({op:'sleep',live:5,url:tabs[2].url});
await wait(30);
assert.deepEqual(actions.map(a=>a[0]),['update','focus','update','remove','create','discard']);
assert.equal(actions[2][2].pinned,true);
assert.equal(actions[4][1].url,'chrome://extensions/');
chrome.tabs.onRemoved.fn(4,{isWindowClosing:false});
chrome.tabs.onRemoved.fn(5,{isWindowClosing:true});
await wait(140);
assert.deepEqual([...sent.at(-1).closed],[4]);
console.log('Window snapshots, permissions, privacy, navigation and discard checks passed');

// A preview stays transient until the active originating tab explicitly
// requests promotion. Another window must not promote or unsplit it.
const preview={id:13,windowId:7,url:'https://example.org/preview',active:true,splitViewId:77};
chrome.tabs.query=async()=>[tabs[0]];
chrome.tabs.create=async options=>{
    assert.equal(options.splitWithTabId,3);
    tabs.push(preview);
    return preview;
};
chrome.tabs.unsplit=ops.unsplit;
send({op:'launch',win:7,mode:'peek',url:preview.url});
await wait(150);
const stateOfPreview=()=>sent.at(-1).tabs.find(t=>t.id===preview.id);
assert.equal(stateOfPreview().peek,true);
assert.equal(stateOfPreview().url,'');
send({op:'keepPeek',win:20,live:preview.id});
await wait(120);
assert.equal(stateOfPreview().peek,true);
assert(!actions.some(a=>a[0]==='unsplit'));
send({op:'keepPeek',win:7,live:preview.id});
await wait(150);
assert.equal(stateOfPreview().peek,false);
assert.equal(stateOfPreview().url,preview.url);
assert.deepEqual(actions.at(-1),['unsplit',77]);
console.log('Peek promotion and originating-window checks passed');
