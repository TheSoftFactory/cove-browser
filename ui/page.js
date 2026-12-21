// Runs in page views. A separate native handler accepts only these event types.
(() => {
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
