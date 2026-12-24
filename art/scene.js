// A seeded, layered landscape drawn entirely offline, at the window's resolution.
function paint() {
  const canvas = $('scene'),
    scale = Math.min(devicePixelRatio, 2);
  const width = canvas.clientWidth,
    height = canvas.clientHeight;
  if (!width || !height) {
    // Drop the backing store once the start page is hidden. A later reveal
    // must repaint even when the window has exactly the same dimensions.
    if (canvas.dataset.painted) {
      canvas.width = canvas.height = 0;
      delete canvas.dataset.painted;
    }
    return;
  }
  if (canvas.dataset.painted === [width, height, scale].join('/')) return;
  canvas.dataset.painted = [width, height, scale].join('/');
  canvas.width = width * scale;
  canvas.height = height * scale;
  const c = canvas.getContext('2d');
  c.scale(canvas.width / 1200, canvas.height / 900);
  const ratio = ((height / width) * 4) / 3;
  let seed = 23705;
  function rand() {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  }
  const grad = (a, b, colors) => {
    let g = c.createLinearGradient(0, a, 0, b);
    colors.forEach((v, i) => g.addColorStop(i / (colors.length - 1), v));
    return g;
  };
  function polygon(points, color) {
    c.beginPath();
    for (const [x, y] of points) c.lineTo(x, y);
    c.closePath();
    c.fillStyle = color;
    c.fill();
  }
  function ellipse(x, y, r, h, color) {
    c.beginPath();
    c.ellipse(x, y, r, h, 0, 0, Math.PI * 2);
    c.fillStyle = color;
    c.fill();
  }
  c.fillStyle = grad(0, 640, ['#9db6ef', '#c9c9f2', '#f3d2df', '#ffc6a3', '#ffdfa0']);
  c.fillRect(0, 0, 1200, 900);
  const sun = 875,
    sy = 487;
  let glow = c.createRadialGradient(sun, sy, 40, sun, sy, 370);
  glow.addColorStop(0, '#ffedabb5');
  glow.addColorStop(1, '#ffd6a100');
  c.fillStyle = glow;
  c.fillRect(0, 0, 1200, 700);
  ellipse(sun, sy, 58 * ratio, 58, '#fff6cc');
  function cloud(x, y, w, h) {
    let points = [[x, y]];
    for (let i = 0; i <= 70; i++) {
      let p = i / 70;
      points.push([
        x + w * p,
        y -
          h *
            (0.38 + 0.3 * Math.sin(p * 16) + 0.24 * Math.sin(p * 8) + 0.12 * rand()) *
            Math.sin(p * Math.PI),
      ]);
    }
    polygon(points, grad(y - h, y + 1, ['#fffaf2b0', '#fff5eb38']));
    for (let i = 0; i < 8; i++)
      ellipse(x + rand() * w, y + rand() * 9, rand() * w * 0.3, rand() * 1.8, '#fffaf332');
  }
  cloud(-25, 180, 360, 28);
  cloud(924, 145, 400, 38);
  cloud(-50, 352, 314, 31);
  cloud(83, 402, 315, 16);
  cloud(948, 375, 310, 26);
  cloud(700, 468, 270, 11);
  const lake = 619;
  function ridge(pts, jitter) {
    const out = [];
    function subdivide(a, b, d) {
      if (b[0] - a[0] < 3) {
        out.push(a);
        return;
      }
      let m = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + (rand() - 0.5) * d];
      subdivide(a, m, d * 0.61);
      subdivide(m, b, d * 0.61);
    }
    for (let i = 1; i < pts.length; i++) subdivide(pts[i - 1], pts[i], jitter);
    return [...out, pts.at(-1)];
  }
  function range(pts, colors, j = 20, base = lake) {
    const line = ridge(pts, j);
    polygon(
      [...line, [line.at(-1)[0], base], [line[0][0], base]],
      grad(Math.min(...pts.map((p) => p[1])), base, colors),
    );
    return line;
  }
  range(
    [
      [0, 455],
      [140, 505],
      [300, 470],
      [380, 514],
      [490, 485],
      [635, 549],
      [740, 497],
      [825, 545],
      [870, 540],
      [970, 484],
      [1010, 500],
      [1200, 411],
    ],
    ['#d693a6', '#ffd0af'],
    23,
  );
  const mountain = range(
    [
      [0, 458],
      [94, 490],
      [190, 441],
      [256, 469],
      [325, 523],
      [373, 517],
      [528, 564],
      [595, 543],
      [724, 585],
      [801, 556],
      [850, 570],
      [977, 540],
      [1100, 484],
      [1200, 473],
    ],
    ['#ac84ab', '#e7a6ae'],
    21,
  );
  for (const [x, y] of mountain)
    if (rand() < 0.12)
      polygon(
        [
          [x, y],
          [x + 10, y + 5],
          [x - 58, y + 47],
        ],
        '#ffe9b51a',
      );
  range(
    [
      [0, 482],
      [90, 507],
      [191, 490],
      [346, 565],
      [421, 560],
      [575, 598],
      [720, 607],
      [786, 585],
      [853, 596],
      [992, 551],
      [1200, 481],
    ],
    ['#846ea0', '#c48fab'],
    18,
  );
  c.fillStyle = grad(lake, 900, ['#f1b6b6', '#9799d1', '#515e9d', '#2b4376']);
  c.fillRect(0, lake, 1200, 300);
  for (let i = 0; i < 2700; i++) {
    const x = rand() * 1200,
      y = lake + rand() * 280;
    ellipse(x, y, rand() ** 2 * 65 + 3, rand() * 0.9 + 0.2, ['#ffc9ad35', '#e7dcfe27', '#55589c21'][i % 3]);
  }
  for (let i = 0; i < 600; i++) {
    let y = rand() * 218;
    let x = sun + (rand() + rand() - 1) * (95 + y * 0.64);
    ellipse(
      x,
      y + lake,
      rand() * 36 + 3,
      0.1 + rand() * 1.4,
      'rgba(255,220,163,' + 0.28 * (1 - y / 240) + ')',
    );
  }
  function pine(x, y, h, col) {
    let w = h * (0.12 + rand() * 0.09);
    c.fillStyle = col;
    c.fillRect(x - h * 0.011, y - h, h * 0.022, h);
    for (let n = 1; n < 10; n++) {
      const f = n / 10,
        top = y - h + h * f * 0.74,
        wide = w * f;
      polygon(
        [
          [x, top - h * 0.16],
          [x + wide * 0.6, top],
          [x + wide * (rand() * 0.4 + 0.6), top + h * 0.08],
          [x + wide * 0.38, top + h * 0.06],
          [x, top + h * 0.1],
          [x - wide, top + h * 0.07],
          [x - wide * 0.6, top],
        ],
        col,
      );
    }
  }
  function wood(pts, col, high, j = 12) {
    const line = ridge(pts, j),
      base = pts.at(-1)[1];
    polygon([...line, [pts[0][0], base]], col);
    for (const [x, y] of line) {
      let h = high * (0.25 + 0.75 * rand()) * Math.min(1, (base - y) / 30);
      if (h > 3) pine(x, y + 2, h, col);
    }
    if (base < 830) {
      c.save();
      c.translate(0, base * 1.52);
      c.scale(1, -0.52);
      c.globalAlpha = 0.26;
      polygon([...line, [pts[0][0], base]], col);
      c.restore();
    }
  }
  wood(
    [
      [0, 513],
      [125, 543],
      [250, 563],
      [360, 603],
      [485, 600],
      [566, 627],
    ],
    '#746599',
    14,
  );
  wood(
    [
      [648, 627],
      [743, 612],
      [819, 615],
      [932, 574],
      [983, 585],
      [1100, 529],
      [1200, 515],
      [1202, 627],
    ],
    '#7f6b9f',
    12,
  );
  wood(
    [
      [0, 523],
      [90, 540],
      [224, 611],
      [285, 613],
      [400, 649],
    ],
    '#4f568d',
    25,
  );
  wood(
    [
      [848, 654],
      [950, 638],
      [1034, 598],
      [1130, 577],
      [1200, 535],
      [1203, 654],
    ],
    '#525182',
    27,
  );
  wood(
    [
      [0, 590],
      [65, 595],
      [161, 642],
      [243, 672],
      [316, 688],
    ],
    '#354374',
    43,
  );
  wood(
    [
      [947, 708],
      [1015, 676],
      [1100, 673],
      [1200, 623],
      [1203, 708],
    ],
    '#33396e',
    53,
  );
  for (let i = 0; i < 340; i++)
    ellipse(rand() * 1200, lake + rand() * 254, rand() * 19, rand() * 0.8 + 0.3, '#fff4e447');
  // A small sloop in the light.
  polygon(
    [
      [724, 710],
      [742, 709],
      [741, 677],
    ],
    '#ffefd4',
  );
  polygon(
    [
      [745, 682],
      [746, 709],
      [755, 709],
    ],
    '#ffd5b0',
  );
  polygon(
    [
      [721, 712],
      [758, 711],
      [752, 716],
      [728, 716],
    ],
    '#373556',
  );
  for (let i = 0; i < 15; i++) ellipse(740 + rand() * 8, 718 + rand() * 19, rand() * 12, 0.9, '#ffdfcc77');
  for (const [x, y, s] of [
    [196, 342, 8],
    [222, 327, 10],
    [249, 345, 6],
    [181, 363, 5],
    [974, 407, 6],
    [953, 414, 4],
  ]) {
    c.beginPath();
    c.moveTo(x - s, y);
    c.quadraticCurveTo(x - s * 0.5, y - s * 0.08, x, y + s * 0.55);
    c.quadraticCurveTo(x + s * 0.25, y, x + s, y - s * 0.25);
    c.strokeStyle = '#655678';
    c.lineWidth = 1.7;
    c.stroke();
  }
  wood(
    [
      [-2, 700],
      [87, 738],
      [201, 773],
      [340, 850],
      [521, 885],
      [730, 908],
    ],
    '#222e57',
    93,
  );
  wood(
    [
      [420, 925],
      [630, 893],
      [763, 855],
      [902, 845],
      [1085, 788],
      [1200, 747],
      [1204, 925],
    ],
    '#20294f',
    71,
  );
  wood(
    [
      [-3, 778],
      [95, 815],
      [368, 907],
    ],
    '#161f40',
    154,
  );
  wood(
    [
      [800, 911],
      [1057, 856],
      [1121, 802],
      [1200, 822],
      [1204, 911],
    ],
    '#141e3c',
    162,
  );
  // Fine dither keeps large sky gradients soft on low-bit-depth displays.
  const grain = document.createElement('canvas');
  grain.width = grain.height = 160;
  const g = grain.getContext('2d'),
    d = g.createImageData(160, 160);
  for (let i = 0; i < d.data.length; i += 4) {
    d.data[i] = d.data[i + 1] = d.data[i + 2] = rand() < 0.5 ? 0 : 255;
    d.data[i + 3] = rand() * 11;
  }
  g.putImageData(d, 0, 0);
  c.fillStyle = c.createPattern(grain, 'repeat');
  c.fillRect(0, 0, 1200, 900);
}
