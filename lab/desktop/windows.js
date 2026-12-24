// Loaded only by the desktop host. Chromium does not expose HWNDs or XIDs
// through chrome.windows. Associate each regular browser by a one-use title
// shown in a local extension tab, before revealing the underlying document.
desktopFrames = (() => {
    const states = new Map(), retries = new Map();
    const page = chrome.runtime.getURL('window.html') + '#';
    function marker(t) {
        return (t.pendingUrl || t.url || '').startsWith(page);
    }
    async function finish(win, key) {
        const s = states.get(win);
        if (!s || s.key !== key || s.done || s.tab == null) return;
        const t = await chrome.tabs.get(s.tab).catch(()=>null);
        if (states.get(win) !== s || s.done) return;
        s.done = true;
        if (t && t.windowId === win && !t.incognito && (t.pendingUrl || t.url) === page + key) {
            if (t.active && s.origin != null) {
                const source = await chrome.tabs.get(s.origin).catch(()=>null);
                if (source?.windowId === win)
                    await chrome.tabs.update(source.id, {active:true}).catch(()=>{});
            }
            const current = await chrome.tabs.get(t.id).catch(()=>null);
            if (current?.windowId === win && (current.pendingUrl || current.url) === page + key)
                await chrome.tabs.remove(t.id).catch(()=>{});
        }
        schedule();
    }
    function offer(w) {
        if (w.type !== 'normal' || w.incognito) return {};
        let state = states.get(w.id);
        if (!state) {
            const key = Array.from(crypto.getRandomValues(new Uint8Array(24)),
                n=>n.toString(16).padStart(2,'0')).join('');
            state = {key, origin:w.tabs?.find(t=>t.active && !t.incognito)?.id};
            states.set(w.id,state);
            chrome.tabs.create({windowId:w.id,url:page+key,active:true}).then(t=>{
                retries.delete(w.id);
                state.tab=t.id;
                setTimeout(()=>finish(w.id,key), 12000);
                schedule();
            }).catch(()=>{
                if (states.get(w.id)!==state) return;
                const tries=(retries.get(w.id)||0)+1;
                retries.set(w.id,tries);
                if (tries<4) states.delete(w.id);
                else state.done=true;
                schedule();
            });
        }
        return state.done ? {} : {frame:state.key};
    }
    // A restored or duplicated marker is obsolete. Only the marker document
    // itself can request this check. Never close an arbitrary tab by ID.
    chrome.runtime.onMessage.addListener((m,sender,reply)=>{
        if (!m?.framePage || sender.id!==chrome.runtime.id || sender.frameId!==0 ||
            !sender.url?.startsWith(page) || !sender.tab || sender.tab.incognito) return;
        const s=states.get(sender.tab.windowId);
        reply(!!s && !s.done && sender.url===page+s.key &&
            (s.tab==null || s.tab===sender.tab.id));
    });
    chrome.windows.onRemoved.addListener(id=>{states.delete(id);retries.delete(id)});
    return {offer, marker, finish};
})();
