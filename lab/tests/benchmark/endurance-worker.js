// Appended only to a temporary copy. Limit all actions to this run's local URLs.
chrome.runtime.onInstalled.addListener(async () => {
    const {base, rounds, settle} = ENDURANCE_OPTIONS;
    const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
    const stamp = () => performance.timeOrigin + performance.now();
    const post = async (stage, data = {}) => {
        const response = await fetch(base + 'report', {
            method: 'POST', body: JSON.stringify({stage, data})
        });
        if (!response.ok) throw new Error('Measurement server unavailable');
    };
    const check = (ok, label) => {if (!ok) throw new Error(label)};
    const invoke = (op, tab) => command({
        event: 'browser', value: {op, live: tab.id, win: tab.windowId}
    });
    async function ready(id, path) {
        for (let i = 0; i < 100; ++i) {
            const t = await chrome.tabs.get(id);
            if (!t.incognito && t.url === base + path && !t.pendingUrl && t.status === 'complete') return t;
            await delay(100);
        }
        throw new Error('Local page did not finish loading');
    }
    async function checkGroup(tabs, active) {
        const group = await chrome.tabs.query({windowId: active.windowId});
        check(group.length === tabs.length && tabs.every(t => group.some(g =>
            g.id === t.id && g.active === (t.id === active.id) && !g.discarded &&
            !g.pendingUrl && g.url === t.url)), 'Unexpected, discarded or missing tab');
    }
    async function select(tab) {
        const start = stamp();
        await invoke('select', tab);
        const [row] = await chrome.scripting.executeScript({
            target: {tabId: tab.id}, world: 'MAIN',
            func: () => window.visibleFrames()
        });
        const {shown, second, turns} = row.result;
        check(shown >= start - 1 && second >= shown, 'Missing visibility transition');
        return {
            tab: Number(tab.url.slice(-1)), turns,
            visible_ms: +(shown - start).toFixed(2),
            second_frame_ms: +(second - start).toFixed(2)
        };
    }
    async function tabs(home) {
        await delay(2500);
        await checkGroup([home], home);
        await post('baseline');
        const group = [home];
        for (let i = 1; i < 10; ++i) {
            const path = 'tab' + i;
            const tab = await chrome.tabs.create({windowId: home.windowId, url: base + path, active: false});
            group.push(await ready(tab.id, path));
        }
        await checkGroup(group, home);
        const switches = [];
        for (let i = 0; i < rounds; ++i) {
            for (const tab of [...group.slice(1), home]) {
                await delay(150);
                const timing = await select(tab);
                check(timing.turns === i + 1, 'Page state lost or extra tab activation');
                switches.push(timing);
            }
        }
        await checkGroup(group, home);
        await post('loaded', {switches});
        for (const tab of group.slice(1)) await invoke('close', tab);
        await checkGroup([home], home);
        await post('closed');
        await delay(settle * 1000);
        await checkGroup([home], home);
        await post('settled');
    }
    async function motion(home) {
        const t = await chrome.tabs.create({windowId: home.windowId, url: base + 'motion', active: true});
        const tab = await ready(t.id, 'motion');
        await checkGroup([home, tab], tab);
        const target = {tabId: tab.id};
        await chrome.debugger.attach(target, '1.3');
        try {
            // Only the test document receives transient activation. No OS input.
            for (const action of ['start', 'picture', 'pointer', 'finish']) {
                await checkGroup([home, tab], tab);
                const result = await chrome.debugger.sendCommand(target, 'Runtime.evaluate', {
                    expression: 'window.endurance.' + action + '()',
                    awaitPromise: true, returnByValue: true, userGesture: true
                });
                if (result.exceptionDetails) {
                    throw new Error(action + ': ' + result.exceptionDetails.exception?.description?.split('\n')[0]);
                }
                if (action !== 'start') await post(action, result.result.value);
            }
        } finally {
            await chrome.debugger.detach(target);
        }
        await post('gpu_start');
        const [row] = await chrome.scripting.executeScript({
            target, world: 'MAIN', func: () => window.endurance.graphics()
        });
        check(row.result && !row.result.error, row.result?.error || 'WebGPU unavailable');
        await checkGroup([home, tab], tab);
        await post('gpu_end', row.result);
    }
    try {
        await delay(2500);
        const [front] = await chrome.tabs.query({active: true, currentWindow: true});
        check(front && !front.incognito, 'Missing regular foreground tab');
        await chrome.tabs.update(front.id, {url: base + 'tab0'});
        const home = await ready(front.id, 'tab0');
        await tabs(home);
        await motion(home);
        await post('done');
    } catch (e) {
        await post('error', {reason: String(e).slice(0, 300)});
    }
});
