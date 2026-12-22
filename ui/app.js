'use strict';
const $ = (id) => document.getElementById(id);
const esc = (s) =>
  String(s ?? '').replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c],
  );
const send = (op, p = {}) => window.ipc.postMessage('@CONTROL@' + JSON.stringify({ op, ...p }));
const paths = {
  tools: 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 17h6m-3-3v6',
  traffic: 'M5 19V9l4-4m-4 4L1 5M5 16c9 0 12-3 12-11m-4 4 4-4 4 4',
  boost: 'M14 2 4 14h7l-1 8 10-12h-7z',
  profile: 'M4 20a8 7 0 0 1 16 0M8 7a4 4 0 1 0 8 0 4 4 0 1 0-8 0',
  boards: 'M3 4h18v12H3zM12 16v5M6 21l3-5m9 5-3-5M7 12l4-4 3 3 3-2',
  devices: 'M3 4h13v4M3 4v12h7m-9 3h9M14 10h7v11h-7z',
  little: 'M3 5h18v14H3zM11 11h8v6h-8z',
  up: 'M6 15l6-6 6 6',
  side: 'M4 4h16q1 0 1 1v14q0 1-1 1H4q-1 0-1-1V5q0-1 1-1M9 4v16',
  back: 'M20 12H4m7-7-7 7 7 7',
  forward: 'M4 12h16m-7-7 7 7-7 7',
  reload: 'M20 10a8 8 0 1 0-.6 6M20 4v6h-6',
  sliders: 'M3 7h3m4 0h11M3 17h11m4 0h3M10 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0M18 17a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
  search: 'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
  home: 'M3 10 12 3l9 7v10H15v-6H9v6H3z',
  work: 'M3 7h18v13H3zM9 7V4h6v3M3 12q9 4 18 0M12 12v4',
  plus: 'M5 12h14m-7-7v14',
  x: 'M6 6l12 12M18 6 6 18',
  more: 'M5 12h.1m6.9 0h.1m6.9 0h.1',
  archive: 'M3 4h18v5H3zM5 9v11h14V9M10 13h4',
  folder: 'M2 6q0-1 1-1h6l2 2h10q1 0 1 1v10q0 1-1 1H3q-1 0-1-1z',
  open: 'M3 18V5h6l2 2h9v3M3 19h16l3-9H6z',
  right: 'M9 6l6 6-6 6',
  down: 'M6 9l6 6 6-6',
  pin: 'M9 4h10l-2 3v5l3 3H8l3-3V7zM14 15v6',
  star: 'm12 3 2.7 5.6 6.3.9-4.5 4.4 1.1 6.2-5.6-3-5.6 3 1.1-6.2L3 9.5l6.3-.9z',
  split: 'M4 4h16q1 0 1 1v14q0 1-1 1H4q-1 0-1-1V5q0-1 1-1M12 4v16',
  copy: 'M9 9h11v12H9zM5 15H3V3h11v2',
  edit: 'm4 16 12-12 4 4-12 12H4zm10-10 4 4',
  import: 'M4 15v5h16v-5m-8 0V3M7 10l5 5 5-5',
  export: 'M4 15v5h16v-5M12 3v12M7 8l5-5 5 5',
  undo: 'M3 5v6h6M3 11a9 9 0 1 1 2 7',
  globe: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M3 12h18m-9 9q-8-9 0-18 8 9 0 18',
  lock: 'M5 10h14v11H5zM8 10V7a4 4 0 1 1 8 0v3',
  cove: 'M2 14q3-5 6 0t6 0 8 0M3 18q3-4 6 0t6 0 6 0M6 9a6 6 0 0 1 12 0',
  clock: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2',
  check: 'M4 12l5 5L20 6',
  minus: 'M5 12h14',
};
const svg = (body) => '<svg aria-hidden="true" viewBox="0 0 24 24">' + body + '</svg>';
const icon = (k) =>
  svg(
    '<path fill="none" stroke="currentColor" stroke-width="' +
      (k === 'more' ? 3.4 : 1.75) +
      '" stroke-linecap="round" stroke-linejoin="round" d="' +
      (paths[k] || paths.globe) +
      '"/>',
  );
const favicons = {
  'mail.google.com':
    '<path fill="#fff" d="M2 5h20v15H2z"/><path fill="#3479e9" d="M1 8l4 2v10H2q-1 0-1-1z"/><path fill="#26a65a" d="M23 8l-4 2v10h3q1 0 1-1z"/><path fill="#ea4335" d="M1 8q0-6 4-3l7 5 7-5q4-3 4 3L12 16z"/><path fill="#fabb05" d="M19 5q4-3 4 1v2l-4 3z"/><path fill="#c83227" d="M5 5Q1 2 1 6v2l4 3z"/>',
  'youtube.com':
    '<rect x=".2" y="4" width="23.6" height="16" rx="4.8" fill="#f12"/><path fill="white" d="M10 8v8l7-4z"/>',
  'github.com':
    '<circle cx="12" cy="12" r="11.5" fill="#1b1b25"/><path fill="#fff" d="M5 12Q5 10 6 9L6 5 10 7H14L18 5 18 9Q22 16 15 17V23H9V20Q5 21 4 17Q6 17 7 19H9V17Q5 17 5 12Z"/>',
  'calendar.google.com':
    '<rect x="5" y="5" width="14" height="14" fill="white"/><path fill="#4485ed" d="M2 18V4q0-2 2-2h14v4H6v12z"/><path fill="#fabc07" d="M18 6h4v12h-4z"/><path fill="#34a853" d="M6 18h12v4H6z"/><path fill="#e64433" d="M18 18h4l-4 4z"/><path fill="#1463c8" d="M2 18h4v4H2zM18 2h4v4h-4z"/><text font-size="9" text-anchor="middle" fill="#3479ed" font-weight="700" x="12" y="15">31</text>',
  'wikipedia.org':
    '<circle fill="#fff" cx="12" cy="12" r="11.7"/><text font-family="Georgia,serif" font-size="20" x="2" y="19">W</text>',
  'news.ycombinator.com':
    '<rect x="1" y="1" width="22" height="22" rx="4" fill="#ff6600"/><path d="M7 6l5 8 5-8m-5 8v5" stroke="white" stroke-width="1.8" fill="none"/>',
};
const host = (u) => {
  try {
    return new URL(u).host;
  } catch {
    return '';
  }
};
const protectedTab = (t) => t && data.protected.includes(t.id);
const tooltipURL = (t) => (protectedTab(t) ? host(t.url) : t?.url);
const title = (t) =>
  t?.name || (protectedTab(t) ? host(t.url) : t?.title) || host(t?.url) || 'Start Page';
function mark(t) {
  if (!t) return icon('cove');
  if (data.loading.includes(t.id)) return '<span class="spin"></span>';
  const h = host(t.pin || t.url);
  return Object.hasOwn(favicons, h)
    ? svg(favicons[h])
    : '<span class="letter" style="background:hsl(' +
        ([...h].reduce((n, x) => n * 7 + x.charCodeAt(0), 0) % 360 || 224) +
        ' 38% 44%)">' +
        esc(h.slice(0, 1).toUpperCase()) +
        '</span>';
}
const btn = (a, k, tip, id = '', cls = 'ico', disabled = false) =>
  '<button type="button" class="' +
  cls +
  '" data-a="' +
  a +
  '" data-id="' +
  id +
  '" title="' +
  esc(tip) +
  '" aria-label="' +
  esc(tip) +
  '" ' +
  (disabled ? 'disabled' : '') +
  '>' +
  icon(k) +
  '</button>';
const opt = (a, k, name, id = '', hint = '', cls = '') =>
  '<button class="option ' +
  cls +
  '" data-a="' +
  a +
  '" data-id="' +
  id +
  '">' +
  (k.startsWith('<') ? k : icon(k)) +
  '<span class="fill clip">' +
  esc(name) +
  '</span><span class="hint clip">' +
  esc(hint) +
  '</span></button>';
const themes = [
  ['Iris', '#c9d0f5', '#f4d5dd', '#b9bfee', '#5c4da2'],
  ['Lagoon', '#b7dcf0', '#cde8df', '#9bc3e7', '#215574'],
  ['Apricot', '#f7d5bc', '#f3bec7', '#efc6ad', '#944126'],
  ['Moss', '#c6e0c6', '#f1e9c2', '#abcdba', '#335c45'],
  ['Rose', '#f2c5dc', '#ead9fc', '#e8b5d4', '#8d4269'],
  ['Fog', '#d8dfe7', '#e7e4dc', '#c4c7dc', '#425278'],
];
let committing = false,
  lastFind = '';
let data,
  s,
  space,
  tab,
  cmd,
  modal = '',
  menuId = 0,
  choice = 0,
  timer,
  drawer = [],
  highlight = 0,
  mode = '',
  dragged = 0;
const byId = (id) => s.tabs.find((t) => t.id === id);
const sep = '<div class="sep"></div>';
const selected = (t) =>
  data.id === t.id
    ? ' selected'
    : data.second && (t.id === space.active || t.id === data.second)
      ? ' second'
      : '';
function row(t) {
  const x = esc(title(t)),
    reset = t.pin && t.pin !== t.url;
  return (
    '<div class="tab' +
    selected(t) +
    '" data-tab="' +
    t.id +
    '" draggable="true" title="' +
    x +
    '&#10;' +
    esc(tooltipURL(t)) +
    '"><button class="fill" data-a="select" data-id="' +
    t.id +
    '">' +
    mark(t) +
    '<span class="clip fill">' +
    x +
    '</span></button>' +
    (reset ? '<span class="hint">↩</span>' : '') +
    '<div class="actions">' +
    (reset ? btn('reset', 'undo', 'Back to pinned URL', t.id, 'small') : '') +
    btn('tabMenu', 'more', 'Tab options', t.id, 'small') +
    btn(t.pin ? 'remove' : 'close', 'x', t.pin ? 'Move pin to archive' : 'Archive tab', t.id, 'small') +
    '</div></div>'
  );
}
function renderList() {
  const items = s.tabs.filter((t) => t.space === s.current),
    pins = items.filter((t) => t.pin && !t.folder),
    today = items.filter((t) => !t.pin).reverse(),
    favs = s.tabs.filter((t) => !t.space);
  const groups = space.folders
    .map((f) => {
      const tabs = items.filter((t) => t.folder === f.id);
      return (
        '<div class="tab" data-folder="' +
        f.id +
        '"><button class="fill" data-a="fold" data-id="' +
        f.id +
        '">' +
        icon(f.folded ? 'folder' : 'open') +
        '<span class="clip fill">' +
        esc(f.name) +
        '</span></button><span class="hint">' +
        icon(f.folded ? 'right' : 'down') +
        '</span><div class="actions">' +
        btn('folderMenu', 'more', 'Folder options', f.id, 'small') +
        '</div></div>' +
        (f.folded
          ? ''
          : '<div class="indent">' +
            (tabs.map(row).join('') ||
              '<div class="tab dim" data-folder="' + f.id + '">Drag tabs here</div>') +
            '</div>')
      );
    })
    .join('');
  $('list').innerHTML =
    '<div id="favs" data-drop="fav">' +
    favs
      .map(
        (t) =>
          '<button class="fav' +
          selected(t) +
          '" data-tab="' +
          t.id +
          '" draggable="true" data-a="select" data-id="' +
          t.id +
          '" title="' +
          esc(title(t)) +
          '">' +
          mark(t) +
          '</button>',
      )
      .join('') +
    '</div>' +
    '<div class="bar heading" data-drop="pin"><button class="fill clip strong" data-a="spaces">' +
    icon(space.id === 2 ? 'work' : 'home') +
    '<span class="clip fill">' +
    esc(space.name) +
    '</span></button>' +
    btn('spaceMenu', 'more', 'Space options') +
    '</div>' +
    groups +
    pins.map(row).join('') +
    sep +
    (today.length
      ? '<div class="bar today" data-drop="today">Today<button class="right" data-a="clear" title="Archive unselected Today tabs">Clear</button></div>'
      : '') +
    '<div class="tab dim" data-drop="today"><button class="fill" data-a="new">' +
    icon('plus') +
    '<span class="clip fill">New Tab</span><span class="hint">' +
    cmd +
    'T</span></button></div>' +
    (!data.id ? '<div class="tab selected">' + icon('cove') + 'Start Page</div>' : '') +
    today.map(row).join('');
  $('dock').innerHTML =
    btn('archive', 'archive', 'Archive') +
    btn('tools', 'tools', 'Workspace tools') +
    '<div id="dots">' +
    s.spaces
      .map(
        (w) =>
          '<button class="dot ' +
          (w.id === s.current ? 'current' : '') +
          '" title="' +
          esc(w.name) +
          '" aria-label="' +
          esc(w.name) +
          '" data-a="space" data-id="' +
          w.id +
          '">' +
          (w.id === s.current ? icon(w.id === 2 ? 'work' : 'home') : '') +
          '</button>',
      )
      .join('') +
    '</div>' +
    btn('plus', 'plus', 'Add or import');
}
function update(next) {
  const changed = data?.s.current !== next.s.current || data?.id !== next.id;
  data = next;
  s = next.s;
  tab = byId(next.id);
  space = s.spaces.find((w) => w.id === s.current);
  cmd = next.mac ? '⌘' : 'Ctrl+';
  document.body.className = (next.mac ? 'mac ' : '') + (s.sidebar ? '' : 'noside');
  $('sidebar').hidden = !s.sidebar;
  const vars = document.documentElement.style;
  vars.setProperty('--side', s.width + 'px');
  ['wash', 'blush', 'violet', 'tint'].forEach((prop, i) =>
    vars.setProperty('--' + prop, themes[space.theme][i + 1]),
  );
  const side = btn('side', 'side', 'Toggle sidebar · ' + cmd + 'S');
  const controls =
    btn('back', 'back', 'Back', '', 'ico', !next.back) +
    btn('forward', 'forward', 'Forward', '', 'ico', !next.forward) +
    (next.loading.includes(next.id)
      ? btn('stop', 'x', 'Stop')
      : btn('reload', 'reload', 'Reload', '', 'ico', !tab));
  $('nav').innerHTML = side + '<div class="fill"></div>' + controls;
  const url = tab?.url || '';
  const domain = (u) => (u.startsWith('http:') ? 'HTTP · ' + host(u) : host(u));
  $('address').innerHTML =
    '<button data-a="address" class="fill" title="' +
    esc(tooltipURL(tab) || 'Search or enter URL') +
    '">' +
    icon(tab ? 'globe' : 'search') +
    '<span class="clip">' +
    esc(tab ? domain(url) : 'Search or enter URL') +
    '</span></button>' +
    (tab
      ? btn('copy', 'copy', 'Copy URL', tab.id, 'small')
      : btn('settings', 'sliders', 'Settings', '', 'small'));
  renderList();
  $('home').hidden = !!tab && !modal;
  $('toolbar').hidden = !tab || !!modal;
  const origin = (t) =>
    '<button data-a="origin" class="origin ' +
    (t.id === next.id ? 'active' : '') +
    '" data-id="' +
    t.id +
    '" title="' +
    esc(tooltipURL(t)) +
    '">' +
    icon('globe') +
    '<span class="clip">' +
    esc(domain(t.url)) +
    '</span></button>';
  if (tab)
    $('toolbar').innerHTML =
      (!s.sidebar ? side + controls : '') +
      (next.second
        ? origin(byId(space.active)) + origin(byId(next.second))
        : !s.sidebar
          ? origin(tab)
          : '<button class="clip dim" style="max-width:48%;padding:5px" data-a="address"><span class="clip">' +
            esc(title(tab)) +
            '</span></button>') +
      '<div class="fill"></div>' +
      btn('boost', 'boost', 'Boost this site') +
      btn('pin', tab.pin ? 'check' : 'pin', tab.pin ? 'Unpin' : 'Pin tab') +
      btn('split', 'split', next.second ? 'Separate tabs' : 'Split view') +
      btn('pageMenu', 'more', 'Page options');
  $('top').innerHTML =
    (s.sidebar ? '' : side) +
    '<div class="fill"></div>' +
    btn('tools', 'tools', 'Workspace tools') +
    btn('settings', 'sliders', 'Customize Cove');
  $('bottom').innerHTML =
    (s.hint
      ? '<div class="bar glass"><button data-a="import">' +
        icon('import') +
        'Import from Arc</button>' +
        btn('hint', 'x', 'Dismiss', '', 'small') +
        '</div>'
      : '') +
    '<div class="fill"></div><span class="bar word">' +
    icon('cove') +
    'Cove</span>';
  $('search').innerHTML =
    icon('search') + '<span class="fill clip">Search or enter URL</span><kbd>' + cmd + 'T</kbd>';
  clock();
  if (changed) {
    $('dots').querySelector('.current')?.scrollIntoView({ block: 'nearest' });
    $('list').querySelector('.selected')?.scrollIntoView({ block: 'nearest' });
  }
}
let clockTimer, clockMinute;
function clock() {
  clearTimeout(clockTimer);
  if (!s || $('home').hidden || document.hidden) return;
  const minute = Math.floor(Date.now() / 60000) + '/' + s.clock24;
  clockTimer = setTimeout(clock, 60020 - (Date.now() % 60000));
  if (minute === clockMinute) return;
  clockMinute = minute;
  const now = new Date();
  $('clock').textContent =
    (s.clock24 ? String(now.getHours()).padStart(2, '0') : now.getHours() % 12 || 12) +
    ':' +
    String(now.getMinutes()).padStart(2, '0');
  $('date').textContent = now.toLocaleDateString('en-US', {
    weekday: 'long',
    month: 'long',
    day: 'numeric',
  });
}
function toast(t) {
  $('toast').textContent = t;
  $('toast').hidden = false;
  clearTimeout(timer);
  timer = setTimeout(() => ($('toast').hidden = true), 3600);
}
function copyURL(id) {
  if (data.protected.includes(id)) {
    toast('Sign-in link left off the clipboard. Select the address manually if you need it.');
    return;
  }
  let a = document.createElement('textarea');
  a.value = byId(id)?.url || '';
  document.body.append(a);
  a.select();
  const ok = document.execCommand('copy');
  a.remove();
  toast(ok ? 'URL copied' : 'Select the URL with ' + cmd + 'L to copy it.');
}

function dismiss() {
  $('menu').hidden = true;
  if (!modal) return;
  if (modal === 'confirm' && $('dialog').querySelector('[data-a=commit]') && !committing)
    send('cancelImport');
  modal = '';
  $('shade').hidden = true;
  $('dialog').replaceChildren();
  $('home').hidden = !!tab;
  clock();
  $('toolbar').hidden = !tab;
  send('overlay', { open: false });
}
function show(type, html, cls = '') {
  $('menu').hidden = true;
  modal = type;
  $('home').hidden = false;
  clock();
  $('toolbar').hidden = true;
  $('shade').hidden = false;
  $('dialog').className = cls;
  $('dialog').innerHTML = html;
  send('overlay', { open: true });
  requestAnimationFrame(() => {
    let f = $('dialog').querySelector('input');
    if (f && !['checkbox', 'color', 'radio'].includes(f.type)) {
      f.focus();
      f.select();
    } else $('dialog').querySelector('button')?.focus();
  });
}
const header = (name) =>
  '<div class="bar"><h2 class="fill">' + esc(name) + '</h2>' + btn('dismiss', 'x', 'Close') + '</div>';
const buttons = (name, op = 'submit') =>
  '<div class="bar"><button class="minor right" data-a="dismiss">Cancel</button><button data-a="' +
  op +
  '" class="ok">' +
  name +
  '</button></div>';
function palette(which) {
  mode = which;
  highlight = 0;
  const hint =
    which === 'private'
      ? 'Open a private window · Enter an address or search'
      : which === 'peek'
        ? 'Peek at a URL or search'
        : which === 'little'
          ? 'Open in Little Cove'
          : which === 'address'
            ? 'Edit address'
            : which === 'split'
              ? 'Open alongside this tab'
              : 'Search the web, tabs, or commands';
  show(
    'palette',
    '<div class="bar queryrow">' +
      icon(which === 'split' ? 'split' : 'search') +
      '<input spellcheck="false" autocomplete="off" placeholder="' +
      hint +
      '" id="query"><kbd>esc</kbd></div><div id="results"></div>',
    'palette',
  );
  if (which === 'address' && tab) $('query').value = tab.url;
  results();
}
function results() {
  const q = $('query').value.trim(),
    commandOnly = q.startsWith('>') && !['private', 'split'].includes(mode),
    match = (commandOnly ? q.slice(1).trim() : q).toLowerCase();
  const list = [];
  if (q && !commandOnly)
    list.push(['go', 'search', q, 0, mode === 'split' ? 'Split view' : mode === 'address' ? 'Go' : 'Open']);
  const tabs = (mode === 'private' ? [] : s.tabs)
    .filter(
      (t) =>
        t.id !== data.id &&
        (mode !== 'split' || t.space === s.current || !t.space) &&
        (title(t) + ' ' + t.url).toLowerCase().includes(match),
    )
    .sort((a, b) => b.touched - a.touched);
  for (const t of tabs.slice(0, commandOnly ? 0 : q ? 5 : 4))
    list.push([
      mode === 'peek' ? 'peekTab' : mode === 'little' ? 'littleTab' : mode === 'split' ? 'pair' : 'select',
      mark(t),
      title(t),
      t.id,
      t.space ? s.spaces.find((w) => w.id === t.space)?.name : 'Favorite',
    ]);
  if (!['private', 'split'].includes(mode)) {
    const commands = [
      ['tools', 'tools', 'Workspace Tools'],
      ...toolSections,
      ['peek', 'globe', 'Peek at a link'],
      ['little', 'little', 'Open Little Cove'],
      ['private', 'lock', 'New Private Window'],
      ...s.spaces.map((w) => ['space', 'home', 'Switch to ' + w.name, w.id]),
      ...s.boards.map((b) => ['editBoard', 'boards', 'Easel · ' + b.title, b.id]),
      ['home', 'home', 'Start Page'],
      ['pin', 'pin', tab?.pin ? 'Unpin Tab' : 'Pin Tab'],
      ['split', 'split', 'Split View'],
      ['addFolder', 'folder', 'New Folder'],
      ['addSpace', 'plus', 'New Space'],
      ['archive', 'archive', 'Archive'],
      ['import', 'import', 'Import from Arc'],
      ['settings', 'sliders', 'Settings'],
    ];
    list.push(
      ...commands
        .filter(
          ([a, , name]) =>
            name.toLowerCase().includes(match) && (tab || !['pin', 'split', 'home'].includes(a)),
        )
        .slice(0, commandOnly ? 40 : 4),
    );
  }
  drawer = list;
  highlight = Math.min(highlight, Math.max(0, list.length - 1));
  $('results').innerHTML =
    sep + list.map(([a, k, n, id, h], i) => opt(a, k, n, id, h, i === highlight ? 'on' : '')).join('');
}
function menu(html, anchor, id = 0) {
  menuId = id;
  const el = $('menu');
  el.hidden = false;
  el.innerHTML = html;
  const r = anchor?.getBoundingClientRect() || { left: 14, bottom: 85 };
  el.style.left = Math.max(4, Math.min(r.left, (tab ? s.width : innerWidth) - el.offsetWidth - 8)) + 'px';
  el.style.top = Math.max(5, Math.min(innerHeight - el.offsetHeight - 8, r.bottom + 3)) + 'px';
}
function pageMenu(t, anchor, expanded = false) {
  if (!t) return;
  let html =
    opt(t.pin ? 'unpin' : 'pin', 'pin', t.pin ? 'Move to Today' : 'Pin tab', t.id) +
    opt(
      t.space ? 'favorite' : 'unpin',
      'star',
      t.space ? 'Add to Favorites' : 'Remove from Favorites',
      t.id,
    ) +
    opt('rename', 'edit', 'Rename…', t.id);
  if (t.pin && t.pin !== t.url)
    html += opt('reset', 'undo', 'Go to saved URL', t.id) + opt('setPin', 'pin', 'Save current URL', t.id);
  html +=
    opt('copy', 'copy', 'Copy URL', t.id) +
    opt('peekTab', 'globe', 'Peek', t.id) +
    opt('littleTab', 'little', 'Open in Little Cove', t.id);
  if (tab && t.id !== space.active) html += opt('pair', 'split', 'Open alongside', t.id);
  html += opt('move', 'folder', 'Move to…', t.id) + sep;
  if (t.id === data.id)
    html +=
      opt('find', 'search', 'Find on page', t.id, cmd + 'F') +
      '<div class="bar" style="padding:3px 7px"><span class="fill">Zoom</span>' +
      btn('zoomOut', 'minus', 'Zoom out') +
      '<button data-a="resetZoom">' +
      t.zoom +
      '%</button>' +
      btn('zoomIn', 'plus', 'Zoom in') +
      '</div>' +
      sep;
  html += opt('remove', 'archive', 'Move to archive', t.id);
  if (expanded || !s.sidebar) show('options', header('Page options') + html);
  else menu(html, anchor, t.id);
}
function form(type, id) {
  const w = space.folders.find((f) => f.id === id),
    t = byId(id);
  const [name, hint, value] = {
    editSpace: ['Edit Space', 'Space name', space.name],
    addSpace: ['New Space', 'Space name', ''],
    editFolder: ['Rename folder', 'Folder name', w?.name],
    addFolder: ['New folder', 'Folder name', ''],
    rename: ['Rename tab', t?.title, t?.name || title(t)],
  }[type];
  choice = type === 'addSpace' ? s.spaces.length % themes.length : space.theme;
  show(
    type,
    header(name) +
      '<input id="field" maxlength="90" class="field" data-id="' +
      id +
      '" value="' +
      esc(value) +
      '" placeholder="' +
      esc(hint) +
      '">' +
      (type.endsWith('Space')
        ? '<div class="bar">' +
          themes
            .map(
              ([n, a, b], i) =>
                '<button data-a="theme" title="' +
                n +
                '" data-id="' +
                i +
                '" style="background:linear-gradient(135deg,' +
                a +
                ',' +
                b +
                ')" class="swatch ' +
                (choice === i ? 'on' : '') +
                '"></button>',
            )
            .join('') +
          '</div>'
        : '') +
      buttons(type.startsWith('add') ? 'Create' : 'Save'),
    'form',
  );
}
function preferences() {
  const options = (arr, value) =>
    arr
      .map(
        ([id, name]) =>
          '<option value="' + id + '" ' + (id === value ? 'selected' : '') + '>' + name + '</option>',
      )
      .join('');
  show(
    'settings',
    header('Settings') +
      opt('tools', 'tools', 'Workspace tools', '', 'Profiles, routing & more') +
      '<label>Search engine<select id="engine">' +
      options(
        ['DuckDuckGo', 'Google', 'Bing'].map((k) => [k, k]),
        s.engine,
      ) +
      '</select></label>' +
      '<label>Archive inactive Today tabs<select id="hours">' +
      options(
        [
          [0, 'Never'],
          [12, 'After 12 hours'],
          [24, 'After 1 day'],
          [168, 'After 7 days'],
          [720, 'After 30 days'],
        ],
        s.hours,
      ) +
      '</select></label>' +
      '<label>24-hour clock<input id="clock24" type="checkbox" ' +
      (s.clock24 ? 'checked' : '') +
      '></label>' +
      '<div id="updates"></div>' +
      '<div class="bar"><button class="minor" data-a="editSpace">Space theme</button><button class="minor" data-a="import">Import links</button><button class="minor" data-a="export">Export links</button><button class="ok right" data-a="dismiss">Done</button></div>' +
      '<p style="margin:0">Profile &nbsp;' +
      esc(identityName()) +
      '<br>Shift-click to Peek. Add Alt or Option for Split View. Type &gt; in a new tab for commands.</p>',
    'form',
  );
  send('updater');
}
function updateStatus(u) {
  const panel = $('updates');
  if (!panel || modal !== 'settings') return;
  panel.innerHTML =
    '<label>Automatic preview updates<input type="checkbox" id="autoUpdate" ' +
    (u.enabled ? 'checked ' : '') + (u.available ? '' : 'disabled') + '></label>' +
    '<div class="bar"><p class="fill">Cove ' + esc(u.version) + ' · ' + esc(u.status) +
    '</p><button class="minor" data-a="checkUpdate" ' +
    (u.enabled && !u.busy ? '' : 'disabled') + '>Check now</button></div>';
}
function confirmAction(op, name, description, button) {
  show('confirm', header(name) + '<p>' + esc(description) + '</p>' + buttons(button, op), 'form');
}
function preview(summary) {
  confirmAction('commit', 'Import links', summary, 'Import');
}
function action(a, id = 0, anchor = null) {
  const t = byId(id || data.id);
  $('menu').hidden = true;
  if (toolAction(a, id, anchor)) return;
  switch (a) {
    case 'dismiss':
      return dismiss();
    case 'commit':
      committing = true;
      dismiss();
      committing = false;
      send('commit');
      return;
    case 'new':
    case 'address':
      return palette(a);
    case 'origin':
      if (id === data.id) return palette('address');
      send('select', { id });
      return;
    case 'go': {
      const text = $('query').value;
      dismiss();
      send('navigate', { mode, text });
      return;
    }
    case 'split':
      if (!tab) return palette('new');
      if (!data.second) return palette('split');
      id = 0;
      break;
    case 'pair':
      a = 'split';
      break;
    case 'addSpace':
    case 'editSpace':
    case 'addFolder':
    case 'editFolder':
    case 'rename':
      return form(a, id);
    case 'theme':
      choice = id;
      document.querySelectorAll('.swatch').forEach((x, i) => x.classList.toggle('on', id === i));
      return;
    case 'submit': {
      const text = $('field').value.trim(),
        type = modal;
      if (!text && type !== 'rename') return $('field').focus();
      id = +$('field').dataset.id;
      dismiss();
      send(type, { text, id, theme: choice });
      return;
    }
    case 'spaces':
      return menu(
        s.spaces.map((w) => opt('space', w.id === s.current ? 'check' : 'home', w.name, w.id)).join('') +
          sep +
          opt('addSpace', 'plus', 'New Space'),
        anchor,
      );
    case 'plus':
      return menu(
        opt('new', 'plus', 'New tab', 0, cmd + 'T') +
          opt('addFolder', 'folder', 'New folder') +
          opt('addSpace', 'home', 'New Space') +
          sep +
          opt('import', 'import', 'Import links…') +
          opt('export', 'export', 'Export links…') +
          opt('settings', 'sliders', 'Settings'),
        anchor,
      );
    case 'spaceMenu':
      return menu(
        opt('editSpace', 'sliders', 'Edit Space & theme') +
          opt('addFolder', 'folder', 'New folder') +
          opt('addSpace', 'plus', 'New Space') +
          opt('settings', 'sliders', 'Settings') +
          (s.spaces.length > 1 ? sep + opt('askDelete', 'x', 'Delete Space', '', '', 'danger') : ''),
        anchor,
      );
    case 'askDelete':
      return confirmAction(
        'deleteSpace',
        'Delete ' + space.name + '?',
        'This removes its folders and moves its tabs to the archive. Only the latest 500 archived links are retained.',
        'Delete Space',
      );
    case 'folderMenu':
      return menu(
        opt('editFolder', 'edit', 'Rename folder', id) + opt('deleteFolder', 'x', 'Ungroup tabs', id),
        anchor,
      );
    case 'tabMenu':
    case 'pageMenu':
      return pageMenu(t, anchor, a === 'pageMenu');
    case 'copy':
      if (t) copyURL(t.id);
      dismiss();
      return;
    case 'move':
      if (!t) return;
      menuId = t.id;
      return show(
        'move',
        header('Move tab') +
          sep +
          opt('pinHere', 'pin', 'Pinned tabs') +
          opt('unpin', 'clock', 'Today', t.id) +
          space.folders.map((f) => opt('toFolder', 'folder', f.name, f.id)).join('') +
          sep +
          s.spaces
            .filter((w) => w.id !== s.current)
            .map((w) => opt('toSpace', 'home', w.name, w.id))
            .join(''),
      );
    case 'pinHere':
    case 'toFolder':
    case 'toSpace':
      dismiss();
      return send('place', {
        id: menuId,
        value: a === 'toFolder' ? id : 0,
        pin: true,
        space: a === 'toSpace' ? id : s.current,
      });
    case 'pin':
    case 'unpin':
    case 'favorite':
      if (!t) return;
      dismiss();
      return send('place', {
        id: t.id,
        pin: a === 'pin' ? !t.pin : a === 'favorite',
        space: a === 'favorite' ? 0 : s.current,
      });
    case 'zoomIn':
    case 'zoomOut':
    case 'resetZoom':
      if (tab)
        send('zoom', {
          id: tab.id,
          value: a === 'resetZoom' ? 100 : tab.zoom + (a === 'zoomIn' ? 10 : -10),
        });
      dismiss();
      return;
    case 'find':
      if (!tab) return;
      show(
        'find',
        header('Find on page') +
          '<div class="bar"><input class="field fill" id="needle" placeholder="Find text"><button data-a="findPrev" class="minor">Previous</button><button data-a="findNext" class="ok">Next</button></div>',
        'form',
      );
      $('needle').value = lastFind;
      return;
    case 'findNext':
    case 'findPrev': {
      let text = $('needle').value;
      dismiss();
      if (text) {
        lastFind = text;
        send('find', { text, reverse: a === 'findPrev' });
      }
      return;
    }
    case 'archive':
      return show(
        'archive',
        header('Archive') +
          (s.archive.length
            ? '<div class="bar"><p class="fill">Select a tab to restore it.</p><button class="minor danger" data-a="askEmpty">Clear archive</button></div>' +
              [...s.archive]
                .reverse()
                .map((x) => opt('restore', mark(x), title(x), x.id, host(x.url)))
                .join('')
            : '<p>Closed tabs will appear here. Use ' + cmd + '⇧T to reopen the last one.</p>'),
      );
    case 'askEmpty':
      return confirmAction(
        'empty',
        'Clear the archive?',
        'This removes all archived links. The backup from your last launch is unchanged.',
        'Clear',
      );
    case 'updates':
      preferences();
      return send('checkUpdate');
    case 'checkUpdate':
      return send('checkUpdate');
    case 'settings':
      return preferences();
    case 'close':
    case 'reload':
    case 'stop':
    case 'back':
    case 'forward':
    case 'remove':
    case 'reset':
    case 'setPin':
      if (!t) return;
      id = t.id;
      break;
  }
  dismiss();
  send(a, { id });
}
function shortcut(key) {
  if (!s) return;
  if (key === 'escape' || (key === 'close' && modal)) {
    dismiss();
    return;
  }
  if (key === 'next' || key === 'prev') {
    const ids = [
      ...s.tabs.filter((t) => !t.space),
      ...s.tabs.filter((t) => t.space === s.current && t.pin),
      ...s.tabs.filter((t) => t.space === s.current && !t.pin).reverse(),
    ].map((t) => t.id);
    if (ids.length)
      action('select', ids[(ids.indexOf(data.id) + (key === 'next' ? 1 : -1) + ids.length) % ids.length]);
    return;
  }
  action(key === 'space' ? 'addSpace' : key === 'folder' ? 'addFolder' : key);
}
document.addEventListener('click', (e) => {
  const b = e.target.closest('[data-a]');
  if (b) {
    action(b.dataset.a, +b.dataset.id || 0, b);
    return;
  }
  if (e.target === $('shade')) dismiss();
  if (!e.target.closest('#menu')) $('menu').hidden = true;
});
document.addEventListener('contextmenu', (e) => {
  if (e.target.closest('input,textarea')) return;
  e.preventDefault();
  let t = e.target.closest('[data-tab]'),
    f = e.target.closest('[data-folder]');
  if (t) pageMenu(byId(+t.dataset.tab), t);
  else if (f) action('folderMenu', +f.dataset.folder, f);
  else if (e.target.closest('#sidebar')) action('spaceMenu', 0, e.target);
});
document.addEventListener('keydown', (e) => {
  if (e.isComposing) return;
  if (e.key === 'Escape') {
    e.preventDefault();
    dismiss();
    return;
  }
  if (modal === 'palette' && ['ArrowUp', 'ArrowDown', 'Enter'].includes(e.key)) {
    e.preventDefault();
    if (e.key === 'Enter') {
      if (e.shiftKey && mode !== 'private' && $('query').value.trim()) {
        mode = 'split';
        action('go');
        return;
      }
      const row = drawer[highlight];
      if (row) action(row[0], row[3] || 0);
      return;
    }
    if (drawer.length) {
      highlight = (highlight + drawer.length + (e.key === 'ArrowDown' ? 1 : -1)) % drawer.length;
      results();
      $('results').querySelector('.on')?.scrollIntoView({ block: 'nearest' });
    }
    return;
  }
  if (modal === 'workspace' || modal === 'easel') return;
  if (e.key === 'Enter' && e.target.matches('input') && !e.isComposing) {
    e.preventDefault();
    action(modal === 'find' ? 'findNext' : 'submit');
    return;
  }
  if (e.ctrlKey && e.key === 'Tab') {
    e.preventDefault();
    shortcut(e.shiftKey ? 'prev' : 'next');
    return;
  }
  if (!data?.mac && e.ctrlKey) {
    const a = (
      e.shiftKey
        ? {
            a: 'archive',
            d: 'split',
            t: 'restore',
            h: 'home',
            k: 'tools',
            p: 'private',
            n: 'space',
            f: 'folder',
            '+': 'zoomIn',
          }
        : {
            l: 'address',
            t: 'new',
            w: 'close',
            r: 'reload',
            s: 'side',
            d: 'pin',
            f: 'find',
            '[': 'back',
            ']': 'forward',
            '=': 'zoomIn',
            '-': 'zoomOut',
            0: 'resetZoom',
            ',': 'settings',
          }
    )[e.key.toLowerCase()];
    if (a) {
      e.preventDefault();
      shortcut(a);
    }
  }
});
document.addEventListener('change', (e) => {
  if (modal === 'settings' && e.target.id === 'autoUpdate')
    return send('updatesToggle', { enabled: e.target.checked });
  if (modal === 'settings')
    send('preferences', { text: $('engine').value, value: +$('hours').value, clock: $('clock24').checked });
});
document.addEventListener('input', (e) => {
  if (e.target.id === 'query') {
    highlight = 0;
    results();
  }
});
document.addEventListener('dragstart', (e) => {
  dragged = +e.target.closest('[data-tab]')?.dataset.tab || 0;
  if (dragged) e.dataTransfer.setData('text/plain', String(dragged));
});
function dropEl(e) {
  return e.target.closest('[data-tab],[data-folder],[data-drop],[data-a="space"]');
}
function unmark() {
  document.querySelector('.drop')?.classList.remove('drop');
}
document.addEventListener('dragover', (e) => {
  if (!dragged) return;
  e.preventDefault();
  unmark();
  dropEl(e)?.classList.add('drop');
});
document.addEventListener('dragend', () => {
  dragged = 0;
  unmark();
});
document.addEventListener('drop', (e) => {
  e.preventDefault();
  unmark();
  let dest = dropEl(e);
  if (!dragged || !dest) return;
  let target = byId(+dest.dataset.tab);
  let w =
    target?.space ??
    (dest.dataset.drop === 'fav' ? 0 : dest.dataset.a === 'space' ? +dest.dataset.id : s.current);
  if (target?.id !== dragged)
    send('place', {
      id: dragged,
      space: w,
      value: target?.folder || +dest.dataset.folder || 0,
      pin: target ? !!target.pin : dest.dataset.drop !== 'today',
      before:
        target && !target.pin
          ? s.tabs.slice(s.tabs.indexOf(target) + 1).find((t) => t.space === target.space && !t.pin)?.id ||
            0
          : target?.id || 0,
    });
  dragged = 0;
});
document.addEventListener('mousedown', (e) => {
  if (e.button !== 0 || e.target.closest('button,input,select,[data-tab]')) return;
  if (e.target === $('grip')) {
    let x = s.width;
    document.onmousemove = (m) => {
      x = Math.max(206, Math.min(m.clientX, 380));
      document.documentElement.style.setProperty('--side', x + 'px');
    };
    document.onmouseup = () => {
      send('width', { value: x });
      document.onmousemove = document.onmouseup = null;
    };
  } else if (e.target.closest('#nav,#toolbar,#top')) send(e.detail === 2 ? 'maximize' : 'drag');
});
document.addEventListener('auxclick', (e) => {
  const el = e.target.closest('[data-tab]');
  if (e.button === 1 && el) action('close', +el.dataset.tab);
});
document.addEventListener('visibilitychange', clock);
let repaint;
new ResizeObserver(() => {
  clearTimeout(repaint);
  // Keep the cached image briefly during rapid tab and palette switches.
  repaint = setTimeout(paint, $('home').hidden ? 3000 : 40);
}).observe($('scene'));
