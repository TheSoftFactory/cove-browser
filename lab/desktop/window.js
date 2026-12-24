const nonce = location.hash.slice(1);
if (/^[a-f0-9]{48}$/.test(nonce)) document.title = 'Cove-' + nonce;
