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
