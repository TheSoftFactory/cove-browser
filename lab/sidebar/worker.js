// No external messaging or remote code. Boosts use optional permissions only.
let port, timer, generation=0, current=new Map(), front, previous;
let library;
const clean=s=>String(s||'').replace(/[\u0000-\u001f\u007f\u202a-\u202e\u2066-\u2069]/g,' ').slice(0,96);

// On-demand package downloads only. No web store cookies or arbitrary URLs go to the panel.
function listing(address) {
    try {
        const u = new URL(address);
        if (u.origin!=='https://chromewebstore.google.com' || u.username || u.password) return '';
        return /^\/detail\/(?:[^/]+\/)?([a-p]{32})\/?$/.exec(u.pathname)?.[1] || '';
    } catch { return ''; }
}

function canSleep(t) {
    return t && !t.active && !t.incognito && !t.pinned && !t.audible && !t.discarded &&
        t.autoDiscardable && t.status==='complete' && !(t.splitViewId>=0) && /^https?:\/\//.test(t.url);
}
async function refresh() {
    const ticket=++generation;
    const tabs=await chrome.tabs.query({windowType:'normal'});
    if (!port || ticket!==generation) return;
    const visible=tabs.filter(t=>!t.incognito && Number.isInteger(t.id) && t.id>=0);
    if (!visible.some(t=>t.windowId===front)) front=visible[0]?.windowId;
    current=new Map(visible.map(t=>[t.id,t]));
    const compact=visible.slice(0,800).map(t=>{
        let site='';
        try { site=new URL(t.url).hostname.slice(0,80); } catch {}
        return {id:t.id,title:clean(t.title),site,active:!!t.active && t.windowId===front,
            listing:listing(t.url),pinned:!!t.pinned,sleep:!!canSleep(t),discarded:!!t.discarded,loading:t.status==='loading'};
    });
    const snapshot=library || {tabs:compact,total:visible.length};
    const key=JSON.stringify(snapshot);
    if(key!==previous) {port.postMessage(snapshot);previous=key;}
}

function schedule() {
    if (!port || timer) return;
    timer=setTimeout(()=>{ timer=null; void refresh(); },120);
}

const pages={store:'https://chromewebstore.google.com/category/extensions',extensions:'chrome://extensions/',history:'chrome://history/',
    bookmarks:'chrome://bookmarks/',downloads:'chrome://downloads/',settings:'chrome://settings/',performance:'chrome://settings/performance'};
async function command(msg) {
    if(!msg || typeof msg.op!=='string') return;
    try {
        if (msg.op==='library') {
            if(library) {library=null; schedule();}
            else {library={tabs:[],library:true,total:0}; native().postMessage({op:'ready'});}
        } else if(msg.op==='saved' || msg.op==='space') {
            if(!library?.tabs.some(t=>t.id===msg.id && t.kind===msg.op))return;
            if(msg.op==='saved'){library=null;schedule();}
            native().postMessage({op:msg.op==='space'?'space':'select',id:msg.id});
        } else if(['desk','save','split','tools','archive'].includes(msg.op)) {
            library=null;schedule();
            await workspace(msg.op);
        } else if(msg.op==='new' || Object.hasOwn(pages,msg.op)) {
            const options=front===undefined ? {} : {windowId:front};
            if (msg.op!=='new') options.url=pages[msg.op];
            const created=await chrome.tabs.create(options);
            await chrome.windows.update(created.windowId??front,{focused:true});
        } else {
            const t=current.get(msg.id);
            if(!t) return;
            switch(msg.op) {
            case 'package': {
                // Recheck the current tab after a navigation or focus change.
                const key=listing(t.url);
                if(!key || key!==msg.listing || !t.active || t.windowId!==front) return;
                const live=await chrome.tabs.get(t.id);
                if(!live.active || live.incognito || key!==listing(live.url)) return;
                const url='https://clients2.google.com/service/update2/crx?response=redirect&acceptformat=crx3'
                    +'&prodversion=159.0.8154.112&x='+encodeURIComponent('id='+key+'&installsource=ondemand&uc');
                await chrome.tabs.create({windowId:t.windowId,url});
                break;
            }
            case 'sleep': {
                if(!canSleep(t))return;
                const live=await chrome.tabs.get(t.id);
                if(canSleep(live) && live.url===t.url) await chrome.tabs.discard(t.id);
                break;
            }
            case 'select':
                await chrome.tabs.update(t.id,{active:true});
                await chrome.windows.update(t.windowId,{focused:true});
                break;
            case 'close': await chrome.tabs.remove(t.id); break;
            case 'reload': await chrome.tabs.reload(t.id); break;
            case 'pin': await chrome.tabs.update(t.id,{pinned:!t.pinned}); break;
            }
        }
    } catch { schedule(); } // A tab or window may have closed.
}
function connect() {
    if(port) return;
    port=chrome.runtime.connectNative('org.cove.panel');
    port.onMessage.addListener(command);
    port.onDisconnect.addListener(()=>{
        void chrome.runtime.lastError;
        port=null;
        current.clear();
        previous=undefined;
    });
    void refresh();
}
for(const event of [chrome.tabs.onCreated,chrome.tabs.onActivated,
        chrome.tabs.onRemoved,chrome.tabs.onMoved,chrome.tabs.onAttached]) event.addListener(schedule);
chrome.tabs.onUpdated.addListener((_id,change)=>{
    if(['url','title','status','pinned','discarded','audible','autoDiscardable','splitViewId'].some(k=>k in change))schedule();
});
chrome.windows.onFocusChanged.addListener(id=>{ if(id>=0) {front=id; schedule();} });
chrome.action.onClicked.addListener(()=>workspace('desk'));
chrome.runtime.onStartup.addListener(connect);
chrome.runtime.onInstalled.addListener(connect);
connect();

if (typeof importScripts === "function") importScripts("workspace-worker.js");
