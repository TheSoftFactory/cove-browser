// Runs in page views. A separate native handler accepts only these event types.
(() => {
  // Related WebKit views can inherit their opener's initialization scripts.
  // Keep browser shortcuts and tab routing scoped to the owner window.
  if (window.opener || window.top !== window) return;
  const send = window.ipc.postMessage.bind(window.ipc);
  const emit = (data) => send('@TOKEN@' + data);
  const mac = /Mac/.test(navigator.platform);
  window.addEventListener(
    'pointerdown',
    (e) => {
      if (e.isTrusted) emit('focus');
    },
    true,
  );
  window.addEventListener(
    'click',
    (e) => {
      if (!e.isTrusted || !e.shiftKey || e.button !== 0) return;
      const a = e.target.closest?.('a[href]');
      if (a && /^https?:\/\//i.test(a.href)) {
        e.preventDefault();
        e.stopImmediatePropagation();
        emit((e.altKey ? 'split:' : 'peek:') + a.href);
      }
    },
    true,
  );
  // Ordinary links with no opener may still use tab routing. Forms, scripts
  // and opener-dependent links must go through the engine's window callback.
  window.addEventListener('click', (e) => {
    if (
      !e.isTrusted ||
      e.defaultPrevented ||
      e.button !== 0 ||
      e.shiftKey ||
      e.ctrlKey ||
      e.metaKey ||
      e.altKey
    )
      return;
    const a = e.target.closest?.('a[href]');
    if (
      a?.target.toLowerCase() === '_blank' &&
      !a.hasAttribute('download') &&
      !a.relList.contains('opener') &&
      !a.relList.contains('noreferrer') &&
      /^https?:\/\//i.test(a.href)
    ) {
      e.preventDefault();
      emit('link:' + a.href);
    }
  });
  window.addEventListener(
    'keydown',
    (e) => {
      if (!e.isTrusted || e.defaultPrevented) return;
      let command;
      if (e.key === 'Escape') {
        emit('escape');
        return;
      }
      if (e.ctrlKey && e.key === 'Tab') command = e.shiftKey ? 'prev' : 'next';
      else if (!mac && e.ctrlKey && !e.altKey) {
        command = (
          e.shiftKey
            ? { t: 'restore', a: 'archive', d: 'split', h: 'home', k: 'tools', p: 'private', '+': 'zoomIn' }
            : {
                l: 'address',
                t: 'new',
                w: 'close',
                d: 'pin',
                r: 'reload',
                s: 'side',
                f: 'find',
                '[': 'back',
                ']': 'forward',
                '=': 'zoomIn',
                '-': 'zoomOut',
                0: 'resetZoom',
                ',': 'settings',
              }
        )[e.key.toLowerCase()];
      }
      if (command) {
        e.preventDefault();
        e.stopImmediatePropagation();
        emit(command);
      }
    },
    true,
  );
})();
