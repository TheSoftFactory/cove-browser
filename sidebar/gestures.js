// Only an explicit user click on a regular, top-level web link. No keyboard
// listener, page messaging, stream of destinations or persistent page state.
'use strict';
if (window.top === window && !window.opener && !chrome.extension.inIncognitoContext) {
    const follow = (event, modified) => {
        if (!event.isTrusted || event.defaultPrevented || event.button !== 0 ||
            event.shiftKey !== modified || event.ctrlKey || event.metaKey ||
            (!modified && event.altKey) || !chrome.runtime.id) return;
        const a = event.composedPath().find(node => node instanceof HTMLAnchorElement);
        if (!a?.hasAttribute('href') || a.hasAttribute('download') || a.hasAttribute('onclick') ||
            a.relList.contains('opener') || (a.target && !/^_(self|blank)$/i.test(a.target))) return;
        if (!modified && (a.target.toLowerCase() !== '_blank' || a.relList.contains('noreferrer') ||
            a.hasAttribute('referrerpolicy'))) return;
        let url;
        try { url = new URL(a.href); } catch { return; }
        if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password ||
            url.href.length > 32768 || /[?&#](code|access_token|id_token|state|samlresponse)=/i.test(url.href) ||
            /login|sign[-_]?in|oauth|passkey|authorize|accounts\./i.test(url.href)) return;
        if (url.protocol === 'http:' && !['localhost','127.0.0.1','[::1]'].includes(url.hostname)) return;
        const gesture = modified ? (event.altKey ? 'split' : 'peek') : 'link';
        event.preventDefault();
        if (modified) event.stopImmediatePropagation();
        chrome.runtime.sendMessage({gesture, url:url.href}).catch(() => {});
    };
    window.addEventListener('click', event => follow(event, true), true);
    // Give page handlers first refusal on ordinary new-tab links.
    window.addEventListener('click', event => follow(event, false));
}
