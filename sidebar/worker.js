// Chromium adapter only. GPUI owns every Cove control. No external message endpoint.
'use strict';
let queue=Promise.resolve();
let port, timer, backgroundTimer, revision=0, previous='', applying=0;
const closed=new Set(), hints=new Map(), temporary=new Set();
const web=t=>t && !t.incognito && /^https?:\/\//.test(t.url||'');
// Static blocks apply before a worker wakes. Store exceptions in the engine
// itself, so they also apply to the first request after reopening a profile.
const network=chrome.declarativeNetRequest;
const profileAllow=1001, siteAllow=1002;
let policy, desktopFrames;
async function readPolicy(){
    const rules=await network.getDynamicRules();
    policy={enabled:!rules.some(r=>r.id===profileAllow),
        sites:rules.find(r=>r.id===siteAllow)?.condition.topDomains||[]};
}
function trackingHost(t){
    if(!web(t))return '';
    const host=new URL(t.url).hostname.replace(/\.$/,'');
    // Never turn a partial display string into a network permission.
    return host.length<=253 && /^[a-z0-9-]+(?:\.[a-z0-9-]+)+$/.test(host)?host:'';
}
function exception(host){
    return policy.sites.find(h=>host===h||host.endsWith('.'+h))||'';
}
async function changeProtection(t,m){
    if(!network||!t)return;
    await readPolicy();
    t=await checked(t.id);
    if(!t?.active||t.windowId!==m.win||t.pendingUrl)return;
    const global=m.op==='trackingOn'||m.op==='trackingOff';
    const id=global?profileAllow:siteAllow;
    const condition={domainType:'thirdParty',resourceTypes:['script']};
    let allow=m.op==='trackingOff';
    if(!global){
        const host=trackingHost(t);
        if(!host||host!==m.site||!policy.enabled)return;
        const sites=new Set(policy.sites);
        const match=exception(host);
        if(m.op==='allowTrackers'){
            if(match)return;
            sites.add(host);
        }else if(m.op==='blockTrackers'&&match&&match===m.exception){
            sites.delete(match);
        }else return;
        allow=sites.size>0;
        // An empty topDomains array would be invalid. An omitted one
        // would accidentally turn the last removal into a global bypass.
        if(allow)condition.topDomains=[...sites].sort((a,b)=>b.length-a.length);
    }
    const rule={id,priority:2,action:{type:'allow'},condition};
    await network.updateDynamicRules({removeRuleIds:[id],addRules:allow?[rule]:[]});
    await readPolicy();
}
const clean=s=>String(s||'').replace(/[\u0000-\u001f\u007f\u202a-\u202e\u2066-\u2069]/g,' ').slice(0,128);
function listing(address) {
    try {
        const u=new URL(address);
        if(u.origin!=='https://chromewebstore.google.com'||u.username||u.password)return '';
        return /^\/detail\/(?:[^/]+\/)?([a-p]{32})\/?$/.exec(u.pathname)?.[1]||'';
    } catch {return '';}
}
function canSleep(t) {
    return web(t) && !t.active && !t.pinned && !t.audible && !t.discarded &&
        t.autoDiscardable && t.status==='complete' && !(t.splitViewId>=0);
}
function schedule(){
    revision++;
    if(backgroundTimer){
        clearTimeout(backgroundTimer);
        backgroundTimer=null;
    }
    if(!port||timer)return;
    timer=setTimeout(()=>{timer=null;refresh().catch(()=>{});},85);
}
// One read for all background title/loading changes. Do not reset the deadline
// on every poll or invalidate an in-flight activation snapshot. A regular read
// always includes these changes and takes priority.
function scheduleBackground(){
    if(!port||timer||backgroundTimer)return;
    backgroundTimer=setTimeout(()=>{backgroundTimer=null;refresh().catch(()=>{});},2000);
}
async function refresh(){
    // An older asynchronous read cannot overwrite a newer snapshot.
    const serial=++revision;
    const windows=await chrome.windows.getAll({populate:true,windowTypes:['normal','popup']});
    if(!port||serial!==revision||applying)return;
    const tabs=[], geometry=[];
    for(const w of windows){
        if(w.incognito)continue;
        const {id,left,top,width,height,focused,type}=w;
        geometry.push({id,left,top,width,height,focused,type,...desktopFrames?.offer(w)});
        for(const t of w.tabs||[]){
            if(desktopFrames?.marker(t)||t.incognito||!Number.isSafeInteger(t.id)||t.id<0)continue;
            let site='';
            try {site=new URL(t.url).hostname.slice(0,90)}catch{}
            const host=policy&&t.active?trackingHost(t):'';
            tabs.push({id:t.id,win:id,site,active:!!t.active,
                protection:policy&&t.active?{enabled:policy.enabled,host,exception:exception(host)}:undefined,
                home:type==='normal'&&['chrome://newtab/','chrome://new-tab-page/','chrome://new-tab-page-third-party/'].includes(t.url),title:clean(t.title),pinned:!!t.pinned,
                loading:t.status==='loading',sleep:!!canSleep(t),discarded:!!t.discarded,
                split:t.splitViewId>=0,peek:temporary.has(t.id),listing:listing(t.url),hint:hints.get(t.id)||0,
                url:web(t)&&t.url.length<=32768&&type==='normal'&&!temporary.has(t.id)?t.url:''});
        }
    }
    const snapshot={op:'snapshot',windows:geometry,tabs,closed:[...closed]};
    const key=JSON.stringify(snapshot);
    if(previous!==key){
        // Avoid oversized native frames with many long URLs.
        if(key.length<220000)port.postMessage(snapshot);
        else {
            port.postMessage({op:'begin'});
            for(let i=0;i<tabs.length;i+=5)port.postMessage({op:'batch',tabs:tabs.slice(i,i+5)});
            port.postMessage({...snapshot,tabs:[],op:'end'});
        }
        closed.clear();previous=key;
    }
}
const pages={store:'https://chromewebstore.google.com/category/extensions',extensions:'chrome://extensions/',
    history:'chrome://history/',bookmarks:'chrome://bookmarks/',downloads:'chrome://downloads/',
    privacy:'chrome://settings/clearBrowserData',settings:'chrome://settings/',performance:'chrome://settings/performance'};
async function checked(id){
    if(!Number.isSafeInteger(id)||id<0)return;
    const t=await chrome.tabs.get(id);
    if(!t.incognito)return t;
}
// Rebuild a fixed web-link request from the trusted tab and URL. The caller
// cannot supply a workspace command, target window, profile or tab ID.
async function gesture(m,sender) {
    if(sender.id!==chrome.runtime.id||sender.frameId!==0||!web(sender.tab)||
        !['peek','split','link'].includes(m?.gesture)||typeof m.url!=='string'||m.url.length>32768)return;
    const u=new URL(m.url);
    if(!['http:','https:'].includes(u.protocol)||u.username||u.password||
        /[?&#](code|access_token|id_token|state|samlresponse)=/i.test(u.href))return;
    if(u.protocol==='http:'&&!['localhost','127.0.0.1','[::1]'].includes(u.hostname))return;
    const t=await checked(sender.tab.id);
    if(!web(t)||!t.active||t.pendingUrl||t.windowId!==sender.tab.windowId||
        t.url!==sender.url||t.url!==sender.tab.url)return;
    const w=await chrome.windows.get(t.windowId);
    if(w.type!=='normal'||w.incognito||!w.focused)return;
    if(m.gesture==='link'){
        if(port)port.postMessage({op:'pageLink',win:t.windowId,live:t.id,url:u.href});
        else await chrome.tabs.create({windowId:t.windowId,url:u.href});
        return;
    }
    const opened=await chrome.tabs.create({windowId:t.windowId,splitWithTabId:t.id,url:u.href,active:true});
    if(m.gesture==='peek')temporary.add(opened.id);
}
chrome.runtime.onMessage.addListener((m,sender)=>{
    applying++;
    queue=queue.then(()=>gesture(m,sender)).catch(()=>{}).finally(()=>{applying--;schedule()});
});
async function command({event,value:m}){
    if(event==='styles') {
        const old=await styles();
        cache=m.filter(b=>b.enabled&&b.profile===0);
        await chrome.storage.local.set({styles:cache});
        for(const t of (await chrome.tabs.query({})).filter(web)){
            if(old.concat(cache).some(b=>b.host===new URL(t.url).hostname))await decorate(t);
        }
        return;
    }
    if(event==='clock'){
        if(m)await chrome.alarms.create('sync',{periodInMinutes:0.5});
        else await chrome.alarms.clear('sync');
        return;
    }
    if(event!=='browser'||typeof m?.op!=='string')return;
    if(m.op==='frameBound')return desktopFrames?.finish(m.win,m.key);
    if(m.op==='closeWindow'&&desktopFrames&&Number.isSafeInteger(m.win)){
        const target=await chrome.windows.get(m.win);
        if(target.type==='normal'&&!target.incognito)await chrome.windows.remove(target.id);
        return;
    }
    const options=m.win>0?{windowId:m.win}:{};
    if(m.op==='new'||Object.hasOwn(pages,m.op)){
        if(m.op!=='new')options.url=pages[m.op];
        await chrome.tabs.create(options);return;
    }
    if(m.op==='window'){await chrome.windows.create({type:'normal'});return}
    if(m.op==='private'){await chrome.windows.create({incognito:true});return}
    const t=await checked(m.live);
    if(['trackingOn','trackingOff','allowTrackers','blockTrackers'].includes(m.op)){
        return changeProtection(t,m);
    }
    if(m.op==='launch'){
        const u=new URL(m.url);
        if(!['http:','https:'].includes(u.protocol)||u.username||u.password)return;
        if(['little','private'].includes(m.mode)){
            await chrome.windows.create({url:m.url,type:m.mode==='little'?'popup':'normal',incognito:m.mode==='private'});
            return;
        }
        if(t && ['address','reset'].includes(m.mode)){
            if(m.id)hints.set(t.id,m.id);await chrome.tabs.update(t.id,{url:m.url,active:true});return;
        }
        if(t && m.mode==='select'){
            await chrome.tabs.update(t.id,{active:true});
            await chrome.windows.update(t.windowId,{focused:true});return;
        }
        if(m.mode==='split'||m.mode==='peek'){
            const [anchor]=await chrome.tabs.query({...options,active:true});
            if(anchor&&!anchor.incognito&&t?.id!==anchor.id){
                if(t&&t.windowId===anchor.windowId){await chrome.tabs.createSplit([anchor.id,t.id]);return}
                options.splitWithTabId=anchor.id;
            }
        }
        const opened=await chrome.tabs.create({...options,url:m.url,pinned:!!m.pinned});
        if(m.id)hints.set(opened.id,m.id);
        if(m.mode==='peek')temporary.add(opened.id);
        if(m.zoom && m.zoom!==100)await chrome.tabs.setZoom(opened.id,m.zoom/100);
        return;
    }
    if(!t)return;
    switch(m.op){
    case 'select':
        await chrome.tabs.update(t.id,{active:true});
        await chrome.windows.update(t.windowId,{focused:true});break;
    case 'close':await chrome.tabs.remove(t.id);break;
    case 'pin':await chrome.tabs.update(t.id,{pinned:!!m.pinned});break;
    case 'reload':await chrome.tabs.reload(t.id);break;
    case 'back':await chrome.tabs.goBack(t.id);break;
    case 'forward':await chrome.tabs.goForward(t.id);break;
    case 'zoom':await chrome.tabs.setZoom(t.id,m.zoom/100);break;
    case 'sleep':if(canSleep(t)&&t.url===m.url)await chrome.tabs.discard(t.id);break;
    case 'keepPeek':
    case 'keepSplit':
        if(!temporary.has(t.id)||!web(t)||t.windowId!==m.win||!t.active)return;
        if(m.op==='keepPeek'&&t.splitViewId>=0)await chrome.tabs.unsplit(t.splitViewId);
        temporary.delete(t.id);
        break;
    case 'split':
        if(t.splitViewId>=0)await chrome.tabs.unsplit(t.splitViewId);
        else await chrome.tabs.create({windowId:t.windowId,splitWithTabId:t.id});
        break;
    case 'package': {
        const key=listing(t.url);
        if(!key||key!==m.listing||!t.active)return;
        const url='https://clients2.google.com/service/update2/crx?response=redirect&acceptformat=crx3'
            +'&prodversion=159.0.8154.112&x='+encodeURIComponent('id='+key+'&installsource=ondemand&uc');
        await chrome.tabs.create({windowId:t.windowId,url});break;
    }
    }
}
let cache;
async function styles(){return cache??=(await chrome.storage.local.get('styles')).styles||[]}
async function decorate(t){
    if(!web(t))return;
    const u=new URL(t.url);
    // Static gesture matching must not grant implicit consent for a Boost.
    const grant='boost:'+u.protocol+'//'+u.hostname;
    if(!(await chrome.storage.local.get(grant))[grant])return;
    if(!await chrome.permissions.contains({origins:[u.protocol+'//'+u.hostname+'/*']}))return;
    const css=(await styles()).find(s=>s.host===u.hostname)?.css||'';
    await chrome.scripting.executeScript({target:{tabId:t.id},args:[css,u.origin],
        func:(rules,site)=>{
            if(location.origin!==site)return;
            document.querySelector('style[data-cove-boost]')?.remove();
            if(!rules||/login|sign[-_]?in|oauth|passkey|auth|verify|accounts\./i.test(location.href)||
                document.querySelector('input[type=password],input[autocomplete~=one-time-code],input[autocomplete~=webauthn]'))return;
            const node=document.createElement('style');node.dataset.coveBoost='1';
            node.textContent=rules;document.documentElement.append(node);
        }}).catch(()=>{});
}
function connect(){
    if(port)return;
    port=chrome.runtime.connectNative('org.cove.panel');
    port.onMessage.addListener(m=>{
        applying++;
        queue=queue.then(()=>command(m)).catch(()=>port?.postMessage({op:'failed'})).finally(()=>{applying--;schedule()});
    });
    port.onDisconnect.addListener(()=>{void chrome.runtime.lastError;port=null;previous='';});
    schedule();
}
for(const e of [chrome.tabs.onCreated,chrome.tabs.onActivated,chrome.tabs.onMoved,chrome.tabs.onAttached,
        chrome.windows.onBoundsChanged,chrome.windows.onFocusChanged,chrome.windows.onCreated,chrome.windows.onRemoved])e.addListener(schedule);
chrome.tabs.onUpdated.addListener((id,change,t)=>{
    if(['url','pinned','discarded','audible','autoDiscardable','splitViewId'].some(k=>k in change))schedule();
    else if('title' in change||'status' in change){
        if(t.active===false&&!(t.splitViewId>=0)&&web(t))scheduleBackground();
        else schedule();
    }
    if(change.status==='complete'&&web(t))styles().then(list=>{if(list.length)return decorate(t)});
});
chrome.tabs.onRemoved.addListener((id,info)=>{
    if(!info.isWindowClosing)closed.add(id);
    hints.delete(id);temporary.delete(id);schedule();
});
chrome.alarms.onAlarm.addListener(a=>{if(a.name==='sync')port?.postMessage({op:'tick'})});
chrome.action.onClicked.addListener(async t=>{
    connect();
    if(web(t)&&(await styles()).some(b=>b.host===new URL(t.url).hostname)){
        const u=new URL(t.url);
        if(await chrome.permissions.request({origins:[u.protocol+'//'+u.hostname+'/*']})){
            await chrome.storage.local.set({['boost:'+u.protocol+'//'+u.hostname]:true});
            await decorate(t);
        }
    } else port?.postMessage({op:'shortcut',page:'tools',win:t.windowId});
});
chrome.commands.onCommand.addListener((page,t)=>port?.postMessage({op:'shortcut',page,win:t?.windowId}));
chrome.runtime.onStartup.addListener(connect);
chrome.runtime.onInstalled.addListener(connect);
if(network)queue=queue.then(readPolicy).then(schedule).catch(()=>{});
connect();
