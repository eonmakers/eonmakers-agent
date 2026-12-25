// What every lab needs and nothing about any one subject: words, a spoken guide, sound with real files or
// made-up stand-ins, buttons, a sharp canvas, one loop, and a hook for tests. Copy it, then change it freely.
function Lab({ words, sounds = {}, media = 'media/' }) {
  const query = new URLSearchParams(location.search);
  const lang = words[query.get('lang')] ? query.get('lang') : words[navigator.language] ? navigator.language : 'en';
  const t = (key, v = {}) => (words[lang][key] ?? words.en[key] ?? key).replace(/\{(\w+)\}/g, (_, k) => v[k] ?? '');
  const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const root = document.getElementById('lab');
  document.documentElement.lang = lang;
  document.title = t('title');

  const el = (tag, cls = '', text = '') => Object.assign(document.createElement(tag), { className: cls, textContent: text });
  const again = (node, cls) => { node.classList.remove(cls); void node.offsetWidth; node.classList.add(cls); };
  const stage = el('div', 'stage'), top = el('div', 'top'), dock = el('div', 'dock'), corner = el('div', 'corner');
  const line = el('p', 'card say');
  line.setAttribute('aria-live', 'polite');
  line.hidden = true;
  top.append(line);
  root.append(stage, top, corner, dock);

  // ── sound ── real recordings when they exist, a small made-up sound when they do not
  let ac = null, out = null, musicGain = null, voice = null, muted = localStorage.getItem('lab.muted') === '1';
  const buffers = {}, loops = {};
  async function unlock() {
    if (ac) return void (ac.state === 'suspended' && ac.resume());
    ac = new AudioContext();
    const limit = ac.createDynamicsCompressor();
    out = ac.createGain();
    out.gain.value = muted ? 0 : 1;
    out.connect(limit).connect(ac.destination);
    await Promise.all(Object.entries(sounds).map(async ([name, s]) => {
      if (!s.file) return;
      try {
        const r = await fetch(media + s.file);
        if (r.ok) buffers[name] = await ac.decodeAudioData(await r.arrayBuffer());
      } catch { /* no file: the stand-in plays */ }
      if (loops[name] && !loops[name].node) startLoop(name);
    }));
  }
  function play(name, { gain = 1, rate = 1 } = {}) {
    if (!ac) return 0;
    const s = sounds[name] ?? {}, level = gain * (s.gain ?? 1);
    if (!buffers[name]) { s.make?.(ac, out, level, rate); return 0; }
    const node = ac.createBufferSource(), g = ac.createGain();
    node.buffer = buffers[name];
    node.playbackRate.value = rate;
    g.gain.value = level;
    node.connect(g).connect(out);
    node.start();
    if (name.startsWith('say-')) voice = node;
    return buffers[name].duration;
  }
  function startLoop(name) {
    const l = loops[name];
    l.gain ??= ac.createGain();
    l.gain.gain.value = l.level;
    l.gain.connect(out);
    const b = buffers[name];
    if (!b) return;
    // Each pass fades into the next, so any recording loops without a click.
    const blend = Math.min(1.5, b.duration / 4);
    l.node = true;
    l.next = ac.currentTime + 0.05;
    const pass = () => {
      if (ac.currentTime < l.next - 1) return;
      const node = ac.createBufferSource(), g = ac.createGain(), end = l.next + b.duration;
      node.buffer = b;
      g.gain.setValueAtTime(0, l.next);
      g.gain.linearRampToValueAtTime(1, l.next + blend);
      g.gain.setValueAtTime(1, end - blend);
      g.gain.linearRampToValueAtTime(0, end);
      node.connect(g).connect(l.gain);
      node.start(l.next);
      l.next = end - blend;
    };
    pass();
    setInterval(pass, 300);
  }
  /** Keep a looping sound at a level from 0 to 1. Call it as often as you like. */
  function loop(name, level) {
    const l = (loops[name] ??= { level: 0 });
    l.level = level * (sounds[name]?.gain ?? 1);
    if (!ac) return;
    if (!l.gain) startLoop(name);
    l.gain.gain.setTargetAtTime(l.level, ac.currentTime, 0.25);
  }

  // ── the guide: one short line at a time, spoken and written ──
  let sayTimer = 0;
  function say(key, v = {}, { voice: spoken = true } = {}) {
    line.textContent = t(key, v);
    line.hidden = false;
    again(line, 'pop');
    try { voice?.stop(); } catch { /* already over */ }
    voice = null;
    if (!spoken || !buffers['say-' + key]) return;
    loop('music', 0.25);
    clearTimeout(sayTimer);
    sayTimer = setTimeout(() => loop('music', 1), play('say-' + key) * 1000 + 300);
  }

  // ── controls: they arrive one at a time, when they are first useful ──
  const show = (node) => { if (!node.isConnected || node.hidden) { node.hidden = false; if (!node.isConnected) dock.append(node); again(node, 'pop'); } return node; };
  function button(key, run, cls = '') {
    const b = el('button', cls, t(key));
    b.type = 'button';
    b.onclick = () => { unlock(); run(); };
    return b;
  }
  function icon(key, svg, run) {
    const b = button(key, run, 'icon');
    b.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${svg}</svg>`;
    b.setAttribute('aria-label', t(key));
    b.title = t(key);
    corner.append(b);
    return b;
  }
  function slider(key, min, max, value, change) {
    const box = el('label', 'card slider'), input = el('input'), read = el('output');
    Object.assign(input, { type: 'range', min, max, value });
    const set = (v, quiet) => { input.value = v; read.textContent = v + '%'; if (!quiet) change(Number(v)); };
    input.oninput = () => { unlock(); set(input.value); };
    box.append(el('span', '', t(key)), input, read);
    set(value, true);
    return Object.assign(box, { input, set });
  }
  const speaker = '<path d="M4 9v6h4l5 4V5L8 9z"/>';
  const soundBtn = icon('sound', '', () => {
    muted = !muted;
    localStorage.setItem('lab.muted', muted ? '1' : '0');
    if (out) out.gain.value = muted ? 0 : 1;
    drawSound();
  });
  function drawSound() {
    soundBtn.querySelector('svg').innerHTML = speaker + (muted ? '<path d="M17 9l5 6M22 9l-5 6"/>' : '<path d="M17 9a4 4 0 0 1 0 6M19.5 6a8 8 0 0 1 0 12"/>');
    soundBtn.setAttribute('aria-pressed', String(!muted));
  }
  drawSound();
  icon('about', '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 7.6v.1"/>', () => {
    const sheet = el('div', 'sheet'), box = el('div', 'card note');
    for (const p of t('aboutText').split('\n')) box.append(el('p', '', p));
    const close = () => { sheet.remove(); removeEventListener('keydown', esc); };
    const esc = (e) => e.key === 'Escape' && close();
    box.append(button('close', close));
    sheet.append(box);
    sheet.onclick = (e) => e.target === sheet && close();
    addEventListener('keydown', esc);
    root.append(sheet);
    box.querySelector('button').focus();
  });

  /** One loop. `dt` is capped, so a hidden tab cannot make the world jump. */
  function run(frame) {
    let last = performance.now();
    const tick = (now) => { const dt = Math.min(0.05, (now - last) / 1000); last = now; if (!document.hidden) frame(dt, now / 1000); requestAnimationFrame(tick); };
    requestAnimationFrame(tick);
  }
  document.addEventListener('visibilitychange', () => ac && (document.hidden ? ac.suspend() : ac.resume()));
  addEventListener('contextmenu', (e) => e.preventDefault());

  return { t, lang, calm, query, root, stage, dock, corner, line, el, unlock, play, loop, say, show, button, slider, run, media,
    shake: () => calm || again(stage, 'shake'), pop: (n) => again(n, 'pop') };
}

// Stand-in sounds, for any sound without a recording.
Lab.tone = (freq, length = 0.12, type = 'triangle', slide = 1) => (ctx, to, level, rate) => {
  const o = ctx.createOscillator(), g = ctx.createGain(), now = ctx.currentTime;
  o.type = type;
  o.frequency.setValueAtTime(freq * rate, now);
  o.frequency.exponentialRampToValueAtTime(freq * rate * slide, now + length);
  g.gain.setValueAtTime(level * 0.25, now);
  g.gain.exponentialRampToValueAtTime(0.0001, now + length);
  o.connect(g).connect(to);
  o.start();
  o.stop(now + length);
};
Lab.noise = (freq, length = 0.3, q = 0.8) => (ctx, to, level, rate) => {
  const b = ctx.createBuffer(1, ctx.sampleRate * length, ctx.sampleRate), d = b.getChannelData(0);
  for (let i = 0; i < d.length; i++) d[i] = (Math.random() * 2 - 1) * (1 - i / d.length) ** 2;
  const n = ctx.createBufferSource(), f = ctx.createBiquadFilter(), g = ctx.createGain();
  n.buffer = b;
  f.type = 'bandpass';
  f.frequency.value = freq * rate;
  f.Q.value = q;
  g.gain.value = level * 0.6;
  n.connect(f).connect(g).connect(to);
  n.start();
};
