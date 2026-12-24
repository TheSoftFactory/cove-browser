// Run against the same two scripts installed into the desktop extension.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {webcrypto} from 'node:crypto';
const read = relative => readFileSync(new URL(relative, import.meta.url),'utf8');
const created=[], removed=[], updates=[], reports=[], closedWindows=[];
const event={addListener(){}};
const tabs=[{id:7,windowId:101,url:'https://one.example/',active:true}];
const windows=[
  {id:101,type:'normal',tabs},
  {id:102,type:'normal',tabs:[{...tabs[0],id:11,windowId:102}]},
  {id:103,type:'popup',tabs:[]},
  {id:104,type:'normal',incognito:true,tabs:[{id:9,title:'private secret'}]}
];
const listeners=[];
let failOnce = false;
const chrome={
  runtime:{id:"local",getURL:s=>'chrome-extension://local/'+s,onMessage:{addListener:fn=>listeners.push(fn)},onStartup:event,onInstalled:event,connectNative:()=>({postMessage:m=>reports.push(m),onDisconnect:event,onMessage:event})},
  action:{onClicked:event}, alarms:{onAlarm:event}, commands:{onCommand:event},
  tabs:new Proxy({
    create:async opts=>{if(failOnce){failOnce=false;throw Error("busy")}const t={...opts,id:120+created.length};created.push(t);return t},
    get:async id=>created.find(t=>t.id===id),
    remove:async id=>removed.push(id),update:async id=>updates.push(id)
  },{get:(t,p)=>t[p]??event}),
  windows:new Proxy({getAll:async()=>windows,get:async id=>windows.find(w=>w.id===id),remove:async id=>closedWindows.push(id)},{get:(t,p)=>t[p]??event})
};
const env={chrome,crypto:webcrypto,setTimeout:()=>1,clearTimeout(){},URL};
const base=read('../sidebar/worker.js');
const source=base+(base.includes('desktopFrames')?'\n'+read('windows.js'):'');
runInNewContext(source+'\nglobalThis.test={refresh,command}',env);
await env.test.refresh();
await env.test.refresh();
assert.equal(created.length,2, 'one challenge per regular window, none for popups or incognito');
const [a,b]=reports.at(-1).windows;
assert.match(a.frame,/^[a-f0-9]{48}$/);
assert.notEqual(a.frame,b.frame);
assert.ok(!JSON.stringify(reports).includes('private secret'));
const ack=(win,key)=>env.test.command({event:'browser',value:{op:'frameBound',win,key}});
function current(index,options={}){
    let reply;
    for(const fn of listeners)fn({framePage:true},{id:"local",frameId:0,url:created[index].url,tab:created[index],...options},v=>reply=v);
    return reply;
}
assert.equal(current(0),true);
assert.equal(current(0,{frameId:1}),undefined);
assert.equal(current(0,{url:"https://one.example/"}),undefined);
assert.equal(current(0,{tab:created[1]}),false);
await ack(101,b.frame);
assert.equal(removed.length,0);
await ack(101,a.frame);
assert.deepEqual(removed,[120]);
await ack(101,a.frame);
assert.deepEqual(removed,[120]);
assert.equal(current(0),false);
created[1].url='https://user.example/';
await ack(102,b.frame);
assert.deepEqual(removed,[120], 'never close a tab that has navigated');
windows.push({id:105,type:'normal',tabs:[]});
failOnce=true;
await new Promise(setImmediate);
await env.test.refresh();
await new Promise(setImmediate);
await env.test.refresh();
assert.equal(created.length,3,'retry if the tab strip was busy');
for (const win of [103,104,102])
    await env.test.command({event:'browser',value:{op:'closeWindow',win}});
assert.deepEqual(closedWindows,[102],'only regular workspace windows can be closed by this channel');
console.log('Window identity, private isolation, stale replies and navigated tab protection passed');
