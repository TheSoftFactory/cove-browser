// Bundled controls only. Web pages never receive this document.
const toolSections = [
  ['traffic', 'traffic', 'Air Traffic Control'],
  ['profiles', 'profile', 'Profiles'],
  ['boost', 'boost', 'Boosts'],
  ['boards', 'boards', 'Easels'],
  ['extensions', 'tools', 'Extensions'],
  ['devices', 'devices', 'Device sync'],
  ['activity', 'clock', 'Browsing activity'],
];
let section = 'traffic',
  ruleIndex = -1,
  peers = null,
  draft = null,
  chosenInk = 1;
const identityName = (id = space.profile) => s.profiles.find((p) => p.id === id)?.name || '';
const ctl = (a, name, id = 0, css = 'minor') =>
  `<button class="${css}" data-a="${a}" data-id="${id}">${esc(name)}</button>`;
const input = (id, hint, value = '', extra = '') =>
  `<input class="field" id="${id}" autocomplete="off" placeholder="${esc(hint)}" aria-label="${esc(hint)}" value="${esc(value)}" ${extra}>`;
const picks = (id, options, current) =>
  `<select id="${id}" aria-label="${id}">${options.map(([k, v]) => `<option value="${esc(k)}" ${k === current ? 'selected' : ''}>${esc(v)}</option>`).join('')}</select>`;
const toolRow = (name, hint, controls) =>
  `<div class="toolrow"><div class="fill"><strong>${esc(name)}</strong><small>${esc(hint)}</small></div>${controls}</div>`;
const group = (...items) => `<div class="bar toolgroup">${items.join('')}</div>`;
const toggle = (a, id, on) => ctl(a, on ? 'On' : 'Off', id, 'toggle ' + (on ? 'enabled' : ''));
const matchTypes = [
  ['domain', 'Domain and subdomains'],
  ['host', 'Exact host'],
  ['prefix', 'URL starts with'],
  ['contains', 'URL contains'],
  ['any', 'Any URL'],
];
const destinations = () => [
  ['current', 'Current Space'],
  ['peek', 'Peek'],
  ['little', 'Little Cove'],
  ...s.spaces.map((w) => [String(w.id), 'Space · ' + w.name]),
];
const ruleTarget = (r) => (r.target === 'space' ? String(r.space) : r.target);
function routing() {
  return `<p>New tabs and incoming links use the first matching rule. Editing the current address keeps you in this Space.</p>
 ${toolRow('Use Little Cove for incoming links', 'When no rule matches', toggle('littleDefault', 0, s.little))}
 <div class="bar"><h3 class="fill">Rules in order</h3>${ctl('addRule', '＋  New rule', 0, 'ok')}</div>
 ${s.rules.length ? s.rules.map((r, i) => toolRow(i + 1 + '   ' + (r.pattern || 'Any URL') + (r.source ? '  ·  ' + r.source : ''), matchTypes.find(([k]) => k === r.kind)?.[1] + '   →   ' + destinations().find(([k]) => k === ruleTarget(r))?.[1], toggle('ruleToggle', i, r.enabled) + btn('ruleUp', 'up', 'Move up', i, 'ico', !i) + btn('ruleDown', 'down', 'Move down', i, 'ico', i === s.rules.length - 1) + btn('editRule', 'edit', 'Edit', i) + btn('ruleRemove', 'x', 'Remove', i))).join('') : '<div class="blank">Route a work domain to Work, or open a news site in Peek.</div>'}
 <h3>Test an incoming link</h3>
 ${group(input('testURL', 'https://example.org'), input('testApp', 'Source label'), ctl('checkRoute', 'Test'))}
 <output id="result">Try a link without visiting it.</output>`;
}
function editRule(index) {
  const r = s.rules[index] || {
    kind: 'domain',
    pattern: '',
    source: '',
    target: 'space',
    space: s.current,
  };
  ruleIndex = index;
  $('toolBody').innerHTML = `<h3>${index < 0 ? 'New rule' : 'Edit rule'}</h3>
 <label>When the link matches</label>${picks('matchType', matchTypes, r.kind)}${input('pattern', 'example.org', r.pattern)}
 <label>From source</label>${input('source', 'Any source', r.source)}
 <p>Use Cove for the command bar, Popup for new windows, or a sender label supplied with --from. Ordinary OS links have no source label.</p>
 <label>Open in</label>${picks('targetSpace', destinations(), ruleTarget(r))}
 ${group(ctl('traffic', 'Cancel'), ctl('saveRule', 'Save rule', 0, 'ok'))}`;
  $('matchType').onchange = () => {
    $('pattern').hidden = $('matchType').value === 'any';
  };
  $('matchType').onchange();
  $('pattern').focus();
}
function routeResult(text) {
  if ($('result')) $('result').textContent = text;
}
function profilesPanel() {
  return `<p>Choose the cookie and site storage used by <b>${esc(space.name)}</b>. Switching profiles unloads open pages in this Space. Save any unfinished work first.</p>
 ${s.profiles
   .map((p) =>
     toolRow(
       p.name,
       s.spaces
         .filter((w) => w.profile === p.id)
         .map((w) => w.name)
         .join(', ') || 'No Spaces',
       p.id === space.profile ? '<span class="tag">In use</span>' : ctl('changeIdentity', 'Use here', p.id),
     ),
   )
   .join('')}
 <h3>New profile for this Space</h3>${group(input('newIdentity', 'Profile name', '', 'maxlength=80'), ctl('createIdentity', 'Create & switch', 0, 'ok'))}
 <h3>Rename current profile</h3>${group(input('renameProfile', 'Profile name', identityName(), 'maxlength=80'), ctl('renameIdentity', 'Rename'))}
 <p>History in the sidebar, saved URLs, Favorites, and Easels are visible in all profiles on this device.</p>`;
}
const presets = [
  [
    'Warm paper',
    'html,body,main,article {background:#f8f0df !important;color:#3d3026 !important}\na {color:#854b20 !important}',
  ],
  [
    'Dark',
    'html,body,main,article {background:#1a1d26 !important;color:#e6e8f0 !important}\na {color:#a4c3ff !important}',
  ],
  [
    'Reader',
    'article,main {max-width:72ch !important;margin-inline:auto !important;font:20px/1.7 Georgia,serif !important}',
  ],
  [
    'Less motion',
    '*,*::before,*::after {animation:none !important;transition:none !important;scroll-behavior:auto !important}',
  ],
];
function boostPanel() {
  const domain = tab ? new URL(tab.url).hostname : '';
  const current = s.boosts.find((b) => b.profile === space.profile && b.host === domain);
  return (
    (domain
      ? `<p>Customize <b>${esc(domain)}</b> in ${esc(identityName())}. Presets add CSS to your draft. Only use styles you trust.</p>
 ${group(...presets.map(([name], i) => ctl('preset', name, i)))}
 <textarea id="cssText" data-domain="${esc(domain)}" data-profile="${space.profile}" rows="6" spellcheck="false" aria-label="Site CSS" placeholder="Write CSS or choose a preset">${esc(current?.css)}</textarea>
 ${group(input('hideSelector', 'CSS selector, e.g. .newsletter'), ctl('hideElement', 'Hide element'))}
 ${group(ctl('clearCss', 'Clear editor'), ctl('saveBoost', 'Apply Boost', 0, 'ok right'))}`
      : '<p>Open a site to change its colors, type or layout.</p>') +
    `<h3>${esc(identityName())} · Saved Boosts</h3>${s.boosts.map((b, i) => (b.profile === space.profile ? toolRow(b.host, 'Exact host', toggle('toggleBoost', i, b.enabled) + btn('deleteBoost', 'x', 'Delete Boost', i)) : '')).join('') || '<div class="blank">No styles saved in this profile.</div>'}`
  );
}
function extensionPanel() {
  return `<p>Install an unpacked Manifest V3 folder in <b>${esc(identityName())}</b>. Cove supports top-level CSS and page scripts on explicit sites. Scripts run in the page after load. Reload open tabs after changes.</p>
 ${group(ctl('installAddon', 'Choose extension folder', 0, 'ok'))}
 ${data.addons.items.map((e, i) => (e.profile === space.profile ? toolRow(e.name, e.sites.join(', '), toggle('toggleAddon', i, e.enabled) + btn('removeAddon', 'x', 'Remove extension', i)) : '')).join('') || '<div class="blank">No extensions in this profile.</div>'}
 ${data.windows ? toolRow('WebView2 extensions · Experimental', 'Select a parent directory of unpacked extensions. Restart Cove after a change.', ctl('nativeAddon', data.addons.native.includes(space.profile) ? 'Disable' : 'Choose folder')) : ''}
 <p>The portable loader has no extension APIs, toolbar popups, or background workers. Extensions may read and change the pages they match.</p>`;
}
function syncPanel() {
  return data.paired
    ? `<p>Publishing this device’s library every 15 seconds while Cove is open. Keep the pairing key private. It hides after 30 seconds or when you switch windows. You’ll need it after a restart.</p>
 ${group(ctl('syncNow', 'Refresh', 0, 'ok'), ctl('showKey', 'Show key'), ctl('disconnect', 'Disconnect'))}
 <div id="keyArea"></div><div id="peerList"></div>
 <p>Add a device’s links and Easels without removing local items. Changed Easels arrive as separate copies. Disconnecting leaves encrypted files in the folder.</p>`
    : `<p>Share links, folders, Favorites and Easels through a folder you already sync between devices. Cove encrypts a copy for each device. Cookies, extensions, Boosts and archived tabs stay local.</p>
 <label>Device name</label>${input('deviceName', 'e.g. Home laptop', '', 'maxlength=80')}
 <label>Pairing key</label>${input('deviceKey', 'Leave blank for a new shared folder', '', 'type="password"')}
 <p>Start with an empty folder. On another device, enter the same key and choose the synced copy of that folder. Keep the key somewhere safe. Cove only holds it while running.</p>
 ${group(ctl('pairDevices', 'Choose folder & sync', 0, 'ok'))}`;
}
function syncStatus(info) {
  peers = info;
  if (modal === 'workspace' && section === 'devices' && data.paired && !$('peerList')) openTools('devices');
  if (!$('peerList')) return;
  $('peerList').innerHTML =
    `<h3>${esc(info.name)} · Other devices</h3>` +
    (info.peers
      .map((p, i) =>
        toolRow(
          p.name,
          p.links + ' links · ' + p.boards + ' Easels · ' + new Date(p.time * 1000).toLocaleString(),
          ctl('mergePeer', 'Add to library', i),
        ),
      )
      .join('') || '<div class="blank">Waiting for another device to publish its library.</div>');
}
let keyTimeout;
function hidePairingKey() {
  clearTimeout(keyTimeout);
  $('keyArea')?.replaceChildren();
}
window.addEventListener('blur', hidePairingKey);
function showKey(key) {
  hidePairingKey();
  if (!$('keyArea')) return;
  $('keyArea').innerHTML = group(
    input('pairingKey', 'Private pairing key', key, 'readonly'),
    ctl('hideKey', 'Hide'),
  );
  $('pairingKey').select();
  keyTimeout = setTimeout(hidePairingKey, 30000);
}
function toolRefresh(page) {
  if (page === 'boards' && (modal === 'easel' || (draft?.id && !s.boards.some((b) => b.id === draft.id))))
    draft = null;
  if (!['workspace', 'easel', 'confirm'].includes(modal)) return;
  openTools(page);
}
function openTools(page = section) {
  section = page;
  const [, k, name] = toolSections.find(([a]) => a === page);
  const body = {
    traffic: routing,
    profiles: profilesPanel,
    boost: boostPanel,
    extensions: extensionPanel,
    devices: syncPanel,
    boards: boardPanel,
    activity: () => '<p>Reading local activity…</p>',
  }[section]();
  show(
    'workspace',
    `<nav><div class="brand">${icon('cove')}Cove</div>${toolSections.map(([a, g, title]) => opt(a, g, title, '', '', a === section ? 'on' : '')).join('')}<div class="navprofile">${icon('profile')}<span class="clip">${esc(identityName())}</span></div></nav><div id="toolMain"><div class="bar">${icon(k)}<h2 class="fill">${esc(name)}</h2>${btn('dismiss', 'x', 'Close')}</div><div id="toolBody">${body}</div></div>`,
    'workspace',
  );
  if (section === 'activity') send('showHistory');
  if (section === 'devices' && data.paired) send('syncNow');
}

const paper = ['#ffe390', '#b8dff7', '#fac2d1', '#b6e7c9', '#d6cefb', '#ffffff'];
const pen = ['#aa6400', '#1766a8', '#b33a6e', '#167240', '#6440be', '#262136'];
function boardPanel() {
  return `<p>Keep a local canvas of notes, links and sketches. Export a saved Easel as a standalone web page.</p>
 ${group(ctl('newBoard', '＋  New Easel', 0, 'ok'), draft ? ctl('resumeBoard', 'Resume draft') : '')}
 ${s.boards.map((b) => toolRow(b.title, b.cards.length + ' cards · ' + b.strokes.length + ' strokes', ctl('editBoard', 'Open', b.id) + btn('exportBoard', 'export', 'Export HTML', b.id) + btn('askDeleteBoard', 'x', 'Delete', b.id))).join('') || '<div class="blank">Start an Easel to collect ideas from your tabs.</div>'}`;
}
function editBoard(b) {
  draft = b;
  show(
    'easel',
    `<div class="bar drawingbar">${btn('boards', 'back', 'Easels')}${input('boardName', 'Title', b.title, 'maxlength=110')}${ctl('newCard', '＋ Note')}${tab ? ctl('pinCard', '＋ Tab') : ''}${btn('ink', 'edit', 'Draw on canvas')}${btn('undoInk', 'undo', 'Undo stroke')}<div id="colors">${pen.map((color, i) => `<button data-a="color" data-id="${i}" style="background:${color}" title="Ink and card color ${i + 1}"></button>`).join('')}</div>${ctl('saveBoard', 'Save', 0, 'ok right')}${btn('dismiss', 'x', 'Close')}</div>
 <div id="paper"><div id="canvas"><svg id="sketch" viewBox="0 0 2560 1900"></svg><div id="notes"></div></div></div>
 <small>Drag cards by their top edge. Draw with the pencil tool. Save to keep your changes after quitting.</small>`,
    'easel',
  );
  $('boardName').oninput = (e) => (draft.title = e.target.value);
  showColors();
  drawCards();
  inkLines();
  const svg = $('sketch');
  let stroke;
  const point = (e) => {
    const r = svg.getBoundingClientRect();
    return [
      Math.round(Math.min(2560, Math.max(0, e.clientX - r.left))),
      Math.round(Math.min(1900, Math.max(0, e.clientY - r.top))),
    ];
  };
  svg.onpointerdown = (e) => {
    if (!svg.classList.contains('drawing') || draft.strokes.length >= 500) return;
    svg.setPointerCapture(e.pointerId);
    stroke = { color: chosenInk, points: [point(e)] };
    draft.strokes.push(stroke);
    inkLines();
  };
  svg.onpointermove = (e) => {
    if (!stroke || stroke.points.length >= 2000) return;
    stroke.points.push(point(e));
    svg.lastElementChild.setAttribute('points', stroke.points.join(' '));
  };
  svg.onpointerup = svg.onpointercancel = () => (stroke = null);
}
function showColors() {
  [...$('colors').children].forEach((el, i) => el.classList.toggle('picked', i === chosenInk));
}
function inkLines() {
  $('sketch').innerHTML = draft.strokes
    .map(
      (line) =>
        `<polyline fill="none" stroke="${pen[line.color]}" stroke-width="3" stroke-linejoin="round" stroke-linecap="round" points="${line.points.join(' ')}"/>`,
    )
    .join('');
}
function drawCards() {
  $('notes').innerHTML = draft.cards
    .map(
      (c, i) => `<article style="left:${c.x}px;top:${c.y}px;background:${paper[c.color]}">
 <div class="bar handle">${btn('cycleCard', 'boost', 'Change color', i, 'small')}<span class="fill">•••</span>${btn('removeCard', 'x', 'Remove', i, 'small')}</div>
 <textarea maxlength="3500" rows=5 placeholder="Write a note">${esc(c.text)}</textarea>
 <div class="bar">${input('link' + i, 'https://…', c.url)}${btn('visitCard', 'forward', 'Visit link', i, 'small')}</div></article>`,
    )
    .join('');
  [...$('notes').children].forEach((el, i) => {
    const c = draft.cards[i],
      handle = el.querySelector('.handle');
    el.querySelector('textarea').oninput = (e) => (c.text = e.target.value);
    el.querySelector('input').oninput = (e) => (c.url = e.target.value.trim());
    let drag;
    handle.onpointerdown = (e) => {
      if (e.target.closest('button')) return;
      handle.setPointerCapture(e.pointerId);
      drag = [e.clientX - c.x, e.clientY - c.y];
      el.style.zIndex = 2;
    };
    handle.onpointermove = (e) => {
      if (!drag) return;
      c.x = Math.round(Math.min(2300, Math.max(0, e.clientX - drag[0])));
      c.y = Math.round(Math.min(1650, Math.max(0, e.clientY - drag[1])));
      el.style.left = c.x + 'px';
      el.style.top = c.y + 'px';
    };
    handle.onpointerup = handle.onpointercancel = () => {
      drag = null;
      el.style.zIndex = '';
    };
  });
}
function toolAction(a, id) {
  if (toolSections.some(([key]) => key === a)) {
    openTools(a);
    return true;
  }
  switch (a) {
    case 'tools':
      openTools();
      break;
    case 'peek':
    case 'private':
    case 'little':
      palette(a);
      break;
    case 'peekTab':
    case 'littleTab': {
      const t = byId(id || data.id);
      if (!t) break;
      dismiss();
      send('navigate', { text: t.url, mode: a === 'peekTab' ? 'peek' : 'little' });
      break;
    }
    case 'editRule':
      editRule(id);
      break;
    case 'addRule':
      editRule(-1);
      break;
    case 'saveRule': {
      const dest = $('targetSpace').value;
      send(a, {
        id: Math.max(0, ruleIndex),
        edit: ruleIndex >= 0,
        rule: {
          kind: $('matchType').value,
          pattern: $('matchType').value === 'any' ? '' : $('pattern').value,
          source: $('source').value,
          target: +dest ? 'space' : dest,
          space: +dest || 0,
          enabled: s.rules[ruleIndex]?.enabled ?? true,
        },
      });
      break;
    }
    case 'checkRoute':
      send(a, { text: $('testURL').value, source: $('testApp').value });
      break;
    case 'createIdentity':
      send(a, { text: $('newIdentity').value });
      break;
    case 'renameIdentity':
      send(a, { text: $('renameProfile').value });
      break;
    case 'saveBoost':
      send(a, {
        text: $('cssText').value,
        host: $('cssText').dataset.domain,
        profile: +$('cssText').dataset.profile,
      });
      break;
    case 'clearCss':
      $('cssText').value = '';
      break;
    case 'preset':
      $('cssText').value += ($('cssText').value ? '\n' : '') + presets[id][1];
      break;
    case 'hideElement': {
      const selector = $('hideSelector').value.trim();
      try {
        if (!selector || selector.includes('{') || selector.includes('}')) throw Error();
        document.querySelector(selector);
      } catch {
        toast('Enter a valid CSS selector');
        break;
      }
      $('cssText').value += '\n' + selector + ' {display:none !important}';
      $('hideSelector').value = '';
      break;
    }
    case 'pairDevices':
      send(a, { text: $('deviceName').value, key: $('deviceKey').value });
      $('deviceKey').value = '';
      break;
    case 'hideKey':
      hidePairingKey();
      break;
    case 'mergePeer':
      send(a, { text: peers.peers[id].id });
      break;
    case 'newBoard':
      editBoard({ id: 0, title: 'Untitled Easel', cards: [], strokes: [] });
      break;
    case 'editBoard':
      editBoard(JSON.parse(JSON.stringify(s.boards.find((b) => b.id === id))));
      break;
    case 'resumeBoard':
      editBoard(draft);
      break;
    case 'askDeleteBoard':
      show(
        'confirm',
        header('Delete this Easel?') +
          '<p>This removes the saved canvas from this device.</p>' +
          group(ctl('boards', 'Cancel'), ctl('removeBoard', 'Delete', id, 'ok')),
        'form',
      );
      break;
    case 'saveBoard': {
      if (!draft.title.trim()) {
        toast('Give your Easel a title');
        break;
      }
      try {
        for (const c of draft.cards) {
          if (!c.url) continue;
          let u = new URL(c.url);
          if (!['https:', 'http:'].includes(u.protocol) || u.username || u.password) throw Error();
          c.url = u.href;
        }
      } catch {
        toast('Use a full https:// or http:// address for each link.');
        break;
      }
      send(a, { id: draft.id, board: draft });
      break;
    }
    case 'ink':
      $('sketch').classList.toggle('drawing');
      document.querySelector('[data-a=ink]').classList.toggle('on');
      break;
    case 'undoInk':
      draft.strokes.pop();
      inkLines();
      break;
    case 'color':
      chosenInk = id;
      showColors();
      break;
    case 'cycleCard':
      draft.cards[id].color = (draft.cards[id].color + 1) % paper.length;
      drawCards();
      break;
    case 'newCard':
    case 'pinCard': {
      const n = draft.cards.length;
      if (n >= 150) {
        toast('This Easel has 150 cards.');
        break;
      }
      const width = Math.max(1, Math.floor(($('paper').clientWidth - 18) / 250));
      const x = Math.min(2300, Math.round($('paper').scrollLeft) + 20 + (n % width) * 250);
      const y = Math.min(1650, Math.round($('paper').scrollTop) + 20 + (Math.floor(n / width) % 5) * 215);
      draft.cards.push({
        text: a === 'pinCard' ? title(tab) : '',
        url: a === 'pinCard' ? (protectedTab(tab) ? new URL(tab.url).origin + '/' : tab.url) : '',
        x,
        y,
        color: chosenInk,
      });
      drawCards();
      $('notes').lastElementChild.querySelector('textarea').focus();
      break;
    }
    case 'visitCard': {
      const text = draft.cards[id].url;
      if (!text) break;
      dismiss();
      send('navigate', { text, mode: 'new' });
      break;
    }
    case 'removeCard':
      draft.cards.splice(id, 1);
      drawCards();
      break;
    case 'visitHistory': {
      const url = logItems.visits[id]?.url;
      if (url) {
        dismiss();
        send('navigate', { text: url, mode: 'new' });
      }
      break;
    }
    case 'toggleHistory':
    case 'clearHistory':
    case 'clearSiteData':
    case 'ruleUp':
    case 'ruleDown':
    case 'ruleToggle':
    case 'ruleRemove':
    case 'littleDefault':
    case 'changeIdentity':
    case 'toggleBoost':
    case 'deleteBoost':
    case 'installAddon':
    case 'nativeAddon':
    case 'toggleAddon':
    case 'removeAddon':
    case 'exportBoard':
    case 'removeBoard':
    case 'disconnect':
    case 'syncNow':
    case 'showKey':
      send(a, { id });
      break;
    default:
      return false;
  }
  return true;
}

let logItems;
function showActivity(log) {
  if (section !== 'activity' || modal !== 'workspace') return;
  logItems = log;
  const stamp = (t) => new Date(t * 1000).toLocaleString();
  $('toolBody').innerHTML =
    `${toolRow('Remember history on this device', 'All profiles · Up to 1,500 recent addresses', toggle('toggleHistory', 0, log.enabled))}
 ${group(ctl('private', 'Private window', 0, 'ok'), ctl('clearSiteData', 'Clear site data'), ctl('clearHistory', 'Clear activity'))}
 <p>Clearing activity removes this profile’s history and download list. Tabs, archives, files and backups remain. Private windows skip these lists and use temporary storage.</p>
 <h3>Downloads · This session</h3>${log.downloads.map(([, name, ok, time]) => toolRow(name, stamp(time), ok ? 'Saved' : 'Incomplete')).join('') || '<output>No downloads yet.</output>'}
 <h3>History · ${esc(identityName())}</h3>${input('logQ', 'Search titles and addresses')}<div id="hits"></div>`;
  $('logQ').oninput = () => {
    const q = $('logQ').value.trim().toLowerCase();
    $('hits').innerHTML =
      log.visits
        .map((v, i) =>
          (v.title + ' ' + v.url).toLowerCase().includes(q)
            ? opt('visitHistory', 'globe', v.title + ' · ' + v.url, i, stamp(v.time))
            : '',
        )
        .join('') || '<output>No matching pages.</output>';
  };
  $('logQ').oninput();
}
send('ready');
