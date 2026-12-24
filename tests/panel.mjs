import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {createHash} from 'node:crypto';
const manifest=JSON.parse(readFileSync('sidebar/manifest.json'));
assert.deepEqual(manifest.permissions.sort(),['alarms','declarativeNetRequest','nativeMessaging','scripting','storage','tabs']);
assert.equal(manifest.host_permissions,undefined);
assert.deepEqual(manifest.declarative_net_request.rule_resources,
    [{id:'tracking',enabled:true,path:'tracking.json'}]);
const filters=JSON.parse(readFileSync('sidebar/tracking.json'));
assert(filters.length>0);
assert.equal(new Set(filters.map(r=>r.id)).size,filters.length);
for(const rule of filters){
    assert.equal(rule.priority,1);
    assert.equal(rule.action.type,'block');
    assert.equal(rule.condition.domainType,'thirdParty');
    assert.deepEqual(rule.condition.resourceTypes,['script']);
    assert(rule.condition.requestDomains?.length||rule.condition.urlFilter?.startsWith('||'));
}
const id = createHash('sha256').update(Buffer.from(manifest.key,'base64')).digest('hex')
    .slice(0,32).replace(/./g, x => String.fromCharCode(97+parseInt(x,16)));
assert.equal(id,'opjciplnnhjcihlmfbhacgfiaelhilck');
const event=()=>({addListener(fn){this.fn=fn}});
const sent=[],actions=[];
const port={onMessage:event(),onDisconnect:event(),postMessage:x=>sent.push(x)};
const ops=new Proxy({}, {get:(_,k)=>async(...a)=>actions.push([k,...a])});
assert.equal(manifest.incognito,'not_allowed');
assert.deepEqual(manifest.content_scripts,[{matches:['http://*/*','https://*/*'],js:['gestures.js'],
    world:'ISOLATED',all_frames:false,run_at:'document_start'}]);
assert.equal(manifest.externally_connectable,undefined);
const tabs=[
  {id:3,windowId:7,active:true,title:'Example',url:'https://example.org/'},
  {id:4,windowId:7,url:'chrome://newtab/'},
  {id:5,windowId:7,title:'Idle',url:'https://example.org/',autoDiscardable:true,status:'complete'},
  {id:8,windowId:7,incognito:true,title:'Private marker',url:'https://private.example/'}
];
const chrome={
 runtime:{id,onMessage:event(),connectNative:name=>{assert.equal(name,'org.cove.panel');return port},onStartup:event(),onInstalled:event()},
 action:{onClicked:event()},alarms:{onAlarm:event()},commands:{onCommand:event()},
 windows:{get:async()=>({type:'normal',focused:true}),onFocusChanged:event(),onBoundsChanged:event(),onCreated:event(),onRemoved:event(),update:ops.focus,
    getAll:async()=>[{type:'normal',id:7,tabs},{id:8,incognito:true,tabs:[tabs[3]]}]},
 tabs:{query:async()=>tabs,get:async id=>tabs.find(t=>t.id===id),
    onActivated:event(),onCreated:event(),onRemoved:event(),onUpdated:event(),onMoved:event(),onAttached:event(),
    create:ops.create,update:ops.update,remove:ops.remove,reload:ops.reload,discard:ops.discard}
};
const ctx={chrome,URL,console,setTimeout,clearTimeout};
let dynamic=[];
chrome.declarativeNetRequest={
    getDynamicRules:async()=>dynamic,
    updateDynamicRules:async({removeRuleIds,addRules})=>{
        dynamic=dynamic.filter(r=>!removeRuleIds.includes(r.id)).concat(addRules);
    }
};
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
assert.equal(state.tabs[0].protection.enabled,true);
assert.equal(state.tabs[2].protection,undefined);
{
    const allow={op:'allowTrackers',live:3,win:7,site:'example.org'};
    for(const stale of [{win:8},{live:5},{live:8},{site:'org'}])send({...allow,...stale});
    await wait(25);
    assert.deepEqual(dynamic,[]);
    send(allow);
    await wait(120);
    assert.equal(dynamic.length,1);
    assert.deepEqual([...dynamic[0].condition.topDomains],['example.org']);
    assert.equal(sent.at(-1).tabs[0].protection.exception,'example.org');
    tabs[0].url='https://shop.example.org/';
    chrome.tabs.onActivated.fn();
    await wait(120);
    assert.equal(sent.at(-1).tabs[0].protection.exception,'example.org');
    tabs[0].url='https://otherexample.org/';
    chrome.tabs.onActivated.fn();
    await wait(120);
    assert.equal(sent.at(-1).tabs[0].protection.exception,'');
    tabs[0].url='https://example.org/';
    send({...allow,op:'blockTrackers',exception:'otherexample.org'});
    await wait(25);
    assert.equal(dynamic.length,1);
    send({...allow,op:'blockTrackers',exception:'example.org'});
    await wait(120);
    assert.deepEqual(dynamic,[]);
    assert.equal(sent.at(-1).tabs[0].protection.exception,'');
    console.log('Site exceptions, subdomains, stale selections and removal passed');
}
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

// A noisy background title should have a fixed deadline. Focusing that tab,
// changing its address or opening a split must bypass the slower path.
{
    const pending=new Map();
    const isolatedChrome={};
    // Keep the primary panel's event handlers intact.
    for(const group of ['runtime','tabs','windows','alarms','action','commands']){
        isolatedChrome[group]={...chrome[group]};
        for(const key of Object.keys(chrome[group])){
            if(key.startsWith('on'))isolatedChrome[group][key]=event();
        }
    }
    const snapshots=[];
    isolatedChrome.runtime.connectNative=()=>({onMessage:event(),onDisconnect:event(),
        postMessage:m=>snapshots.push(m)});
    const background={...tabs[2],active:false};
    isolatedChrome.windows.getAll=async()=>[{id:7,type:'normal',tabs:[background]}];
    runInNewContext(readFileSync('sidebar/worker.js','utf8'),{chrome:isolatedChrome,URL,
        setTimeout(fn,ms){pending.set(fn,ms);return fn},clearTimeout(fn){pending.delete(fn)}});
    async function flush(delay) {
        assert.deepEqual([...pending.values()],[delay]);
        const [fn]=pending.keys();
        pending.delete(fn);
        fn();
        await new Promise(resolve=>setImmediate(resolve));
    }
    const update=change=>isolatedChrome.tabs.onUpdated.fn(background.id,change,Object.assign(background,change));
    await flush(85);
    update({title:'A'});
    const deadline=[...pending.keys()][0];
    update({title:'B'});
    assert.ok(pending.has(deadline));
    await flush(2000);
    assert.equal(snapshots.at(-1).tabs[0].title,'B');
    update({title:'C'});
    background.active=true;
    isolatedChrome.tabs.onActivated.fn({tabId:background.id});
    await flush(85);
    assert.equal(snapshots.at(-1).tabs[0].title,'C');
    assert.equal(snapshots.at(-1).tabs[0].active,true);
    update({title:'D'});
    await flush(85);
    background.active=false;
    update({status:'loading'});
    await flush(2000);
    for(const change of [{url:'https://example.net/'},{audible:true},{pinned:true},
                         {discarded:true},{splitViewId:1},{title:'Visible split'}]){
        update({title:'E'});
        update(change);
        await flush(85);
    }
    // Completion order of two slow window reads must not rewind the title.
    const getAll=isolatedChrome.windows.getAll;
    let resolveFirst;
    isolatedChrome.windows.getAll=()=>new Promise(resolve=>{resolveFirst=resolve});
    background.splitViewId=-1;
    update({title:'Old title'});
    await flush(2000);
    const stale={...background};
    isolatedChrome.windows.getAll=getAll;
    update({title:'Latest'});
    await flush(2000);
    resolveFirst([{id:7,type:'normal',tabs:[stale]}]);
    await new Promise(resolve=>setImmediate(resolve));
    assert.equal(snapshots.at(-1).tabs[0].title,'Latest');
    console.log('Background coalescing, fixed deadline and foreground priority passed');
}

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

// The page cannot dispatch arbitrary requests to the desktop command channel.
const incoming=chrome.runtime.onMessage.fn;
const sender={id,tab:tabs[0],frameId:0,url:tabs[0].url};
const message={gesture:'split',url:'https://example.org/read'};
const created=[];
chrome.tabs.create=async options=>{created.push(options);return {id:30}};
for(const patch of [{frameId:1},{id:'other'},{tab:tabs[3]},{tab:tabs[2]},{url:'https://elsewhere.test/'}])
    incoming(message,{...sender,...patch});
for(const patch of [{gesture:'close'},{url:'file:///tmp'},{url:'https://u:p@example.org/'},{url:'https://example.org/?code=private'}])
    incoming({...message,...patch},sender);
await wait(25);
assert.equal(created.length,0);
class HTMLAnchorElement{
    target='_blank';href=message.url;
    hasAttribute(k){return k==='href'}
    relList={contains:()=>false}
}
let listener,ordinary;
const win={addEventListener:(key,f,capture)=>{assert.equal(key,'click');if(capture)listener=f;else ordinary=f}};
win.top=win;
const isolated={window:win,URL,HTMLAnchorElement,chrome:{extension:{},runtime:{id,
    sendMessage:async m=>incoming(m,sender)}}};
runInNewContext(readFileSync('sidebar/gestures.js','utf8'),isolated);
const anchor=new HTMLAnchorElement();
let stops=0;
const click={button:0,isTrusted:true,shiftKey:true,composedPath:()=>[anchor],preventDefault(){stops++},stopImmediatePropagation(){}};
for(const patch of [{isTrusted:false},{defaultPrevented:true},{shiftKey:false},{button:1},{metaKey:true},{ctrlKey:true}])
    listener({...click,...patch});
for(const href of ['data:text/plain,hi','https://u:p@example.org/','javascript:1','https://example.org/#id_token=x']){
    anchor.href=href;listener(click);
}
assert.equal(stops,0);
anchor.href=message.url;
tabs[0].active=true;
listener(click);listener({...click,altKey:true});
await wait(25);
assert.equal(stops,2);
assert.equal(created.length,2);
assert(created.every(t=>t.windowId===7&&t.splitWithTabId===3&&t.url===message.url));
console.log('Trusted link gestures and sender validation passed');

ordinary({...click,shiftKey:false});
await wait(20);
assert.deepEqual({...sent.at(-1)},{op:'pageLink',win:7,live:3,url:message.url});
anchor.relList.contains=k=>k==='opener';
ordinary({...click,shiftKey:false});
assert.equal(stops,3);

// A link injected by a page or intended to retain a browsing context stays
// with the engine. Do not intercept downloads or button-like anchors.
anchor.relList.contains=()=>false;
for(const field of ['download','onclick','referrerpolicy']){
    anchor.hasAttribute=k=>k==='href'||k===field;
    ordinary({...click,shiftKey:false});
}
anchor.hasAttribute=k=>k==='href';
for(const href of ['https://accounts.example.org/login','https://example.org/authorize','http://example.org/']){
    anchor.href=href;
    ordinary({...click,shiftKey:false});
    listener(click);
}
assert.equal(stops,3);
for(const flags of [{top:{}},{opener:{}}]){
    let listeners=0;
    const child={addEventListener(){listeners++}};
    child.top=child;
    Object.assign(child,flags);
    runInNewContext(readFileSync('sidebar/gestures.js','utf8'),{...isolated,window:child});
    assert.equal(listeners,0);
}
// Content script registration must not itself enable CSS changes.
let grant=false, inject=0;
chrome.storage={local:{get:async k=>({[k]:k==='styles'?[]:grant})}};
chrome.permissions={contains:async()=>true};
chrome.scripting={executeScript:async()=>{inject++}};
const decorate=runInNewContext('decorate',ctx);
await decorate(tabs[0]);
assert.equal(inject,0);
grant=true;
await decorate(tabs[0]);
assert.equal(inject,1);
console.log('Opener, download, callback and independent Boost consent checks passed');
