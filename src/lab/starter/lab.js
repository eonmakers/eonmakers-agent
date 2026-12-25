// One spark: how many trees does it take before one lightning strike burns the whole forest?
// 1 play (touch a tree)  2 wonder (grow more trees)  3 master (do it with fewer)  4 bet, then see the graph
// 5 puzzle (save the cabin with the fewest cuts)  6 free play.   ?lang=  ?act=1..6 opens an act directly.
const WORDS = {
  en: {
    title: 'One spark', hook: 'How far can one spark go?', strike: "You're the lightning. Touch a tree.",
    small: 'It ran out of trees. Grow some more!', trees: 'Trees', burned: '{n}% burned', huge: 'Whoa. Nearly everything!',
    fewer: 'Now burn more than half with as few trees as you can.', best: 'Best: {n}% trees', tooSmall: 'It died out. Same forest, different tree?',
    bet: 'Place your bet. 200 forests, 200 strikes. What will the graph look like?', betLine: 'Steady', betCurve: 'Speeding up', betCliff: 'A cliff',
    right: 'You called it! A few more trees, and a small fire becomes a giant one.', wrong: "It's a cliff! A few more trees, and a small fire becomes a giant one.",
    axisX: 'trees', axisY: 'burned', next: 'Save the cabin', puzzle: 'Save the cabin! Cut as few trees as you can.', letGo: 'Let it strike', undo: 'Undo',
    cuts: 'Cut: {n}', saved: 'Saved! You cut {n}. It can be done with {m}.', perfect: 'Perfect. Nobody could do it with fewer!',
    lost: "It got through. Everyone's safe. Look for the narrow spot.", retry: 'Try again', harder: 'Next forest', free: "It's all yours. Try the wind.", freeBtn: 'Free play', wind: 'Wind', regrow: 'New forest',
    sound: 'Sound', about: 'About this lab', close: 'Back to the forest',
    aboutText: 'Trees stand on a grid. Fire moves only to a tree directly above, below, left or right. The brown ground shows which trees touch.\nMathematicians call this percolation. On an endless grid the jump comes when 59.27% of the squares hold a tree. A small forest like this one is less exact.\nReal bushfires also depend on wind, slope, heat and how dry the leaves are, and embers can fly far ahead of the flames.\nThe opening film was made with AI.',
  },
  'zh-Hans': {
    title: '一点火星', hook: '一点火星能烧多远？', strike: '你就是闪电。点一棵树。', small: '没有树可烧了。多种一些！', trees: '树木', burned: '烧掉 {n}%', huge: '哇，几乎全烧光了！',
    fewer: '现在用尽量少的树，烧掉一半以上。', best: '最佳：{n}% 树木', tooSmall: '火灭了。同一片森林，换一棵树试试？', bet: '来猜一猜：我们烧 200 片森林，图会是什么样？', betLine: '稳步上升', betCurve: '越来越快', betCliff: '像悬崖',
    right: '猜对了！只多几棵树，小火就变成大火。', wrong: '是悬崖！只多几棵树，小火就变成大火。', axisX: '树木', axisY: '烧掉', next: '保护小屋', puzzle: '保护小屋！砍的树越少越好。', letGo: '闪电来吧', undo: '撤销',
    cuts: '已砍：{n}', saved: '保住了！你砍了 {n} 棵，最少只要 {m} 棵。', perfect: '完美！没有人能砍得更少！', lost: '火烧过来了。大家都安全。找找最窄的地方。', retry: '再试一次', harder: '下一片森林', free: '随便玩吧。试试风。', freeBtn: '自由玩', wind: '风', regrow: '新的森林',
    sound: '声音', about: '关于这个实验', close: '回到森林', aboutText: '树长在格子里。火只会烧到正上、正下、正左、正右的树。棕色地面表示哪些树相连。\n数学家把这叫做“渗流”。在无限大的格子上，当 59.27% 的格子有树时会突然跃变。这样的小森林没有那么精确。\n真实的山火还取决于风、坡度、温度和树叶有多干，火星也会飞到火焰前面很远的地方。\n开场短片由 AI 制作。',
  },
};
const { tone, noise } = Lab;
const voices = Object.fromEntries(['strike', 'small', 'huge', 'fewer', 'bet', 'right', 'wrong', 'puzzle', 'perfect', 'lost', 'free'].map((k) => ['say-' + k, { file: `say-${k}.mp3` }]));
const lab = Lab({ words: WORDS, sounds: {
  ...voices, music: { file: 'music.mp3', gain: 0.3 }, birds: { file: 'birds.mp3', gain: 0.35 }, fire: { file: 'fire.mp3', gain: 0.8 },
  thunder: { file: 'thunder.mp3', gain: 0.9, make: noise(140, 1.6, 0.4) }, ignite: { file: 'ignite.mp3', gain: 0.35, make: noise(900, 0.35) },
  chop: { file: 'chop.mp3', gain: 0.8, make: noise(420, 0.12, 2) }, win: { file: 'win.mp3', gain: 0.8, make: tone(520, 0.6, 'triangle', 2) },
  tick: { gain: 0.35, make: tone(330, 0.06) }, plop: { gain: 0.5, make: tone(180, 0.1, 'sine', 1.9) }, low: { gain: 0.6, make: tone(220, 0.5, 'triangle', 0.5) },
} });
const { t, say, show, button, slider, play, loop, calm } = lab;

// ── the world ──
const CELL = 24, canvas = lab.el('canvas'), g = canvas.getContext('2d'), ground = document.createElement('canvas'), glow = document.createElement('canvas');
const art = new Image();
art.src = 'sprites.png';
const SPRITE = { frame: 34, size: [[25, 27], [17, 34], [21, 29], [34, 25]] }; // tree, tall tree, burnt tree, cabin
canvas.setAttribute('role', 'img');
canvas.setAttribute('aria-label', t('title'));
lab.stage.append(canvas);
let cols = 1, rows = 1, scale = 1, f = null, seed = Number(lab.query.get('seed')) || (Math.random() * 1e9) | 0;
let clearing = null, density = 0.42, state = [], born = [], lit = [], sparks = [], bolt = null, dusk = 0, hint = -1, cursor = -1;
let fire = null, home = [], target = -1, cutList = [], wind = false, act = 0, speed = 1, clock = 0;

function fit() {
  const dpr = devicePixelRatio || 1, W = innerWidth * dpr, H = innerHeight * dpr;
  scale = Math.max(1, Math.round(Math.sqrt((W * H) / 430) / CELL));
  cols = Math.ceil(W / (CELL * scale));
  rows = Math.ceil(H / (CELL * scale));
  canvas.width = ground.width = cols * CELL;
  canvas.height = ground.height = rows * CELL;
  canvas.style.width = (cols * CELL * scale) / dpr + 'px';
  canvas.style.height = (rows * CELL * scale) / dpr + 'px';
  // no trees under the guide's line, the buttons or the corner icons
  const unit = (CELL * scale) / dpr, edge = innerHeight < 460 ? 52 : 74, head = innerWidth < 520 ? 104 : edge;
  clearing = (i) => { const x = (i % cols) * unit, y = Math.floor(i / cols) * unit; return y + unit * 0.4 < head || y + unit > innerHeight - edge - 8 || (x + unit > innerWidth - 64 && y < 124); };
  glow.width = cols;
  glow.height = rows;
  if (act === 5) startPuzzle(); else grow(density, true);
}
/** state: 0 empty, 1 tree, 2 burning, 3 burnt, 4 stump */
function setForest(next) {
  f = next;
  state = Uint8Array.from(f.tree);
  born = new Float32Array(state.length).fill(-9);
  lit = new Float32Array(state.length);
  fire = null;
  sparks = [];
  paintGround();
}
function grow(p, fresh) {
  density = p;
  if (fresh) { setForest(Fire.forest(cols, rows, p, seed, clearing)); return; }
  const before = fire || state.some((s) => s > 1) ? null : Uint8Array.from(f.tree);
  Fire.plant(f, p);
  fire = null;
  f.tree.forEach((tree, i) => { if (tree && !before?.[i]) born[i] = clock + (before ? Math.random() * 0.1 : 0); state[i] = tree; });
  paintGround();
}
function paintGround() {
  const c = ground.getContext('2d'), r = Fire.random(7);
  c.fillStyle = '#b8a25a';
  c.fillRect(0, 0, ground.width, ground.height);
  for (let i = 0; i < cols * rows * 7; i++) {
    c.fillStyle = ['#c9b56b', '#a9934d', '#9aa155', '#d4c37c'][Math.floor(r() * 4)];
    const x = Math.floor(r() * ground.width), y = Math.floor(r() * ground.height);
    c.fillRect(x, y, r() < 0.5 ? 2 : 1, 1);
    if (r() < 0.2) c.fillRect(x + 1, y - 1, 1, 3);
  }
  // fallen leaves join every pair of trees that fire can cross between
  const leaf = (x, y, w, h) => { for (let k = 0; k < (w * h) / 3; k++) { c.fillStyle = ['#8a5a33', '#74472a', '#9c6b3c'][Math.floor(r() * 3)]; c.fillRect(Math.floor(x + r() * w), Math.floor(y + r() * h), 2, 1); } };
  for (let i = 0; i < f.tree.length; i++) {
    if (!f.tree[i]) continue;
    const x = (i % cols) * CELL, y = Math.floor(i / cols) * CELL;
    leaf(x + 4, y + 12, 16, 11);
    if (i % cols < cols - 1 && f.tree[i + 1]) leaf(x + 18, y + 14, 12, 7);
    if (f.tree[i + cols]) leaf(x + 8, y + 20, 8, 16);
  }
}
const sprite = (k, i, pop = 1, size = 1) => {
  const [w, h] = SPRITE.size[k], s = SPRITE.frame, x = ((i % cols) + 0.5) * CELL, y = (Math.floor(i / cols) + 1) * CELL - 1;
  g.drawImage(art, k * s + ((s - w) >> 1), s - h, w, h, Math.round(x - (w * size * (2 - pop)) / 2), Math.round(y - h * size * pop), Math.round(w * size * (2 - pop)), Math.round(h * size * pop));
};
/** A soft round light on the ground around square i. */
function light(i, reach, rgb, level) {
  const x = ((i % cols) + 0.5) * CELL, y = (Math.floor(i / cols) + 0.4) * CELL, r = reach * CELL, c = g.createRadialGradient(x, y, 2, x, y, r);
  c.addColorStop(0, `rgb(${rgb} / ${level})`);
  c.addColorStop(1, `rgb(${rgb} / 0)`);
  g.globalCompositeOperation = 'overlay';
  g.fillStyle = c;
  g.fillRect(x - r, y - r, 2 * r, 2 * r);
  g.globalCompositeOperation = 'source-over';
}
function draw(dt, now) {
  clock = now;
  step(dt * speed);
  const burning = state.reduce((n, s) => n + (s === 2), 0);
  dusk += ((fire ? Math.min(1, 0.25 + burning / 60) : act === 5 ? 0.3 : 0) - dusk) * Math.min(1, dt * 2);
  loop('fire', Math.min(1, burning / 25));
  g.imageSmoothingEnabled = false;
  g.drawImage(ground, 0, 0);
  const flames = [];
  for (let i = 0; i < state.length; i++) {
    const s = state[i], age = now - born[i], kind = f.luck[i] * 977 % 1 < 0.35 ? 1 : 0;
    if (i === home[0]) { if (home.burnt) g.filter = 'brightness(.25)'; sprite(3, i, 1, 1.5); g.filter = 'none'; continue; }
    if (s === 1) sprite(kind, i, calm || age > 0.4 ? 1 : age < 0 ? 0.1 : 1 + Math.sin(age * 16) * 0.35 * (1 - age / 0.4) - (age < 0.06 ? 0.5 : 0));
    else if (s === 2) { sprite(now - lit[i] > 0.45 / speed ? 2 : kind, i); flames.push(i); }
    else if (s === 3) sprite(2, i);
    else if (s === 4) { const x = (i % cols) * CELL, y = Math.floor(i / cols) * CELL; g.fillStyle = '#4a2f1c'; g.fillRect(x + 8, y + 16, 8, 6); g.fillStyle = '#e2b878'; g.fillRect(x + 8, y + 14, 8, 4); }
  }
  g.fillStyle = `rgb(20 16 52 / ${dusk * 0.5})`;
  g.fillRect(0, 0, canvas.width, canvas.height);
  if (flames.length || bolt) {
    const c = glow.getContext('2d');
    c.clearRect(0, 0, cols, rows);
    c.fillStyle = 'rgb(255 120 40 / .38)';
    for (const i of flames) c.fillRect(i % cols, Math.floor(i / cols), 1, 1);
    g.globalCompositeOperation = 'lighter';
    g.imageSmoothingEnabled = true;
    g.drawImage(glow, -CELL, -CELL, canvas.width + 2 * CELL, canvas.height + 2 * CELL);
    g.globalCompositeOperation = 'source-over';
  }
  for (const i of flames) {
    const x = (i % cols) * CELL, y = (Math.floor(i / cols) + 1) * CELL;
    // three tongues of fire, each a stack of narrowing blocks that leans with the wind
    for (let k = 0; k < 3; k++) {
      const beat = now * (calm ? 1.5 : 5 + k) + i * 1.7 + k * 2.1, tall = (k === 1 ? 24 : 15) + 5 * Math.sin(beat), lean = (wind ? 5 : 0) + 3 * Math.sin(beat * 0.7);
      for (const [colour, part, wide] of [['#d93a18', 1, 11], ['#ff8a1f', 0.7, 8], ['#ffe27a', 0.4, 4]])
        for (let up = 0; up < tall * part; up += 3) { const w = wide * (1 - up / (tall * part)) + 1; g.fillStyle = colour; g.fillRect(Math.round(x + 5 + k * 7 + (lean * up) / tall - w / 2), Math.round(y - 5 - up), Math.ceil(w), 3); }
    }
    if (Math.random() < dt * 5 && sparks.length < 500) sparks.push({ x: x + 12, y: y - 18, vx: (Math.random() - 0.5) * 12 + (wind ? 30 : 5), vy: -24 - Math.random() * 30, life: 1.4, smoke: Math.random() < 0.55 });
  }
  sparks = sparks.filter((p) => (p.life -= dt) > 0);
  for (const p of sparks) {
    p.x += p.vx * dt;
    p.y += p.vy * dt;
    g.fillStyle = p.smoke ? `rgb(60 52 60 / ${Math.min(0.5, p.life * 0.4)})` : p.chip ? '#e2b878' : p.gold ? '#ffd75e' : `rgb(255 ${120 + p.life * 90} 50)`;
    g.fillRect(Math.round(p.x), Math.round(p.y), p.smoke ? 4 : 2, p.smoke ? 4 : 2);
    if (p.fall) p.vy += 160 * dt;
  }
  if (home.length && !home.burnt) light(home[0], 2.6, '255 205 110', 0.5);
  // where the next strike lands, or which tree to touch first
  const mark = act === 5 ? (lab.dock.contains(cutsCard) ? target : -1) : hint;
  if (mark >= 0 && !fire) {
    const x = ((mark % cols) + 0.5) * CELL, y = Math.floor(mark / cols) * CELL - 14 + (calm ? 0 : Math.round(Math.sin(now * 4) * 3));
    light(mark, 2.2, '255 240 150', 0.45 + (calm ? 0 : 0.2 * Math.sin(now * 4)));
    if (act === 5) for (const [dx, dy, w, h] of [[-17, -24, 34, 11], [-11, -31, 20, 8], [-4, -35, 13, 5]]) { g.fillStyle = '#3d4358'; g.fillRect(x + dx, y + dy, w, h); g.fillStyle = '#6a7290'; g.fillRect(x + dx + 2, y + dy, w - 6, 3); }
    for (const [colour, o] of [['#2b2118', 1], ['#ffd75e', 0]]) { g.fillStyle = colour; for (const [dx, dy, w, h] of [[0, -14, 6, 5], [-3, -9, 7, 4], [-1, -5, 7, 3], [-1, -2, 4, 4], [-2, 2, 3, 4]]) g.fillRect(x + dx - o, y + dy - o, w + 2 * o, h + 2 * o); }
  }
  if (cursor >= 0) { g.strokeStyle = '#58b7ff'; g.lineWidth = 2; g.strokeRect((cursor % cols) * CELL + 1, Math.floor(cursor / cols) * CELL + 1, CELL - 2, CELL - 2); }
  if (bolt && (bolt.life -= dt) > 0) {
    g.fillStyle = `rgb(200 220 255 / ${bolt.life * 0.5})`; // one soft light, never a flicker
    g.fillRect(0, 0, canvas.width, canvas.height);
    g.fillStyle = '#fffbe0';
    bolt.points.forEach(([x, y], k) => { const [a] = bolt.points[k + 1] ?? [x]; g.fillRect(Math.min(x, a), y, Math.abs(a - x) + 3, 6); });
  } else bolt = null;
}

// ── fire ──
function strike(i) {
  if (fire || !f.tree[i] || state[i] !== 1) return;
  hint = -1;
  const points = [], x = ((i % cols) + 0.5) * CELL, y = Math.floor(i / cols) * CELL;
  for (let py = y, px = x; py > -6; py -= 6) { points.push([Math.round(px), py]); px += (Math.random() - 0.5) * 14; }
  bolt = { points, life: 0.35 };
  play('thunder');
  lab.shake();
  navigator.vibrate?.(60);
  for (let k = 0; k < 30; k++) sparks.push({ x, y: y + 8, vx: (Math.random() - 0.5) * 120, vy: -Math.random() * 110, life: 0.9, fall: true });
  fire = { steps: Fire.burn(f, i, wind), at: 0, wait: 0.25, lost: 0, done: false };
  count.hidden = act < 2 && !dotCount;
}
function step(dt) {
  if (!fire || fire.done) return;
  if ((fire.wait -= dt) > 0) return;
  const now = fire.steps[fire.at];
  if (fire.at >= 5) for (const i of fire.steps[fire.at - 5] ?? []) state[i] = 3;
  if (now) {
    for (const i of now) { state[i] = 2; lit[i] = clock; fire.lost++; }
    if (fire.at % 2 === 0) play('ignite', { gain: Math.min(1, 0.3 + now.length / 14), rate: 0.85 + Math.random() * 0.4 });
    showCount(Math.max(1, Math.round((fire.lost / Fire.count(f)) * 100)));
  }
  fire.at++;
  fire.wait += 0.11;
  if (fire.at >= fire.steps.length + 5) { fire.done = true; const share = fire.lost / Fire.count(f); fire = null; burnt(share); }
}

// ── the visit ──
const count = lab.el('output', 'card count'), trees = slider('trees', 20, 90, 42, (v) => { play('tick', { rate: 0.6 + v / 60 }); count.hidden = true; grow(v / 100); });
const graph = lab.el('div', 'card graph');
let tries = 0, best = 100, dotCount = 0, level = 1, kick = 0;
const showCount = (n) => { count.textContent = t('burned', { n }); show(count); count.classList.remove('pop'); };
const clear = () => { for (const n of [...lab.dock.children]) n.remove(); };

function burnt(share) {
  const p = Math.round(density * 100);
  if (act === 5) return judge();
  addDot(p, share * 100);
  if (act === 1) { act = 2; say('small'); show(trees); }
  else if (act === 2) { if (share > 0.8) { act = 3; tries = 0; say('huge'); setTimeout(() => act === 3 && say('fewer'), 2600); } else say('tooSmall'); }
  else if (act === 3) {
    tries++;
    if (share > 0.5 && p < best) { best = p; play('win'); lab.pop(count); score.textContent = t('best', { n: best }); show(score); }
    else if (share <= 0.5) say('tooSmall');
    if (tries >= 4 || best <= 62) setTimeout(() => act === 3 && !fire && startBet(), 1400);
  }
}
const score = lab.el('output', 'card count');

// The graph starts as the visitor's own tries, then 200 forests pour in.
const X = (p) => 34 + (p - 20) * 3, Y = (s) => 132 - s * 1.2;
graph.innerHTML = `<svg viewBox="0 0 256 160" width="256" height="160" role="img"><path d="M34 8V132H246" fill="none" stroke="#4a3524" stroke-width="3"/><g></g>
<text x="244" y="152" text-anchor="end">${t('axisX')} →</text><text x="-8" y="14" transform="rotate(-90)" text-anchor="end">${t('axisY')} →</text></svg>`;
graph.querySelectorAll('text').forEach((n) => n.setAttribute('style', 'font:700 13px inherit;fill:#4a3524'));
const dots = graph.querySelector('g');
function addDot(p, s, own = true) {
  dotCount++;
  const c = document.createElementNS('http://www.w3.org/2000/svg', 'circle');
  for (const [k, v] of Object.entries({ cx: X(p), cy: Y(s), r: own ? 5 : 2.6, fill: own ? '#ff7a1a' : '#2f7d4f', stroke: own ? '#4a3524' : 'none', 'stroke-width': 2 })) c.setAttribute(k, v);
  own ? dots.append(c) : dots.prepend(c);
}
function startBet() {
  act = 4;
  clear();
  count.hidden = true;
  say('bet');
  const shapes = { betLine: 'M8 52L72 8', betCurve: 'M8 52Q54 50 72 8', betCliff: 'M8 52L38 49Q46 47 48 28T58 9L72 8' };
  for (const [key, d] of Object.entries(shapes)) {
    const b = button(key, () => reveal(key === 'betCliff'), 'bet');
    b.insertAdjacentHTML('afterbegin', `<svg viewBox="0 0 80 60" style="width:clamp(64px,19vw,96px);height:auto;display:block;margin:auto" aria-hidden="true"><path d="M6 4V55H76" stroke="#4a3524" stroke-width="3" fill="none"/><path d="${d}" stroke="#e2401b" stroke-width="5" fill="none" stroke-linecap="round"/></svg>`);
    show(b);
  }
}
async function reveal(right) {
  clear();
  show(graph);
  // Left to right, so the suspense builds, while the forest behind slowly thickens. (Random order made it flicker.)
  for (let k = 0; k < 200; k++) {
    const p = 20 + k * 0.35, s = Fire.trial(40, 22, p / 100, seed + k * 31) * 100;
    addDot(p, s, false);
    if (k % 4 === 0) { play('tick', { rate: 0.7 + s / 60, gain: 0.7 }); grow(p / 100); await new Promise((r) => setTimeout(r, speed > 1 ? 1 : 70)); }
  }
  play('win');
  say(right ? 'right' : 'wrong');
  show(button('next', () => { level = 1; startPuzzle(); }, 'main'));
}

function startPuzzle() {
  act = 5;
  clear();
  count.hidden = true;
  home = [Math.floor(rows * 0.55) * cols + Math.floor(cols * 0.5)];
  let made = null;
  for (let c = Math.min(level, 3); !made && c > 0; c--) made = Fire.puzzle(cols, rows, c, seed + level * 101, home, clearing);
  setForest(made.f);
  target = made.start;
  home.par = Fire.fewestCuts(made.f, target, home);
  home.burnt = false;
  cutList = [];
  say('puzzle');
  show(cutsCard).textContent = t('cuts', { n: 0 });
  show(button('undo', () => { const i = cutList.pop(); if (i === undefined) return; f.tree[i] = state[i] = 1; born[i] = clock; paintGround(); cutsCard.textContent = t('cuts', { n: cutList.length }); }));
  show(button('letGo', () => { if (fire) return; clear(); strike(target); }, 'main'));
}
const cutsCard = lab.el('output', 'card count');
function chop(i) {
  if (fire || state[i] !== 1 || i === target || home.includes(i)) return;
  f.tree[i] = 0;
  state[i] = 4;
  cutList.push(i);
  play('chop', { rate: 0.9 + Math.random() * 0.25 });
  for (let k = 0; k < 8; k++) sparks.push({ x: ((i % cols) + 0.5) * CELL, y: (Math.floor(i / cols) + 0.6) * CELL, vx: (Math.random() - 0.5) * 90, vy: -40 - Math.random() * 50, life: 0.5, fall: true, chip: true });
  paintGround();
  cutsCard.textContent = t('cuts', { n: cutList.length });
  lab.pop(cutsCard);
}
function judge() {
  clear();
  count.hidden = true;
  const lost = home.some((h) => Fire.near(f, h).some((i) => state[i] === 3));
  if (lost) {
    home.burnt = true;
    play('low');
    say('lost');
    show(button('retry', startPuzzle, 'main'));
  } else {
    const perfect = cutList.length <= home.par;
    play('win');
    for (let k = 0; k < 90; k++) sparks.push({ x: ((home[0] % cols) + 0.5) * CELL, y: Math.floor(home[0] / cols) * CELL, vx: (Math.random() - 0.5) * 190, vy: -60 - Math.random() * 150, life: 1.4, fall: true, gold: true });
    say(perfect ? 'perfect' : 'saved', { n: cutList.length, m: home.par });
    if (!perfect) show(button('retry', startPuzzle));
    show(button('harder', () => { level++; startPuzzle(); }, 'main'));
    lab.done = true;
  }
  show(button('freeBtn', startFree));
}
function startFree() {
  act = 6;
  clear();
  home = [];
  target = -1;
  say('free');
  grow(density, true);
  show(trees);
  const w = button('wind', () => { wind = !wind; w.setAttribute('aria-pressed', wind); w.classList.toggle('main', wind); play('plop'); });
  w.setAttribute('aria-pressed', wind);
  show(w);
  show(button('regrow', () => { seed = (seed * 16807 + 11) % 2147483647; grow(density, true); play('plop'); count.hidden = true; }));
  show(button('next', startPuzzle));
}

// ── hands: touch, mouse or keys ──
const cellAt = (e) => { const r = canvas.getBoundingClientRect(); return [((e.clientX - r.left) / r.width) * cols, ((e.clientY - r.top) / r.height) * rows]; };
function nearest(x, y, reach) {
  let found = -1, d = reach;
  for (let i = 0; i < state.length; i++) if (state[i] === 1) { const q = Math.hypot((i % cols) + 0.5 - x, Math.floor(i / cols) + 0.35 - y); if (q < d) { d = q; found = i; } }
  return found;
}
function touch(x, y, drag) {
  if (act === 0) return begin();
  if (fire || act === 4) return;
  if (act === 5) { const i = nearest(x, y, 0.75); if (i >= 0 && lab.dock.contains(cutsCard)) chop(i); return; }
  if (drag) return;
  if (state.some((s) => s === 3)) grow(density);
  const i = nearest(x, y, 2.2);
  if (i >= 0) strike(i);
}
let held = false;
canvas.onpointerdown = (e) => { lab.unlock(); held = true; cursor = -1; touch(...cellAt(e), false); };
onpointermove = (e) => held && e.target === canvas && touch(...cellAt(e), true);
onpointerup = onpointercancel = () => (held = false);
addEventListener('keydown', (e) => {
  if (['BUTTON', 'INPUT'].includes(document.activeElement.tagName) && e.key !== 'Escape') return;
  const move = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -cols, ArrowDown: cols }[e.key];
  if (move) { cursor = cursor < 0 ? (rows >> 1) * cols + (cols >> 1) : Math.min(state.length - 1, Math.max(0, cursor + move)); e.preventDefault(); }
  if (e.key === ' ' || e.key === 'Enter') { lab.unlock(); e.preventDefault(); act === 0 ? begin() : cursor >= 0 && touch((cursor % cols) + 0.5, Math.floor(cursor / cols) + 0.35, false); }
});

// ── opening: a short film when there is one, then straight into play ──
const clip = lab.el('video', 'clip');
Object.assign(clip, { src: lab.media + 'opening.mp4', muted: true, playsInline: true, autoplay: true });
clip.onended = () => act === 0 && begin();
clip.onerror = () => { clip.remove(); if (act === 0) begin(); };
clip.onpointerdown = () => { lab.unlock(); begin(); };
function begin() {
  if (act) return;
  act = 1;
  if (clip.isConnected) dusk = 1.4; // the film ends at dusk, so the forest starts dark and brightens
  clip.style.opacity = 0;
  setTimeout(() => clip.remove(), 500);
  say('strike');
  loop('music', 1);
  loop('birds', 1);
  hint = nearest(cols / 2, rows / 2, 99);
  clearInterval(kick);
}
// A phone's address bar sliding away is not a new screen: keep the forest they are playing in.
let size = [innerWidth, innerHeight];
onresize = () => { if (innerWidth === size[0] && Math.abs(innerHeight - size[1]) < 130) return; size = [innerWidth, innerHeight]; fit(); };
art.onload = () => {
  fit();
  lab.run(draw);
  const jump = Number(lab.query.get('act'));
  if (jump > 1) {
    act = jump;
    ({ 2: () => show(trees), 3: () => { show(trees); say('fewer'); }, 4: startBet, 5: startPuzzle, 6: startFree })[jump]();
  } else if (calm) begin();
  else { lab.stage.append(clip); say('hook', {}, { voice: false }); }
};

// For tests: read the state, or let the lab play itself from start to finish.
window.__lab = {
  state: () => ({ act, density, best, level, cuts: cutList.length, par: home.par, done: !!lab.done, burning: !!fire }),
  async solve() {
    const until = async (ok) => { for (let k = 0; k < 600 && !ok(); k++) await new Promise((r) => setTimeout(r, 50)); if (!ok()) throw new Error('stuck in act ' + act); };
    const hit = () => touch(cols / 2, rows / 2, false);
    speed = 12;
    begin(); hit(); await until(() => act === 2);
    trees.set(85); hit(); await until(() => act === 3);
    for (let k = 0; act === 3 && k < 12; k++) { await until(() => !fire); if (act === 3) { trees.set(66); hit(); } await new Promise((r) => setTimeout(r, 1600)); }
    await until(() => act === 4 && lab.dock.querySelector('.bet')); lab.dock.querySelector('.bet:last-of-type').click();
    await until(() => lab.dock.querySelector('.main')); lab.dock.querySelector('.main').click();
    await until(() => act === 5);
    // try every single tree: level 1 always has a one-tree answer
    const key = [...f.tree.keys()].find((i) => { if (!f.tree[i] || i === target) return false; f.tree[i] = 0; const safe = Fire.fewestCuts(f, target, home) === 0; f.tree[i] = 1; return safe; });
    chop(key); lab.dock.querySelector('.main').click();
    await until(() => lab.done);
    speed = 1;
    return true;
  },
};
