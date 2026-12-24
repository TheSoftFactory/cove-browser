const nonce = location.hash.slice(1);
if (/^[a-f0-9]{48}$/.test(nonce)) {
    chrome.runtime.sendMessage({framePage:true}).then(current=>{
        if (current) document.title = 'Cove-' + nonce;
        else if (current===false) window.close();
    }).catch(()=>{});
}
