// Exercise bundled controls with a fake clock, DOM and clipboard. No webview or network.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { createContext, runInContext } from 'node:vm';

function fixture() {
  const listeners = new Map();
  const timers = new Map();
  const elements = new Map();
  const writes = [];
  let current, serial = 0;
  const element = (id) => {
    if (!elements.has(id)) elements.set(id, {
      hidden: false, innerHTML: '', select() {}, remove() {},
      replaceChildren() { this.innerHTML = ''; },
    });
    return elements.get(id);
  };
  const context = createContext({
    URL,
    Date: class extends Date { static now() { return 15000; } },
    setTimeout(fn, ms) { timers.set(++serial, { fn, ms }); return serial; },
    clearTimeout(id) { timers.delete(id); },
    ResizeObserver: class { observe() {} },
    window: {
      addEventListener(name, fn) { listeners.set(name, fn); },
      ipc: { postMessage() {} },
    },
    document: {
      addEventListener(name, fn) { listeners.set(name, fn); },
      getElementById: element,
      createElement: element,
      body: { append(node) { current = node; } },
      execCommand(op) { assert.equal(op, 'copy'); writes.push(current.value); return true; },
    },
  });
  const run = (source) => runInContext(source, context);
  for (const name of ['app.js', 'scene.js', 'tools.js']) {
    run(readFileSync(new URL('../ui/' + name, import.meta.url), 'utf8'));
  }
  run('s = {tabs: [], clock24: true}; data = {protected: []}');
  return { run, element, timers, listeners, writes };
}

test('the hidden start page schedules no clock work', () => {
  const { run, element, timers, listeners } = fixture();
  element('home').hidden = true;
  run('clock()');
  assert.equal(timers.size, 0);
  element('home').hidden = false;
  run('clock(); clock()');
  assert.deepEqual([...timers.values()].map(t => t.ms), [45020]);
  run('document.hidden = true');
  listeners.get('visibilitychange')();
  assert.equal(timers.size, 0);
});

test('a protected address stays out of tooltips, default titles and clipboard writes', () => {
  const { run, writes } = fixture();
  run("tab = {id: 1, title: 'Callback', url: 'https://example.org/?code=fixture'};" +
      "s.tabs = [tab, {id: 2, url: 'https://example.org/news'}]; data.protected = [1]");
  assert.equal(run('tooltipURL(tab)'), 'example.org');
  assert.equal(run('title(tab)'), 'example.org');
  run('copyURL(1)');
  assert.equal(writes.length, 0);
  run('copyURL(2)');
  assert.deepEqual(writes, ['https://example.org/news']);
});

test('pairing key is hidden after 30 seconds and on blur', () => {
  const { run, element, timers, listeners } = fixture();
  const area = element('keyArea');
  run("showKey('fixture')");
  assert.match(area.innerHTML, /fixture/);
  const [{ ms, fn }] = timers.values();
  assert.equal(ms, 30000);
  fn();
  assert.equal(area.innerHTML, '');
  run("showKey('fixture')");
  listeners.get('blur')();
  assert.equal(area.innerHTML, '');
  assert.equal(timers.size, 0);
});

test('the start canvas skips an unchanged size and scale', () => {
  const { run, element } = fixture();
  Object.assign(element('scene'), {
    clientWidth: 900, clientHeight: 600, dataset: { painted: '900/600/2' },
    getContext() { assert.fail('unexpected canvas redraw'); },
  });
  run('globalThis.devicePixelRatio = 2; paint()');
});

test('a hidden start page releases the bitmap and invalidates its cached size', () => {
  const { run, element } = fixture();
  const canvas = element('scene');
  Object.assign(canvas, {
    clientWidth: 0, clientHeight: 0, width: 1800, height: 1200,
    dataset: { painted: '900/600/2' },
  });
  run('globalThis.devicePixelRatio = 2; paint()');
  assert.equal(canvas.width * canvas.height, 0);
  assert.equal(canvas.dataset.painted, undefined);
});
