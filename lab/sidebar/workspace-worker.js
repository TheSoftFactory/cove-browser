'use strict';
const deskURL = chrome.runtime.getURL('workspace.html');
const clients=new Set(), links=new Map(), pending=new Map();
let deskHost;
const normal=t=> t && !t.incognito && /^https?:\/\//.test(t.url||'');
async function selected() {
  return (await chrome.tabs.query({active:true, lastFocusedWindow:true})).find(t=>!t.incognito);
}
async function workspace(op) {
  const t=await selected();
  if (!t) return;
  if (op==='split') {
    if (Number.isInteger(t.splitViewId) && t.splitViewId>=0) await chrome.tabs.unsplit(t.splitViewId);
    else await chrome.tabs.create({windowId:t.windowId,splitWithTabId:t.id});
    return;
  }
  const message=op==='save' && normal(t) ? {op:'capture',text:t.url,title:t.title,live:t.id}:null;
  const opened=(await chrome.tabs.query({windowId:t.windowId})).find(x=>x.url===deskURL);
  if (opened) {
    await chrome.tabs.update(opened.id,{active:true});
    if (message) native().postMessage(message);
    if (['tools','archive','command'].includes(op)) broadcast('page',op);
  } else {
    const next=await chrome.tabs.create({windowId:t.windowId,url:deskURL});
    pending.set(next.id,{op,message});
  }
}
chrome.commands.onCommand.addListener(workspace);
function broadcast(event,value) {
  for(const page of clients) page.postMessage({event,value});
}
function fail(e) {broadcast('toast',e?.message||'Browser action unavailable')}
async function lookup(id) {
  const currentId=links.get(id);
  if (!currentId) return;
  try {
    const t=await chrome.tabs.get(currentId);
    if(normal(t)) return t;
  } catch {}
  links.delete(id);
}
function native() {
  if (deskHost) return deskHost;
  const socket=chrome.runtime.connectNative('org.cove.desk');
  deskHost=socket;
  let chunks=[];
  socket.onMessage.addListener(m=>{
    if (m.event==='part') {
      try {
        if(chunks.length>=140 || m.value.length>983040)throw Error('Workspace transfer too large');
        chunks.push(Uint8Array.fromHex(m.value));
        if (!m.last) return;
        const decoder=new TextDecoder('utf-8',{fatal:true});
        const text=chunks.map(data=>decoder.decode(data,{stream:true})).join('')+decoder.decode();
        chunks=[];
        m=JSON.parse(text);
      } catch(e){chunks=[];fail(e);return}
    }
    handleDesk(m).catch(fail);
  });
  socket.onDisconnect.addListener(()=>{
    void chrome.runtime.lastError;
    if (socket===deskHost) {deskHost=null;library=null;schedule();}
    broadcast('toast','Workspace unavailable. Reopen Cove Lab.');
  });
  return socket;
}
chrome.runtime.onConnect.addListener(page=>{
  if(page.name!=='workspace' || page.sender?.url!==deskURL || page.sender?.id!==chrome.runtime.id ||
     !page.sender.tab || page.sender.tab.incognito || page.sender.frameId!==0) {
    page.disconnect();return;
  }
  clients.add(page);
  page.onDisconnect.addListener(()=>clients.delete(page));
  page.onMessage.addListener(message=>{
    if (!message || typeof message.op!=='string') return;
    if (message.op==='overlay'||message.op==='drag'||message.op==='maximize') return;
    native().postMessage(message);
    if (message.op==='ready') {
      const action=pending.get(page.sender.tab.id);
      pending.delete(page.sender.tab.id);
      if(action?.message) native().postMessage(action.message);
      if(['tools','archive','command'].includes(action?.op)) page.openAfter=action.op;
    }
  });
});
// A bounded, display-only view of saved Spaces. URLs stay in the workspace.
function shelf({s,id}) {
  const spaces=s.spaces.map(room=>({kind:'space',id:room.id,title:clean(room.name),
      site:clean(s.profiles.find(p=>p.id===room.profile)?.name),active:room.id===s.current}));
  const folders=new Map(s.spaces.find(room=>room.id===s.current)?.folders.map(f=>[f.id,clean(f.name)])||[]);
  const saved=s.tabs.filter(t=>!t.space||t.space===s.current).map(t=>({
      kind:'saved',id:t.id,title:clean(t.name||t.title),active:t.id===id,
      site:!t.space?'Favorite':folders.get(t.folder)||(t.pin?'Pinned':'Today')}));
  return {tabs:spaces.concat(saved).slice(0,800),total:spaces.length+saved.length,library:true};
}
async function handleDesk({event,value}) {
  if (event==='update') {
    if(library){library=shelf(value);schedule();}
    broadcast(event,value);
    for(const c of clients) if(c.openAfter) { c.postMessage({event:'page',value:c.openAfter}); delete c.openAfter; }
    if (value.paired || value.s.hours>0) chrome.alarms.create('sync',{periodInMinutes:0.5});
    else chrome.alarms.clear('sync');
    return;
  }
  if(event==='linked') {
    const t=await chrome.tabs.get(value.live);
    if(normal(t))links.set(value.id,t.id);
    return;
  }
  if (event==='launch') {
    const {url,mode,id}=value;
    const u=new URL(url);
    if(!['https:','http:'].includes(u.protocol)||u.username||u.password)return;
    if(mode==='little'||mode==='private') {
      await chrome.windows.create({url,type:mode==='private'?'normal':'popup',incognito:mode==='private'});
      return;
    }
    const known=await lookup(id);
    if (mode==='select' && known) {
      await chrome.tabs.update(known.id,{active:true});
      await chrome.windows.update(known.windowId,{focused:true});
      return;
    }
    if (['address','reset'].includes(mode) && known) {
      await chrome.tabs.update(known.id,{url,active:true});
      return;
    }
    const options={url,active:true};
    if(mode==='split'||mode==='peek') {
      const tabs=await chrome.tabs.query({currentWindow:true});
      const anchor=tabs.filter(x=>normal(x)&&x.id!==known?.id).sort((a,b)=>b.lastAccessed-a.lastAccessed)[0];
      if(anchor) {
        if(known) {
          await chrome.tabs.createSplit([anchor.id,known.id]);
          await chrome.tabs.update(known.id,{active:true});
          return;
        }
        options.splitWithTabId=anchor.id;
      }
    }
    const opened=await chrome.tabs.create(options);
    if(id) links.set(id,opened.id);
  } else if(event==='system') {
    const sites={history:'chrome://history/',privacy:'chrome://settings/clearBrowserData',extensions:'chrome://extensions/'};
    if(Object.hasOwn(sites,value)) await chrome.tabs.create({url:sites[value]});
  } else if(event==='closeLink') {
    const t=await lookup(value);
    if(t) await chrome.tabs.remove(t.id);
    links.delete(value);
  } else if(event==='tabAction') {
    const t=await lookup(value.id);
    if(!t) throw Error('Open this workspace tab first.');
    if(value.op==='zoom') await chrome.tabs.setZoom(t.id,value.zoom/100);
    else if(value.op==='reload') await chrome.tabs.reload(t.id);
    else if(value.op==='back') await chrome.tabs.goBack(t.id);
    else if(value.op==='forward') await chrome.tabs.goForward(t.id);
    else if(value.op==='find'||value.op==='stop') {
      await chrome.tabs.update(t.id,{active:true});
      broadcast('toast', value.op==='find'?'Use ⌘F in the web page':'Use Escape in the web page');
    }
    else {await chrome.tabs.update(t.id,{active:true});}
  } else if(event==='styles') {
    const styles=value.filter(b=>b.enabled&&b.profile===0);
    cachedStyles=styles;
    await chrome.storage.local.set({styles});
    const open=await chrome.tabs.query({windowType:'normal'});
    for(const t of open.filter(normal)) await decorate(t,styles);

  } else broadcast(event,value);
}
chrome.alarms.onAlarm.addListener(a=>{if(a.name==='sync'&&deskHost)deskHost.postMessage({op:'tick'})});
chrome.tabs.onRemoved.addListener(id=>{
  pending.delete(id);
  for(const [saved,tabId] of links) if(id===tabId) links.delete(saved);
});
let cachedStyles;
async function decorate(t,styles){
  if (!normal(t))return;
  const u=new URL(t.url);
  const origin=u.protocol+'//'+u.hostname+'/*';
  if(!await chrome.permissions.contains({origins:[origin]}))return;
  const css=styles.find(s=>s.host===u.hostname)?.css||'';
  await chrome.scripting.executeScript({
    target:{tabId:t.id},args:[css,u.origin],
    func:(styles,site)=>{
      document.getElementById('cove-user-boost')?.remove();
      if(!styles||location.origin!==site||/login|sign[-_]?in|oauth|passkey|auth|verify|accounts\./i.test(location.href)||
         document.querySelector('input[type=password],input[autocomplete~=one-time-code],input[autocomplete~=webauthn]'))return;
      const node=document.createElement('style');
      node.id='cove-user-boost';node.textContent=styles;document.documentElement.append(node);
    }
  }).catch(()=>{});
}
chrome.tabs.onUpdated.addListener(async(id,change,t)=>{
  if(change.status!=='complete'||!normal(t)) return;
  cachedStyles??=(await chrome.storage.local.get('styles')).styles || [];
  if(cachedStyles.some(style=>style.host===new URL(t.url).hostname))await decorate(t,cachedStyles);
});
