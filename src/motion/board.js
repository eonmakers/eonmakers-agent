// Generic Deterministic 3-Layer Whiteboard Drawing Engine (ntense-whiteboard-drawing)
// Zero CSS animations/transitions, zero timers, zero Math.random(), zero Date().
// Strictly single-pen sequential stroke choreography: at most ONE pen (or felt eraser)
// is active at any timestamp across the entire film.
(() => {
  const MOTION = window.MOTION || {
    plan: { format: 'solo', title: 'Whiteboard Preview', speakers: [{ id: 'host', name: 'Host' }], scenes: [] },
    timeline: { seconds: 30, scenes: [] },
    resolvedAssets: {},
  };

  const plan = MOTION.plan || {};
  const timeline = MOTION.timeline || { seconds: 30, scenes: [] };
  const resolvedAssets = MOTION.resolvedAssets || {};

  const PALETTES = {
    classic:   { dark: '#23262c', primary: '#2a5cb3', accent: '#d97757' },
    forest:    { dark: '#23262c', primary: '#2e8b57', accent: '#c8363a' },
    navy_teal: { dark: '#1f2a44', primary: '#1f8a8a', accent: '#7a4fb3' },
  };
  const palCfg = plan.palette || {};
  const basePal = PALETTES[palCfg.preset || 'classic'] || PALETTES.classic;
  const INK = {
    dark:    palCfg.dark    || basePal.dark,
    primary: palCfg.primary || basePal.primary,
    accent:  palCfg.accent  || basePal.accent,
  };

  // The agent's design: board surface, card paper, frame, texture and type.
  const designCfg = plan.design || {};
  const DESIGN = {
    board: designCfg.board || '#faf7f0',
    paper: designCfg.paper || '#ffffff',
    frame: designCfg.frame || '#c9c4b8',
    texture: designCfg.texture || 'grain',
    font: designCfg.font || '"Noteworthy", "Chalkboard SE", "Bradley Hand", sans-serif',
    monoFont: designCfg.mono_font || '"SF Mono", "Menlo", "Monaco", monospace',
  };

  function hexFill(hex, alpha) {
    const r = parseInt(hex.slice(1, 3), 16);
    const g = parseInt(hex.slice(3, 5), 16);
    const b = parseInt(hex.slice(5, 7), 16);
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
  }
  const paperFill = alpha => hexFill(DESIGN.paper, alpha);

  // Lighten (amount > 0) or darken (amount < 0) a hex color toward white or black.
  function shade(hex, amount) {
    const target = amount > 0 ? 255 : 0;
    const k = Math.abs(amount);
    const mix = i => Math.round(parseInt(hex.slice(i, i + 2), 16) * (1 - k) + target * k);
    return `rgb(${mix(1)}, ${mix(3)}, ${mix(5)})`;
  }

  function toneColor(tone, fallback = 'dark') {
    if (tone === 'primary' || tone === 'blue') return INK.primary;
    if (tone === 'accent' || tone === 'coral') return INK.accent;
    if (tone === 'dark') return INK.dark;
    return INK[fallback] || INK.dark;
  }

  function toneFill(tone, alpha = 0.065) {
    return hexFill(toneColor(tone), alpha);
  }

  // Deterministic PRNG (Mulberry32)
  function mulberry32(seed) {
    let a = seed >>> 0;
    return function() {
      a |= 0;
      a = (a + 0x6D2B79F5) | 0;
      let t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const smooth = x => {
    const u = clamp(x, 0, 1);
    return u * u * (3 - 2 * u);
  };
  // Human slow-fast-slow dry-erase marker speed curve
  const handCurve = x => {
    const u = clamp(x, 0, 1);
    return clamp(u - Math.sin(2 * Math.PI * u) / (2 * Math.PI) * 0.75, 0, 1);
  };

  // Map timeline scenes & lines
  const timedSceneMap = {};
  const timedLineMap = {};
  for (const ts of (timeline.scenes || [])) {
    timedSceneMap[ts.id] = ts;
    for (const tl of (ts.lines || [])) {
      timedLineMap[tl.id] = tl;
    }
  }

  const scenes = plan.scenes || [];
  const numScenes = Math.max(1, scenes.length);

  // Compute 2D continuous board layout (N <= 3 -> 1 row; N >= 4 -> 2 rows with generous center finale corridor)
  const COL_STEP = 2050;
  const cols = numScenes <= 3 ? numScenes : Math.ceil(numScenes / 2);
  const rows = numScenes <= 3 ? 1 : 2;
  const ROW_Y = rows === 1 ? [1040] : [940, 2980];
  const boardLeft = 100;
  const boardWidth = Math.max(2200, cols * COL_STEP + 160);
  const boardTop = 200;
  const boardHeight = rows === 1 ? 2680 : 3520;

  const REGIONS = scenes.map((sc, idx) => {
    const row = rows === 1 ? 0 : (idx < cols ? 0 : 1);
    const colInRow = row === 0 ? idx : (idx - cols);
    const countInRow = row === 0 ? Math.min(cols, numScenes) : (numScenes - cols);
    const rowSpanW = (countInRow - 1) * COL_STEP;
    const rowCenterX = boardLeft + boardWidth / 2;
    const x = rowCenterX - rowSpanW / 2 + colInRow * COL_STEP;
    const y = ROW_Y[row];
    const ts = timedSceneMap[sc.id] || { start: idx * 12, end: (idx + 1) * 12, lines: [] };
    return {
      index: idx,
      scene: sc,
      timed: ts,
      x,
      y,
      z: 1.0,
      badge: sc.badge || `${idx + 1} / ${numScenes} • ${sc.title}`,
    };
  });

  const fullCenterX = boardLeft + boardWidth / 2;
  const fullCenterY = rows === 1 ? 1580 : 1960;
  const fullBannerY = rows === 1 ? 2260 : 1960;
  const fullZoom = Math.min(1760 / (boardWidth + 80), 790 / (boardHeight + 60));

  const FULL_VIEW = {
    x: fullCenterX,
    y: fullCenterY,
    z: fullZoom,
    badge: (plan.finale && plan.finale.badge) || `Full Blueprint • ${plan.title}`,
  };

  // Determine Finale Pull-Back start time
  const totalSeconds = timeline.seconds || 30;
  const lastReg = REGIONS[REGIONS.length - 1];
  let pullStart = Math.max(0, totalSeconds - 6.0);
  if (plan.finale && plan.finale.line_id && timedLineMap[plan.finale.line_id]) {
    pullStart = timedLineMap[plan.finale.line_id].start - 0.25;
  } else if (lastReg && lastReg.timed.lines && lastReg.timed.lines.length >= 2) {
    const lastLine = lastReg.timed.lines[lastReg.timed.lines.length - 1];
    pullStart = lastLine.start - 0.25;
  }
  pullStart = clamp(pullStart, Math.max(1.0, totalSeconds - 14.0), Math.max(1.0, totalSeconds - 3.2));

  // Build camera dolly keyframes interpolated in 1/z
  const CAM_KEYS = [];
  REGIONS.forEach((reg, idx) => {
    const sStart = reg.timed.start;
    const sEnd = idx === REGIONS.length - 1 && plan.finale && plan.finale.banner ? pullStart : reg.timed.end;
    CAM_KEYS.push({ t: idx === 0 ? 0.0 : sStart + 0.45, x: reg.x, y: reg.y, z: reg.z, badge: reg.badge });
    CAM_KEYS.push({ t: Math.max(sStart + 0.55, sEnd - 0.45), x: reg.x, y: reg.y, z: reg.z, badge: reg.badge });
  });
  if (plan.finale && plan.finale.banner) {
    CAM_KEYS.push({ t: pullStart + 1.45, ...FULL_VIEW });
    CAM_KEYS.push({ t: totalSeconds + 1.0, ...FULL_VIEW });
  }

  function cameraAt(t) {
    if (!CAM_KEYS.length) return { x: 1120, y: 940, z: 1, badge: plan.title || '' };
    if (t <= CAM_KEYS[0].t) return CAM_KEYS[0];
    for (let i = 0; i < CAM_KEYS.length - 1; i++) {
      const a = CAM_KEYS[i], b = CAM_KEYS[i + 1];
      if (t >= a.t && t <= b.t) {
        const u = smooth((t - a.t) / Math.max(0.001, b.t - a.t));
        const invZ = (1 / a.z) + ((1 / b.z) - (1 / a.z)) * u;
        return {
          x: a.x + (b.x - a.x) * u,
          y: a.y + (b.y - a.y) * u,
          z: 1 / invZ,
          badge: u < 0.5 ? a.badge : b.badge,
        };
      }
    }
    return CAM_KEYS[CAM_KEYS.length - 1];
  }

  // Build HUD speaker / topic pills
  const speakersContainer = document.getElementById('speakers');
  const speakerNodes = {};
  if (plan.format === 'duo') {
    (plan.speakers || []).forEach((sp, idx) => {
      const pill = document.createElement('div');
      pill.className = 'speaker-pill';
      const tone = sp.tone || (idx === 0 ? 'accent' : 'primary');
      pill.dataset.tone = tone;
      const dot = document.createElement('div');
      dot.className = 'speaker-dot';
      const label = document.createElement('span');
      label.textContent = sp.name || sp.id;
      pill.append(dot, label);
      speakersContainer.append(pill);
      speakerNodes[sp.id] = pill;
    });
  } else {
    const pill = document.createElement('div');
    pill.className = 'speaker-pill active-primary';
    const dot = document.createElement('div');
    dot.className = 'speaker-dot';
    const label = document.createElement('span');
    label.textContent = (plan.hud && plan.hud.topic_badge) || plan.title || 'Whiteboard Lesson';
    pill.append(dot, label);
    speakersContainer.append(pill);
  }

  // Offscreen subtle paper grain + ghost ink tile
  const bgTile = document.createElement('canvas');
  bgTile.width = 640;
  bgTile.height = 640;
  {
    const tctx = bgTile.getContext('2d');
    const rnd = mulberry32((plan.seed || 20261117) ^ 0x9e3779b9);
    tctx.fillStyle = DESIGN.board;
    tctx.fillRect(0, 0, 640, 640);
    if (DESIGN.texture === 'grain') {
      for (let i = 0; i < 850; i++) {
        const gx = rnd() * 640, gy = rnd() * 640, gr = 0.6 + rnd() * 1.3;
        tctx.fillStyle = rnd() > 0.5 ? toneFill('dark', 0.017) : 'rgba(255,255,255,0.45)';
        tctx.fillRect(gx, gy, gr, gr);
      }
    } else if (DESIGN.texture === 'grid') {
      tctx.strokeStyle = toneFill('primary', 0.09);
      tctx.lineWidth = 1.5;
      for (let g = 0; g < 640; g += 40) {
        tctx.beginPath(); tctx.moveTo(g, 0); tctx.lineTo(g, 640); tctx.stroke();
        tctx.beginPath(); tctx.moveTo(0, g); tctx.lineTo(640, g); tctx.stroke();
      }
    } else if (DESIGN.texture === 'dots') {
      tctx.fillStyle = toneFill('dark', 0.12);
      for (let gy = 20; gy < 640; gy += 40) for (let gx = 20; gx < 640; gx += 40) tctx.fillRect(gx - 1.5, gy - 1.5, 3, 3);
    }
    // Faint ghost ink from earlier lessons; part of the board, so not on a plain one.
    tctx.strokeStyle = DESIGN.texture === 'none' ? 'rgba(0,0,0,0)' : toneFill('primary', 0.044);
    tctx.lineWidth = 3.2;
    tctx.lineCap = 'round';
    for (let k = 0; k < 5; k++) {
      const cx = 80 + rnd() * 480, cy = 80 + rnd() * 480;
      tctx.beginPath();
      if (k % 2 === 0) tctx.arc(cx, cy, 22 + rnd() * 32, 0.2, Math.PI * 1.82);
      else {
        tctx.moveTo(cx - 48, cy);
        tctx.quadraticCurveTo(cx, cy - 16, cx + 52, cy + 6);
      }
      tctx.stroke();
    }
  }

  // DOM #world for magnet-pinned media cards
  const worldEl = document.getElementById('world');
  worldEl.style.width = (boardLeft * 2 + boardWidth) + 'px';
  worldEl.style.height = (boardTop * 2 + boardHeight) + 'px';
  const PIN_CARDS = [];

  function addPinCard({ assetId, x, y, w, h, rot = -1.1, revealAt = 0, sceneStart = 0, sceneEnd = 999, clipStartOffset = 0.8, magnetColors = ['accent', 'primary'], forceContain = null }) {
    const asset = resolvedAssets[assetId];
    if (!asset) return null;

    const isContain = forceContain !== null ? forceContain : (asset.fit === 'contain');
    const card = document.createElement('div');
    card.className = 'pin-card' + (isContain ? ' contain' : '');
    card.style.left = (x - w / 2) + 'px';
    card.style.top = (y - h / 2) + 'px';
    card.style.width = w + 'px';
    card.style.height = h + 'px';

    let img = null;
    let afterImg = null;
    let videoObj = null;

    if (asset.kind === 'clip') {
      if (asset.first_frame_url) {
        img = new Image();
        img.src = asset.first_frame_url;
        card.append(img);
      }
      if (asset.last_frame_url) {
        afterImg = new Image();
        afterImg.src = asset.last_frame_url;
        afterImg.className = 'after-frame';
        afterImg.style.visibility = 'hidden';
        card.append(afterImg);
      }
      const video = document.createElement('video');
      video.src = asset.url;
      video.muted = true;
      video.playsInline = true;
      card.append(video);
      videoObj = {
        video,
        clip: {
          src: asset.url,
          in: asset.in || 0,
          duration: asset.duration || 5.0,
          start: clipStartOffset,
          sceneStart,
          sceneEnd,
        },
      };
    } else {
      img = new Image();
      img.src = asset.url;
      card.append(img);
    }

    magnetColors.forEach((mc, idx) => {
      const mag = document.createElement('div');
      mag.className = 'magnet';
      mag.style.background = toneColor(mc);
      mag.style.left = magnetColors.length === 1 ? 'calc(50% - 17px)' : (idx === 0 ? '28px' : 'calc(100% - 62px)');
      card.append(mag);
    });

    worldEl.append(card);
    const entry = { card, img, afterImg, videoObj, rot, revealAt };
    PIN_CARDS.push(entry);
    return entry;
  }

  // =========================================================================
  // GEOMETRY & SINGLE-PEN SEQUENTIAL CHOREOGRAPHY QUEUE
  // =========================================================================
  const strokeRng = mulberry32(plan.seed || 20261117);
  const ITEMS = [];
  const ERASERS = [];
  const BOX_FILL_LINKS = []; // { fillItem, firstEdge, lastEdge }

  // Active recording queue for the current region / banner so strokes serialize 1-by-1
  let currentOpsQueue = null;
  let currentLineBucket = null;
  let validRegionLineIds = [];

  function setLineHint(obj, explicitField = 'line_id') {
    if (!obj || typeof obj !== 'object' || !validRegionLineIds.length) return;
    const lid = obj[explicitField];
    if (!lid) return;
    const newIdx = validRegionLineIds.indexOf(lid);
    const curIdx = validRegionLineIds.indexOf(currentLineBucket);
    if (newIdx >= 0 && newIdx >= curIdx) {
      currentLineBucket = lid;
    }
  }

  function wobblePoints(pts, amp = 1.9) {
    const out = [];
    const phase = strokeRng() * Math.PI * 2;
    for (let i = 0; i < pts.length - 1; i++) {
      const [x0, y0] = pts[i], [x1, y1] = pts[i + 1];
      const dist = Math.hypot(x1 - x0, y1 - y0);
      const steps = Math.max(2, Math.ceil(dist / 14));
      const nx = -(y1 - y0) / (dist || 1), ny = (x1 - x0) / (dist || 1);
      for (let s = 0; s < steps; s++) {
        const u = s / steps;
        const w = Math.sin(phase + u * Math.PI * 2.3 + i * 1.7) * amp * Math.sin(u * Math.PI);
        out.push([x0 + (x1 - x0) * u + nx * w, y0 + (y1 - y0) * u + ny * w]);
      }
    }
    out.push(pts[pts.length - 1]);
    let total = 0;
    const cum = [0];
    for (let i = 1; i < out.length; i++) {
      total += Math.hypot(out[i][0] - out[i - 1][0], out[i][1] - out[i - 1][1]);
      cum.push(total);
    }
    return { pts: out, cum, total: Math.max(1, total) };
  }

  function addStroke(pts, { t0 = 0, t1 = 0.5, color = INK.dark, width = 6.8, layer = 'over', amp = 1.8, eraseGroup = null, dashed = false, weightOverride = null }) {
    const geom = wobblePoints(pts, amp);
    const item = {
      kind: 'path',
      geom,
      t0,
      t1: Math.max(t0 + 0.08, t1),
      color,
      width,
      layer,
      eraseGroup,
      dashed,
    };
    ITEMS.push(item);
    if (currentOpsQueue) {
      const w = weightOverride !== null ? weightOverride : clamp(geom.total / 650, 0.15, 0.55);
      currentOpsQueue.push({ kind: 'path', target: item, weight: w, lineBucket: currentLineBucket });
    }
    return item;
  }

  function addBox(x, y, w, h, { t0 = 0, t1 = 0.6, color = INK.dark, width = 6.5, layer = 'under', overshoot = 7, eraseGroup = null, fill = null }) {
    let fillItem = null;
    if (fill) {
      fillItem = { kind: 'fillRect', x, y, w, h, fill, t0, t1, layer, eraseGroup };
      ITEMS.push(fillItem);
    }
    const e1 = addStroke([[x - overshoot, y], [x + w + overshoot, y]], { t0, t1, color, width, layer, eraseGroup, weightOverride: 0.09 });
    addStroke([[x + w, y - overshoot], [x + w, y + h + overshoot]], { t0, t1, color, width, layer, eraseGroup, weightOverride: 0.09 });
    addStroke([[x + w + overshoot, y + h], [x - overshoot, y + h]], { t0, t1, color, width, layer, eraseGroup, weightOverride: 0.09 });
    const e4 = addStroke([[x, y + h + overshoot], [x, y - overshoot]], { t0, t1, color, width, layer, eraseGroup, weightOverride: 0.09 });
    if (fillItem) {
      BOX_FILL_LINKS.push({ fillItem, firstEdge: e1, lastEdge: e4 });
    }
    return { firstEdge: e1, lastEdge: e4 };
  }

  function addCircle(cx, cy, rx, ry, { t0 = 0, t1 = 0.5, color = INK.accent, width = 6.8, layer = 'over', loops = 1.08, eraseGroup = null, weightOverride = null }) {
    const pts = [];
    const steps = 44;
    const startA = -0.68 + strokeRng() * 0.35;
    for (let i = 0; i <= steps; i++) {
      const a = startA + (i / steps) * Math.PI * 2 * loops;
      const rMod = 1 + Math.sin(i * 0.45) * 0.022;
      pts.push([cx + Math.cos(a) * rx * rMod, cy + Math.sin(a) * ry * rMod]);
    }
    return addStroke(pts, { t0, t1, color, width, layer, amp: 1.3, eraseGroup, weightOverride });
  }

  function addArrow(x0, y0, x1, y1, { t0 = 0, t1 = 0.5, color = INK.primary, width = 7.2, curve = 0, layer = 'over', head = 22, eraseGroup = null, shaftWeight = null }) {
    const mx = (x0 + x1) / 2, my = (y0 + y1) / 2 + curve;
    const pts = [];
    for (let i = 0; i <= 16; i++) {
      const u = i / 16;
      pts.push([
        (1 - u) * (1 - u) * x0 + 2 * (1 - u) * u * mx + u * u * x1,
        (1 - u) * (1 - u) * y0 + 2 * (1 - u) * u * my + u * u * y1,
      ]);
    }
    const safeT1 = Math.max(t0 + 0.14, t1);
    const split = t0 + (safeT1 - t0) * 0.72;
    addStroke(pts, { t0, t1: split, color, width, layer, amp: 1.4, eraseGroup, weightOverride: shaftWeight });
    const ang = Math.atan2(y1 - my, x1 - mx);
    addStroke([
      [x1 - Math.cos(ang - 0.52) * head, y1 - Math.sin(ang - 0.52) * head],
      [x1, y1],
      [x1 - Math.cos(ang + 0.52) * head, y1 - Math.sin(ang + 0.52) * head],
    ], { t0: split + 0.02, t1: safeT1, color, width: width * 0.94, layer, amp: 0.9, eraseGroup, weightOverride: 0.09 });
  }

  function addCheck(x, y, size, { t0 = 0, t1 = 0.3, color = INK.primary, width = 8.5, layer = 'over', eraseGroup = null }) {
    addStroke([
      [x - size * 0.45, y + size * 0.05],
      [x - size * 0.08, y + size * 0.42],
      [x + size * 0.55, y - size * 0.45],
    ], { t0, t1, color, width, layer, amp: 1.1, eraseGroup, weightOverride: 0.11 });
  }

  function addCross(x, y, size, { t0 = 0, t1 = 0.3, color = INK.accent, width = 8.5, layer = 'over', eraseGroup = null }) {
    addStroke([[x - size * 0.42, y - size * 0.42], [x + size * 0.42, y + size * 0.42]], { t0, t1, color, width, layer, amp: 1.1, eraseGroup, weightOverride: 0.07 });
    addStroke([[x + size * 0.42, y - size * 0.42], [x - size * 0.42, y + size * 0.42]], { t0, t1, color, width, layer, amp: 1.1, eraseGroup, weightOverride: 0.07 });
  }

  function addIcon(icon, x, y, size, opts) {
    if (icon === 'cross') return addCross(x, y, size, opts);
    if (icon === 'arrow') return addArrow(x - size * 0.45, y, x + size * 0.45, y, { ...opts, head: size * 0.42, width: 6.5, shaftWeight: 0.09 });
    if (icon === 'dot') return addCircle(x, y, size * 0.24, size * 0.24, { ...opts, width: 6, weightOverride: 0.10 });
    return addCheck(x, y, size, opts);
  }

  function addText(text, x, y, { t0 = 0, t1 = 0.6, size = 42, color = INK.dark, align = 'left', weight = '700', mono = false, layer = 'over', eraseGroup = null, maxWidth = 740, weightOverride = null }) {
    if (!text) return null;
    const str = String(text);
    const jitterRot = mono ? 0 : (strokeRng() - 0.5) * 0.011;
    const item = {
      kind: 'text',
      text: str,
      x,
      y,
      t0,
      t1: Math.max(t0 + 0.16, t1),
      size,
      color,
      align,
      weight,
      mono,
      layer,
      eraseGroup,
      maxWidth,
      jitterRot,
    };
    ITEMS.push(item);
    if (currentOpsQueue) {
      const w = weightOverride !== null ? weightOverride : clamp(0.22 + str.length * 0.036, 0.24, 1.38);
      currentOpsQueue.push({ kind: 'text', target: item, weight: w, lineBucket: currentLineBucket });
    }
    return item;
  }

  function addEraserSweep(eraseGroup, x0, y0, x1, y1, t0 = 0, t1 = 0.8) {
    const er = { eraseGroup, x0, y0, x1, y1, t0, t1: Math.max(t0 + 0.3, t1) };
    ERASERS.push(er);
    if (currentOpsQueue) {
      currentOpsQueue.push({ kind: 'eraser', target: er, weight: 0.72, lineBucket: currentLineBucket });
    }
    return er;
  }

  // Strictly serialize an ordered list of pen/eraser ops inside [wStart, wEnd] with zero overlap
  function serializeOpsInWindow(ops, wStart, wEnd) {
    if (!ops.length) return wStart;
    const GAP = 0.024; // ~0.6 frame gap guarantees strictly disjoint [t0, t1] intervals
    const totalGap = GAP * Math.max(0, ops.length - 1);
    const rawSpan = Math.max(ops.length * 0.06, wEnd - wStart);
    const sumWeights = ops.reduce((acc, op) => acc + op.weight, 0) || 1;
    // Cap per-weight duration so sparse scenes still write briskly and hold for reading
    const availDraw = Math.max(ops.length * 0.045, rawSpan - totalGap);
    const budget = Math.min(availDraw, sumWeights * 1.15);

    let cursor = wStart;
    for (let i = 0; i < ops.length; i++) {
      const op = ops[i];
      const dur = Math.max(0.04, budget * (op.weight / sumWeights));
      op.target.t0 = cursor;
      op.target.t1 = cursor + dur;
      cursor += dur + (i < ops.length - 1 ? GAP : 0);
    }
    return cursor;
  }

  function scheduleRegionQueue(ops, regStart, regEnd, regionLines) {
    if (!ops.length) return;
    if (!regionLines || regionLines.length <= 1) {
      serializeOpsInWindow(ops, regStart, regEnd);
      return;
    }
    // Partition into contiguous monotonic line buckets
    const groups = [];
    for (const op of ops) {
      const lb = op.lineBucket || regionLines[0].id;
      if (!groups.length || groups[groups.length - 1].lineId !== lb) {
        groups.push({ lineId: lb, ops: [op] });
      } else {
        groups[groups.length - 1].ops.push(op);
      }
    }
    if (groups.length === 1) {
      serializeOpsInWindow(ops, regStart, regEnd);
      return;
    }

    let prevEnd = regStart;
    groups.forEach((grp, gi) => {
      const ln = timedLineMap[grp.lineId];
      const isLastGrp = gi === groups.length - 1;
      const gStart = gi === 0
        ? regStart
        : Math.max(prevEnd + 0.04, ln ? ln.start : prevEnd + 0.04);
      let gEnd = isLastGrp
        ? regEnd
        : (ln ? Math.min(regEnd - (groups.length - 1 - gi) * 0.4, ln.end + 0.12) : regEnd);
      gEnd = Math.max(gStart + grp.ops.length * 0.07, gEnd);
      prevEnd = serializeOpsInWindow(grp.ops, gStart, gEnd);
    });
  }

  // =========================================================================
  // COMPILE ALL 8 EDUCATIONAL SCENE TEMPLATES ONTO THE CONTINUOUS WHITEBOARD
  // (`freeform` scenes draw only their title and annotations)
  // =========================================================================
  REGIONS.forEach((reg, idx) => {
    const rx = reg.x, ry = reg.y;
    const sc = reg.scene;
    const vis = sc.visual || {};
    const isLastScene = idx === REGIONS.length - 1 && plan.finale && plan.finale.banner;
    const sEnd = isLastScene ? pullStart : reg.timed.end;
    const regDrawStart = idx === 0 ? 0.18 : reg.timed.start + 0.22;
    const regDrawEnd = Math.max(regDrawStart + 1.5, (isLastScene ? Math.min(reg.timed.end, pullStart - 0.35) : reg.timed.end - 0.56));

    const regionLines = (reg.timed.lines || []).filter(ln => ln.start < regDrawEnd - 0.35);
    validRegionLineIds = regionLines.map(ln => ln.id);
    currentLineBucket = validRegionLineIds[0] || null;
    currentOpsQueue = [];

    // Header Title + Underline
    addText(sc.title, rx, ry - 355, {
      size: 60,
      color: INK.dark,
      align: 'center',
      maxWidth: 1540,
    });
    addStroke([[rx - 520, ry - 330], [rx + 520, ry - 330]], {
      color: idx % 2 === 0 ? INK.accent : INK.primary,
      width: 6.8,
      weightOverride: 0.22,
    });

    // 1. SPLIT MEDIA + NOTES
    if (sc.template === 'split_media_notes') {
      const mediaOnRight = vis.side === 'right';
      const cardX = mediaOnRight ? rx + 405 : rx - 405;
      const cardY = ry + 10;
      const nx = mediaOnRight ? rx - 795 : rx + 35;
      const nw = 760;

      const mediaCfg = vis.media || {};
      addPinCard({
        assetId: mediaCfg.asset_id,
        x: cardX,
        y: cardY,
        w: 775,
        h: 445,
        rot: mediaOnRight ? 1.2 : -1.3,
        revealAt: reg.timed.start + 0.50,
        sceneStart: reg.timed.start,
        sceneEnd: sEnd,
        clipStartOffset: mediaCfg.clip_start || 0.9,
      });

      if (mediaCfg.highlight_circle) {
        const hc = mediaCfg.highlight_circle;
        setLineHint(hc);
        addCircle(
          cardX + (hc.dx || 0),
          cardY + (hc.dy || 0),
          hc.rx || 175,
          hc.ry || 110,
          { color: toneColor(hc.tone, 'accent'), width: 7.2, layer: 'over' }
        );
      }
      if (mediaCfg.caption) {
        setLineHint(mediaCfg);
        addText(mediaCfg.caption, cardX, cardY + 268, {
          size: 38,
          color: toneColor(mediaCfg.tone, 'accent'),
          align: 'center',
          maxWidth: 750,
        });
      }
      if (mediaCfg.subcaption) {
        setLineHint(mediaCfg);
        addText(mediaCfg.subcaption, cardX, cardY + 316, {
          size: 34,
          color: INK.dark,
          align: 'center',
          maxWidth: 750,
        });
      }

      let notesTop = ry - 260;
      let notesH = 590;
      if (vis.strike_box) {
        const sb = vis.strike_box;
        setLineHint(sb);
        addBox(nx, ry - 260, nw, 132, {
          color: INK.dark,
          fill: toneFill('dark', 0.04),
        });
        addText(sb.text, nx + nw / 2, ry - 180, {
          size: 42,
          color: INK.dark,
          align: 'center',
          maxWidth: nw - 70,
        });
        setLineHint(sb, 'strike_line_id');
        addStroke([[nx + 42, ry - 194], [nx + nw - 42, ry - 194]], {
          color: INK.accent,
          width: 9.5,
          weightOverride: 0.24,
        });
        if (sb.badge) {
          addText(sb.badge, nx + nw - 22, ry - 225, {
            size: 36,
            color: INK.accent,
            align: 'right',
            maxWidth: 180,
          });
        }
        notesTop = ry - 98;
        notesH = 432;
      }

      const nb = vis.notes_box || { bullets: [] };
      const nbTone = nb.tone || 'primary';
      const bullets = nb.bullets || [];
      if (bullets.length) setLineHint(bullets[0]);

      addBox(nx, notesTop, nw, notesH, {
        color: toneColor(nbTone),
        width: 7.2,
        fill: toneFill(nbTone, 0.06),
      });

      let curY = notesTop + 56;
      if (nb.title) {
        addText(nb.title, nx + nw / 2, curY, {
          size: 42,
          color: toneColor(nbTone),
          align: 'center',
          maxWidth: nw - 56,
        });
        curY += 56;
      }

      const footerReserve = nb.footer ? 88 : 20;
      const availH = Math.max(120, (notesTop + notesH - footerReserve) - curY);
      const rowStep = availH / Math.max(1, bullets.length);

      bullets.forEach((b, bIdx) => {
        setLineHint(b);
        const by = curY + bIdx * rowStep + Math.min(28, rowStep * 0.28);
        const bColor = toneColor(b.tone, bIdx === bullets.length - 1 ? 'accent' : 'primary');
        addIcon(b.icon || 'check', nx + 54, by - 12, 32, { color: bColor });
        addText(b.text, nx + 102, by, {
          size: b.subtext ? 39 : 41,
          color: b.tone ? bColor : INK.dark,
          maxWidth: nw - 130,
        });
        if (b.subtext) {
          addText(b.subtext, nx + 102, by + 40, {
            size: 32,
            color: bColor,
            maxWidth: nw - 130,
          });
        }
      });

      if (nb.footer && nb.footer.text) {
        setLineHint(nb.footer);
        const fy = notesTop + notesH - 38;
        addText(nb.footer.text, nx + nw / 2, fy, {
          size: 42,
          color: toneColor(nb.footer.tone, 'dark'),
          align: 'center',
          maxWidth: nw - 80,
        });
        if (nb.footer.circled) {
          addCircle(nx + nw / 2, fy - 13, Math.min(nw * 0.44, 315), 40, {
            color: INK.accent,
            width: 6.2,
            weightOverride: 0.34,
          });
        }
      }
    }

    // 2. COMPARISON SPLIT (lanes or columns)
    else if (sc.template === 'comparison_split') {
      const sides = vis.sides || [{ title: 'Option A' }, { title: 'Option B' }];

      if (vis.mode === 'lanes') {
        sides.forEach((side, sIdx) => {
          setLineHint(side);
          const ly = sIdx === 0 ? ry - 265 : ry + 35;
          const lh = sIdx === 0 ? 255 : 290;
          const sTone = side.tone || (sIdx === 0 ? 'dark' : 'accent');

          addBox(rx - 790, ly, 1580, lh, {
            color: toneColor(sTone),
            width: sIdx === 1 ? 7.8 : 6.5,
            fill: toneFill(sTone, sIdx === 1 ? 0.07 : 0.035),
          });
          addText(side.title, rx - 740, ly + 56, {
            size: 40,
            color: toneColor(sTone),
            maxWidth: 920,
          });

          if (side.journey === 'stairs') {
            addStroke([
              [rx - 720, ly + 195], [rx - 540, ly + 195], [rx - 540, ly + 150],
              [rx - 330, ly + 150], [rx - 330, ly + 108], [rx - 100, ly + 108],
              [rx - 100, ly + 72],  [rx + 150, ly + 72],
            ], { color: INK.dark, width: 6.8 });
            if (side.caption) {
              addText(side.caption, rx - 720, ly + 232, {
                size: 33,
                color: INK.dark,
                maxWidth: 880,
              });
            }
          } else if (side.journey === 'express') {
            addArrow(rx - 725, ly + 155, rx + 145, ly + 155, {
              color: INK.primary,
              width: 10.5,
              head: 28,
            });
            if (side.caption) {
              addText(side.caption, rx - 720, ly + 225, {
                size: 35,
                color: INK.primary,
                maxWidth: 880,
              });
            }
          } else {
            (side.bullets || []).slice(0, 3).forEach((b) => {
              setLineHint(b);
              const bi = (side.bullets || []).indexOf(b);
              addIcon(b.icon || (sIdx === 0 ? 'cross' : 'check'), rx - 725, ly + 108 + bi * 54, 28, {
                color: toneColor(b.tone, sIdx === 0 ? 'accent' : 'primary'),
              });
              addText(b.text || String(b), rx - 682, ly + 120 + bi * 54, {
                size: 35,
                color: INK.dark,
                maxWidth: 840,
              });
            });
          }

          if (side.verdict) {
            const vx = rx + 215, vw = 530, vy = ly + 42, vh = lh - 84;
            addBox(vx, vy, vw, vh, {
              color: toneColor(sTone),
              fill: paperFill(0.85),
            });
            addText(side.verdict, vx + vw / 2, vy + (side.verdict_sub ? vh * 0.44 : vh * 0.58), {
              size: 44,
              color: toneColor(sTone),
              align: 'center',
              maxWidth: vw - 48,
            });
            if (side.verdict_sub) {
              addText(side.verdict_sub, vx + vw / 2, vy + vh * 0.78, {
                size: 44,
                color: INK.accent,
                align: 'center',
                maxWidth: vw - 48,
              });
            }
            if (side.circled) {
              addCircle(vx + vw / 2, vy + vh * 0.52, vw * 0.43, vh * 0.42, {
                color: INK.accent,
                width: 6,
                weightOverride: 0.34,
              });
            }
          }
        });
      } else {
        // Side-by-side columns (Column 0 -> Center Arrow -> Column 1)
        sides.forEach((side, sIdx) => {
          setLineHint(side);
          const cx = sIdx === 0 ? rx - 795 : rx + 35;
          const cw = 760, cy = ry - 260, ch = 590;
          const sTone = side.tone || (sIdx === 0 ? 'dark' : 'primary');

          addBox(cx, cy, cw, ch, {
            color: toneColor(sTone),
            width: 7,
            fill: toneFill(sTone, 0.055),
          });
          addText(side.title, cx + cw / 2, cy + 62, {
            size: 43,
            color: toneColor(sTone),
            align: 'center',
            maxWidth: cw - 54,
          });
          addStroke([[cx + 42, cy + 84], [cx + cw - 42, cy + 84]], {
            color: toneColor(sTone),
            width: 4.5,
            weightOverride: 0.16,
          });

          const bullets = side.bullets || [];
          const availH = (side.verdict ? ch - 185 : ch - 115);
          const stepY = availH / Math.max(1, bullets.length);

          bullets.forEach((b, bi) => {
            setLineHint(b);
            const by = cy + 142 + bi * stepY;
            const bTone = b.tone || (b.icon === 'cross' ? 'accent' : sTone);
            addIcon(b.icon || (sIdx === 0 ? 'cross' : 'check'), cx + 56, by - 12, 30, {
              color: toneColor(bTone),
            });
            addText(b.text || String(b), cx + 104, by, {
              size: b.subtext ? 37 : 39,
              color: INK.dark,
              maxWidth: cw - 134,
            });
            if (b.subtext) {
              addText(b.subtext, cx + 104, by + 38, {
                size: 31,
                color: toneColor(bTone),
                maxWidth: cw - 134,
              });
            }
          });

          if (side.verdict) {
            const vy = cy + ch - 42;
            addText(side.verdict, cx + cw / 2, vy, {
              size: 38,
              color: toneColor(side.verdict_tone || sTone),
              align: 'center',
              maxWidth: cw - 70,
            });
            if (side.circled) {
              addCircle(cx + cw / 2, vy - 12, Math.min(cw * 0.44, 310), 36, {
                color: INK.accent,
                width: 5.8,
                weightOverride: 0.32,
              });
            }
          }

          if (sIdx === 0) {
            addArrow(rx - 28, ry + 20, rx + 28, ry + 20, {
              color: INK.accent,
              width: 7.5,
              head: 20,
              shaftWeight: 0.12,
            });
          }
        });
      }
    }

    // 3. ERASE MYTHS (Myth Boxes -> Felt Eraser Wipes & Stamps -> Truth Card)
    else if (sc.template === 'erase_myths') {
      const myths = vis.myths || [];
      const mh = Math.min(138, Math.floor(540 / Math.max(1, myths.length)) - 22);
      const stepM = mh + 26;
      const startY = ry - 250;

      myths.forEach((m, mi) => {
        if (typeof m === 'object') setLineHint(m);
        const gid = `${sc.id}_myth_${mi}`;
        const my = startY + mi * stepM;
        const mText = typeof m === 'string' ? m : m.text;
        addBox(rx - 795, my, 965, mh, {
          color: INK.dark,
          eraseGroup: gid,
          fill: paperFill(0.62),
        });
        addText(mText, rx - 755, my + mh * 0.60, {
          size: 40,
          color: INK.dark,
          eraseGroup: gid,
          maxWidth: 890,
        });
      });

      if (vis.erase_line_id) {
        setLineHint({ line_id: vis.erase_line_id });
      }

      myths.forEach((m, mi) => {
        const gid = `${sc.id}_myth_${mi}`;
        const my = startY + mi * stepM + mh * 0.5;
        const leftX = rx - 780, rightX = rx + 150;
        if (mi % 2 === 0) addEraserSweep(gid, leftX, my, rightX, my);
        else addEraserSweep(gid, rightX, my, leftX, my);

        const stamp = typeof m === 'object' && m.stamp ? m.stamp : 'WIPED ✓';
        addText(stamp, rx - 312, my + 12, {
          size: 38,
          color: INK.accent,
          align: 'center',
          maxWidth: 820,
        });
      });

      const tc = vis.truth_card || { title: 'The Real Way' };
      setLineHint(tc);
      const tx = rx + 215, ty = ry - 250, tw = 580, th = 575;
      const tcTone = tc.tone || 'primary';

      addBox(tx, ty, tw, th, {
        color: toneColor(tcTone),
        width: 7.8,
        fill: toneFill(tcTone, 0.065),
      });
      addText(tc.title, tx + tw / 2, ty + 82, {
        size: 48,
        color: toneColor(tcTone),
        align: 'center',
        maxWidth: tw - 54,
      });
      if (tc.subtitle) {
        addText(tc.subtitle, tx + tw / 2, ty + 145, {
          size: 38,
          color: INK.dark,
          align: 'center',
          maxWidth: tw - 54,
        });
      }
      if (Array.isArray(tc.bullets) && tc.bullets.length) {
        tc.bullets.slice(0, 4).forEach((b, bi) => {
          const by = ty + 225 + bi * 68;
          addCheck(tx + 54, by - 12, 28, { color: INK.accent });
          addText(typeof b === 'string' ? b : b.text, tx + 98, by, {
            size: 36,
            color: INK.dark,
            maxWidth: tw - 124,
          });
        });
      } else {
        addCheck(tx + tw / 2, ty + 295, 84, {
          color: INK.accent,
          width: 11.5,
        });
      }
      if (tc.footer) {
        addText(tc.footer, tx + tw / 2, ty + th - 52, {
          size: 40,
          color: INK.accent,
          align: 'center',
          maxWidth: tw - 54,
        });
      }
    }

    // 4. CONCEPT GRID (2..6 numbered concept cards)
    else if (sc.template === 'concept_grid') {
      const cards = vis.cards || [];
      const n = cards.length;
      const gCols = vis.columns || (n <= 2 ? 2 : (n === 3 ? 3 : (n === 4 ? 2 : 3)));
      const gRows = Math.ceil(n / gCols);
      const gapX = 36, gapY = 36;
      const totalW = 1590;
      const cardW = (totalW - (gCols - 1) * gapX) / gCols;
      const cardH = gRows === 1 ? 515 : 275;
      const startX = rx - totalW / 2;
      const startY = gRows === 1 ? ry - 245 : ry - 265;

      cards.forEach((card, ci) => {
        setLineHint(card);
        const r = Math.floor(ci / gCols);
        const c = ci % gCols;
        const cx = startX + c * (cardW + gapX);
        const cy = startY + r * (cardH + gapY);
        const cTone = card.tone || (ci % 2 === 0 ? 'primary' : 'accent');

        addBox(cx, cy, cardW, cardH, {
          color: toneColor(cTone),
          width: 6.8,
          fill: toneFill(cTone, 0.055),
        });

        const badge = card.badge !== undefined ? String(card.badge) : String(ci + 1);
        addCircle(cx + 62, cy + 66, 34, 34, {
          color: toneColor(cTone),
          width: 6,
          weightOverride: 0.16,
        });
        addText(badge, cx + 62, cy + 80, {
          size: 40,
          color: toneColor(cTone),
          align: 'center',
          maxWidth: 54,
          weightOverride: 0.14,
        });
        addText(card.title, cx + 114, cy + 80, {
          size: gCols === 3 ? 40 : 46,
          color: INK.dark,
          maxWidth: cardW - 138,
        });

        const lines = card.lines || [];
        const lineStartY = gRows === 1 ? cy + 168 : cy + 148;
        const lineStep = gRows === 1 ? 66 : 50;
        lines.slice(0, gRows === 1 ? 4 : 2).forEach((ln, li) => {
          addText(ln, cx + 44, lineStartY + li * lineStep, {
            size: gCols === 3 ? 32 : 35,
            color: INK.dark,
            maxWidth: cardW - 84,
          });
        });

        if (card.highlight) {
          addText(card.highlight, cx + 44, cy + cardH - 34, {
            size: gCols === 3 ? 33 : 37,
            color: toneColor(cTone),
            maxWidth: cardW - 84,
          });
        }
      });
    }

    // 5. CODE / FORMULA ANATOMY (either pinned HTML diagram + callouts, or top code box + bottom callouts)
    else if (sc.template === 'code_anatomy') {
      const callouts = vis.callouts || [];

      if (vis.media && vis.media.asset_id) {
        const mediaOnRight = vis.side === 'right';
        const cardX = mediaOnRight ? rx + 405 : rx - 405;
        const cardY = ry + 15;
        addPinCard({
          assetId: vis.media.asset_id,
          x: cardX,
          y: cardY,
          w: 780,
          h: 455,
          rot: mediaOnRight ? 0.9 : -0.9,
          revealAt: reg.timed.start + 0.50,
          sceneStart: reg.timed.start,
          sceneEnd: sEnd,
          forceContain: vis.media.fit ? vis.media.fit === 'contain' : true,
        });
        if (vis.media.caption) {
          setLineHint(vis.media);
          addText(vis.media.caption, cardX, cardY + 275, {
            size: 36,
            color: INK.primary,
            align: 'center',
            maxWidth: 750,
          });
        }

        const cx = mediaOnRight ? rx - 795 : rx + 35;
        const cw = 760;
        const ch = Math.min(182, Math.floor(560 / Math.max(1, callouts.length)) - 18);
        const stepY = ch + 22;
        callouts.forEach((co, ci) => {
          setLineHint(co);
          const cy = ry - 255 + ci * stepY;
          const cTone = co.tone || (ci % 2 === 0 ? 'primary' : 'accent');
          addBox(cx, cy, cw, ch, {
            color: toneColor(cTone),
            width: 6.8,
            fill: toneFill(cTone, 0.06),
          });
          addText(co.title, cx + 36, cy + 54, {
            size: 40,
            color: toneColor(cTone),
            maxWidth: cw - 72,
          });
          (co.lines || []).slice(0, 2).forEach((ln, li) => {
            addText(ln, cx + 36, cy + 104 + li * 42, {
              size: 33,
              color: INK.dark,
              mono: Boolean(co.mono),
              maxWidth: cw - 72,
            });
          });
        });
      } else {
        // Top Code/Formula Banner + Bottom Callout Cards
        const codeLines = vis.code_lines || [];
        const codeBoxH = codeLines.length >= 3 ? 245 : 210;
        setLineHint(vis);

        addBox(rx - 790, ry - 265, 1580, codeBoxH, {
          color: INK.dark,
          width: 7,
          fill: paperFill(0.84),
        });
        if (vis.header_label) {
          addText(vis.header_label, rx - 750, ry - 218, {
            size: 29,
            color: INK.primary,
            maxWidth: 1480,
          });
        }
        codeLines.slice(0, 3).forEach((cl, li) => {
          const lineObj = typeof cl === 'string' ? { text: cl } : cl;
          setLineHint(lineObj);
          const ly = ry - (vis.header_label ? 158 : 175) + li * 58;
          addText(lineObj.text, rx - 740, ly, {
            size: codeLines.length >= 3 ? 37 : 42,
            color: toneColor(lineObj.tone, li === 0 ? 'dark' : 'accent'),
            mono: lineObj.mono !== false,
            maxWidth: 1480,
          });
        });

        const nC = Math.max(1, callouts.length);
        const gap = 34;
        const cardW = (1580 - (nC - 1) * gap) / nC;
        const cardY = ry - 265 + codeBoxH + 48;
        const cardH = (ry + 340) - cardY;

        callouts.forEach((co, ci) => {
          setLineHint(co);
          const cx = rx - 790 + ci * (cardW + gap);
          const cTone = co.tone || (ci % 2 === 0 ? 'primary' : 'accent');

          addArrow(cx + cardW / 2, ry - 265 + codeBoxH + 6, cx + cardW / 2, cardY - 6, {
            color: toneColor(cTone),
            width: 6.5,
            head: 18,
            shaftWeight: 0.12,
          });
          addBox(cx, cardY, cardW, cardH, {
            color: toneColor(cTone),
            width: 6.8,
            fill: toneFill(cTone, 0.06),
          });
          addText(co.title, cx + cardW / 2, cardY + 58, {
            size: 39,
            color: toneColor(cTone),
            align: 'center',
            maxWidth: cardW - 48,
          });
          (co.lines || []).slice(0, 3).forEach((ln, li) => {
            addText(ln, cx + 34, cardY + 122 + li * 54, {
              size: 34,
              color: INK.dark,
              maxWidth: cardW - 68,
            });
          });
          if (co.highlight) {
            addText(co.highlight, cx + cardW / 2, cardY + cardH - 34, {
              size: 35,
              color: toneColor(cTone),
              align: 'center',
              maxWidth: cardW - 56,
            });
          }
        });
      }
    }

    // 6. PIPELINE FLOW / HUB ARCHITECTURE
    else if (sc.template === 'pipeline_flow') {
      if (vis.media && vis.media.asset_id) {
        addPinCard({
          assetId: vis.media.asset_id,
          x: rx,
          y: ry - 95,
          w: 760,
          h: 425,
          rot: 0.6,
          revealAt: reg.timed.start + 0.50,
          sceneStart: reg.timed.start,
          sceneEnd: sEnd,
        });
        if (vis.left_node) {
          setLineHint(vis.left_node);
          addText(vis.left_node.title, rx - 605, ry - 115, {
            size: 42,
            color: toneColor(vis.left_node.tone, 'accent'),
            align: 'center',
            maxWidth: 370,
          });
          if (vis.left_node.subtitle) {
            addText(vis.left_node.subtitle, rx - 605, ry - 64, {
              size: 34,
              color: INK.dark,
              align: 'center',
              maxWidth: 370,
            });
          }
          addArrow(rx - 445, ry - 92, rx - 392, ry - 92, {
            color: INK.primary,
            width: 6.8,
            head: 18,
            shaftWeight: 0.12,
          });
        }
        if (vis.media.caption) {
          setLineHint(vis.media);
          addText(vis.media.caption, rx, ry + 158, {
            size: 40,
            color: INK.primary,
            align: 'center',
            maxWidth: 780,
          });
        }
        if (vis.right_node) {
          setLineHint(vis.right_node);
          addArrow(rx + 392, ry - 92, rx + 445, ry - 92, {
            color: INK.primary,
            width: 6.8,
            head: 18,
            shaftWeight: 0.12,
          });
          addText(vis.right_node.title, rx + 605, ry - 115, {
            size: 42,
            color: toneColor(vis.right_node.tone, 'dark'),
            align: 'center',
            maxWidth: 370,
          });
          if (vis.right_node.subtitle) {
            addText(vis.right_node.subtitle, rx + 605, ry - 64, {
              size: 34,
              color: INK.accent,
              align: 'center',
              maxWidth: 370,
            });
          }
        }

        const bCards = vis.bottom_cards || [];
        if (bCards.length) {
          const gap = 36;
          const bw = (1580 - (bCards.length - 1) * gap) / bCards.length;
          bCards.forEach((bc, bi) => {
            setLineHint(bc);
            const bx = rx - 790 + bi * (bw + gap);
            const bTone = bc.tone || (bi === 0 ? 'accent' : 'primary');
            addBox(bx, ry + 205, bw, 132, {
              color: toneColor(bTone),
              width: 6.8,
              fill: toneFill(bTone, 0.06),
            });
            addText(bc.title, bx + bw / 2, ry + (bc.subtitle ? 260 : 282), {
              size: 38,
              color: toneColor(bTone),
              align: 'center',
              maxWidth: bw - 48,
            });
            if (bc.subtitle) {
              addText(bc.subtitle, bx + bw / 2, ry + 308, {
                size: 32,
                color: INK.dark,
                align: 'center',
                maxWidth: bw - 48,
              });
            }
          });
        }
      } else {
        // Pure Whiteboard Multi-Node Pipeline
        const nodes = vis.nodes || [];
        const arrowGap = 58;
        const nw = (1580 - (nodes.length - 1) * arrowGap) / Math.max(1, nodes.length);
        const ny = ry - 225;
        const nh = vis.takeaway ? 320 : 440;

        nodes.forEach((nd, ni) => {
          setLineHint(nd);
          const nx = rx - 790 + ni * (nw + arrowGap);
          const nTone = nd.tone || (ni === nodes.length - 1 ? 'accent' : (ni % 2 === 0 ? 'dark' : 'primary'));

          addBox(nx, ny, nw, nh, {
            color: toneColor(nTone),
            width: 7,
            fill: toneFill(nTone, 0.06),
          });
          const badge = nd.badge || String(ni + 1);
          addCircle(nx + nw / 2, ny + 64, 32, 32, {
            color: toneColor(nTone),
            width: 5.8,
            weightOverride: 0.16,
          });
          addText(badge, nx + nw / 2, ny + 77, {
            size: 36,
            color: toneColor(nTone),
            align: 'center',
            maxWidth: 50,
            weightOverride: 0.14,
          });
          addText(nd.title, nx + nw / 2, ny + 152, {
            size: nodes.length >= 4 ? 36 : 41,
            color: INK.dark,
            align: 'center',
            maxWidth: nw - 36,
          });
          if (nd.subtitle) {
            addText(nd.subtitle, nx + nw / 2, ny + 212, {
              size: 31,
              color: toneColor(nTone),
              align: 'center',
              maxWidth: nw - 36,
            });
          }
          if (nd.detail) {
            addText(nd.detail, nx + nw / 2, ny + 266, {
              size: 29,
              color: INK.dark,
              align: 'center',
              maxWidth: nw - 36,
            });
          }

          if (ni < nodes.length - 1) {
            addArrow(nx + nw + 8, ny + nh / 2, nx + nw + arrowGap - 8, ny + nh / 2, {
              color: INK.primary,
              width: 7.5,
              head: 18,
              shaftWeight: 0.12,
            });
          }
        });

        if (vis.takeaway && vis.takeaway.text) {
          setLineHint(vis.takeaway);
          addBox(rx - 790, ry + 148, 1580, 165, {
            color: INK.accent,
            width: 7.5,
            fill: toneFill('accent', 0.075),
          });
          addText(vis.takeaway.text, rx, ry + 244, {
            size: 44,
            color: INK.dark,
            align: 'center',
            maxWidth: 1480,
          });
          if (vis.takeaway.circled) {
            addCircle(rx, ry + 230, 680, 56, {
              color: INK.accent,
              width: 6,
              weightOverride: 0.36,
            });
          }
        }
      }
    }

    // 7. LIVE CLIP SHOWCASE (Magnet-pinned video clip + synced badges)
    else if (sc.template === 'live_clip_showcase') {
      const clipCfg = vis.clip || {};
      const clipOnLeft = vis.side === 'left';
      const cardX = clipOnLeft ? rx - 355 : rx + 355;
      const cardY = ry + 18;
      const colX = clipOnLeft ? rx + 145 : rx - 795;
      const colW = 640;

      addPinCard({
        assetId: clipCfg.asset_id,
        x: cardX,
        y: cardY,
        w: 870,
        h: 495,
        rot: clipOnLeft ? -1.0 : 1.0,
        revealAt: reg.timed.start + 0.50,
        sceneStart: reg.timed.start,
        sceneEnd: sEnd,
        clipStartOffset: clipCfg.start_offset !== undefined ? clipCfg.start_offset : 1.0,
      });

      if (clipCfg.label) {
        setLineHint(clipCfg);
        addText(clipCfg.label, cardX, cardY - 270, {
          size: 38,
          color: INK.accent,
          align: 'center',
          maxWidth: 850,
        });
      }
      if (clipCfg.caption) {
        setLineHint(clipCfg);
        addText(clipCfg.caption, cardX, cardY + 295, {
          size: 35,
          color: INK.primary,
          align: 'center',
          maxWidth: 850,
        });
      }

      if (vis.intro_box) {
        const ib = vis.intro_box;
        setLineHint(ib);
        addBox(colX, ry - 255, colW, 165, {
          color: INK.primary,
          width: 7,
          fill: toneFill('primary', 0.06),
        });
        addText(ib.title, colX + colW / 2, ry - 182, {
          size: 42,
          color: INK.primary,
          align: 'center',
          maxWidth: colW - 48,
        });
        if (ib.subtitle) {
          addText(ib.subtitle, colX + colW / 2, ry - 122, {
            size: 34,
            color: INK.dark,
            align: 'center',
            maxWidth: colW - 48,
          });
        }
      }

      const pills = vis.pills || [];
      const pw = (colW - 24) / 2;
      pills.slice(0, 4).forEach((p, pi) => {
        if (typeof p === 'object') setLineHint(p);
        const px = colX + (pi % 2) * (pw + 24);
        const py = ry - 52 + Math.floor(pi / 2) * 112;
        const pText = typeof p === 'string' ? p : p.text;
        const pTone = (typeof p === 'object' && p.tone) || (pi === pills.length - 1 ? 'accent' : 'primary');
        addBox(px, py, pw, 90, {
          color: toneColor(pTone),
          width: 6.2,
          fill: paperFill(0.86),
        });
        addText(pText, px + pw / 2, py + 58, {
          size: 35,
          color: toneColor(pTone),
          align: 'center',
          maxWidth: pw - 30,
        });
      });

      if (vis.footer_box && vis.footer_box.text) {
        setLineHint(vis.footer_box);
        addBox(colX, ry + 195, colW, 130, {
          color: INK.accent,
          width: 7.5,
          fill: toneFill('accent', 0.085),
        });
        addText(vis.footer_box.text, colX + colW / 2, ry + 272, {
          size: 38,
          color: INK.accent,
          align: 'center',
          maxWidth: colW - 44,
        });
      }
    }

    // 8. SCORECARD TABLE / CHEAT-SHEET MATRIX
    else if (sc.template === 'scorecard_table') {
      const headers = vis.headers || [];
      const rowsData = vis.rows || [];
      const hasMedia = vis.media && vis.media.asset_id;
      const tx = hasMedia ? rx + 40 : rx - 790;
      const tw = hasMedia ? 755 : 1580;
      const ty = ry - 255;
      const th = vis.takeaway ? 445 : 570;

      if (hasMedia) {
        addPinCard({
          assetId: vis.media.asset_id,
          x: rx - 405,
          y: ry + 20,
          w: 775,
          h: 465,
          rot: -1.0,
          revealAt: reg.timed.start + 0.50,
          sceneStart: reg.timed.start,
          sceneEnd: sEnd,
          forceContain: true,
        });
      }

      const headH = 82;
      const rowH = (th - headH) / Math.max(1, rowsData.length);
      if (rowsData.length && typeof rowsData[0] === 'object' && !Array.isArray(rowsData[0])) {
        setLineHint(rowsData[0]);
      }

      const tableBox = addBox(tx, ty, tw, th, {
        color: INK.dark,
        width: 7,
        fill: paperFill(0.82),
      });
      const headerTint = {
        kind: 'fillRect',
        x: tx + 4,
        y: ty + 4,
        w: tw - 8,
        h: headH - 4,
        fill: toneFill('primary', 0.09),
        t0: 0,
        t1: 0.4,
        layer: 'under',
        eraseGroup: null,
      };
      ITEMS.push(headerTint);
      const headerLine = addStroke([[tx, ty + headH], [tx + tw, ty + headH]], {
        color: INK.dark,
        width: 5.5,
        weightOverride: 0.14,
      });
      BOX_FILL_LINKS.push({ fillItem: headerTint, firstEdge: tableBox.firstEdge, lastEdge: headerLine });

      const colW = tw / headers.length;
      headers.forEach((hText, hi) => {
        const hx = tx + hi * colW;
        if (hi > 0) {
          addStroke([[hx, ty], [hx, ty + th]], {
            color: toneFill('dark', 0.22),
            width: 3.5,
            layer: 'under',
            weightOverride: 0.07,
          });
        }
        addText(hText, hx + colW / 2, ty + 54, {
          size: headers.length >= 4 ? 34 : 38,
          color: hi === headers.length - 1 ? INK.accent : INK.primary,
          align: 'center',
          maxWidth: colW - 28,
        });
      });

      rowsData.forEach((rItem, ri) => {
        if (typeof rItem === 'object' && !Array.isArray(rItem)) setLineHint(rItem);
        const cells = Array.isArray(rItem) ? rItem : (rItem.cells || []);
        const ryTop = ty + headH + ri * rowH;
        if (ri > 0) {
          addStroke([[tx + 10, ryTop], [tx + tw - 10, ryTop]], {
            color: toneFill('dark', 0.18),
            width: 3.2,
            layer: 'under',
            weightOverride: 0.07,
          });
        }
        cells.forEach((cellText, ci) => {
          const s = String(cellText);
          let cColor = ci === 0 ? INK.dark : INK.primary;
          if (s.startsWith('★') || s.includes('Best') || s.includes('Built')) cColor = INK.accent;
          else if (s.startsWith('✗') || s.startsWith('Avoid') || s.startsWith('Slow')) cColor = toneFill('dark', 0.7);
          addText(s, tx + ci * colW + colW / 2, ryTop + rowH * 0.60, {
            size: headers.length >= 4 ? 33 : 36,
            color: cColor,
            align: 'center',
            maxWidth: colW - 30,
          });
        });
      });

      if (vis.takeaway && vis.takeaway.text) {
        setLineHint(vis.takeaway);
        addBox(tx, ty + th + 26, tw, 108, {
          color: INK.accent,
          width: 6.8,
          fill: toneFill('accent', 0.08),
        });
        addText(vis.takeaway.text, tx + tw / 2, ty + th + 92, {
          size: 38,
          color: INK.dark,
          align: 'center',
          maxWidth: tw - 60,
        });
      }
    }

    // Bespoke annotations in region-local coordinates (x -800..800, y -320..420): the
    // whole drawing of a `freeform` scene, or additions to any template.
    (sc.annotations || []).forEach((ann) => {
      setLineHint(ann);
      const aColor = toneColor(ann.tone, 'accent');
      const stroke = ann.width ? { width: ann.width } : {};
      if (ann.kind === 'box') {
        addBox(rx + (ann.x || 0), ry + (ann.y || 0), ann.w || 300, ann.h || 120, {
          color: aColor,
          ...stroke,
          ...(ann.fill ? { fill: toneFill(ann.fill, 0.07) } : {}),
        });
      } else if (ann.kind === 'text') {
        addText(ann.text || '', rx + (ann.x || 0), ry + (ann.y || 0), {
          size: ann.size || 38,
          color: aColor,
          align: ann.align || 'left',
          maxWidth: ann.w || 700,
          mono: Boolean(ann.mono),
        });
      } else if (ann.kind === 'arrow') {
        addArrow(
          rx + (ann.x || 0),
          ry + (ann.y || 0),
          rx + (ann.x2 || 100),
          ry + (ann.y2 || 0),
          { color: aColor, curve: ann.curve || 0, ...stroke }
        );
      } else if (ann.kind === 'path' && (ann.points || []).length >= 2) {
        addStroke(ann.points.map(([px, py]) => [rx + px, ry + py]), {
          color: aColor,
          dashed: Boolean(ann.dashed),
          ...stroke,
        });
      } else if (ann.kind === 'check' || ann.kind === 'cross') {
        (ann.kind === 'check' ? addCheck : addCross)(rx + (ann.x || 0), ry + (ann.y || 0), ann.size || 40, {
          color: toneColor(ann.tone, ann.kind === 'check' ? 'primary' : 'accent'),
        });
      } else if (ann.kind === 'card') {
        const line = (reg.timed.lines || []).find(ln => ln.id === ann.line_id);
        addPinCard({
          assetId: ann.asset_id,
          x: rx + (ann.x || 0),
          y: ry + (ann.y || 0),
          w: ann.w || 600,
          h: ann.h || 340,
          rot: ann.rot !== undefined ? ann.rot : -1.1,
          revealAt: line ? line.start : reg.timed.start + 0.5,
          sceneStart: reg.timed.start,
          sceneEnd: sEnd,
          clipStartOffset: ann.clip_start !== undefined ? ann.clip_start : 0.9,
        });
      } else if (ann.kind === 'circle') {
        addCircle(rx + (ann.x || 0), ry + (ann.y || 0), ann.rx || 120, ann.ry || 60, { color: aColor });
      } else if (ann.kind === 'strike') {
        addStroke(
          [[rx + (ann.x || 0), ry + (ann.y || 0)], [rx + (ann.x2 || 200), ry + (ann.y2 || 0)]],
          { color: aColor, width: 9 }
        );
      }
    });

    // Finalize single-pen sequential timing for this region!
    const regionOps = currentOpsQueue;
    currentOpsQueue = null;
    scheduleRegionQueue(regionOps, regDrawStart, regDrawEnd, regionLines);

    // Connector arrow leading camera to next region (strictly inside inter-scene transition gap!)
    if (idx < REGIONS.length - 1) {
      const nxt = REGIONS[idx + 1];
      const connOps = [];
      currentOpsQueue = connOps;
      currentLineBucket = null;
      const sameRow = Math.abs(nxt.y - ry) < 100;
      if (sameRow) {
        addArrow(rx + 830, ry + 30, nxt.x - 835, nxt.y + 30, {
          color: INK.primary,
          width: 8,
          layer: 'under',
        });
      } else {
        addArrow(rx - 180, ry + 420, nxt.x + 220, nxt.y - 455, {
          color: INK.accent,
          width: 16,
          head: 52,
          layer: 'under',
        });
      }
      currentOpsQueue = null;
      serializeOpsInWindow(connOps, nxt.timed.start - 0.50, nxt.timed.start + 0.16);
    }
  });

  // Finale Full-Board Center Banner (serialized 1-by-1 after pullStart!)
  if (plan.finale && plan.finale.banner) {
    const bannerW = Math.min(boardWidth * 0.72, 3760);
    const bannerH = 490;
    const bx = fullCenterX, by = fullBannerY;

    const finaleOps = [];
    currentOpsQueue = finaleOps;
    currentLineBucket = null;

    addBox(bx - bannerW / 2, by - bannerH / 2, bannerW, bannerH, {
      color: INK.accent,
      width: 24,
      overshoot: 28,
      layer: 'over',
      fill: paperFill(0.96),
    });
    addText(plan.finale.banner, bx, by + 34, {
      size: 104,
      color: INK.dark,
      align: 'center',
      layer: 'over',
      maxWidth: bannerW - 240,
    });
    addCircle(bx, by + 6, bannerW * 0.47, bannerH * 0.43, {
      color: INK.accent,
      width: 20,
      layer: 'over',
      weightOverride: 0.45,
    });

    currentOpsQueue = null;
    serializeOpsInWindow(finaleOps, pullStart + 0.45, Math.max(pullStart + 1.8, totalSeconds - 0.45));
  }

  // Sync every box fillRect fade-in to its serialized 4-edge strokes
  for (const link of BOX_FILL_LINKS) {
    link.fillItem.t0 = link.firstEdge.t0;
    link.fillItem.t1 = link.lastEdge.t1;
  }

  // Expose schedule summary for automated single-pen invariant tests
  window.WHITEBOARD_SCHEDULE = {
    penIntervals: ITEMS
      .filter(it => it.kind === 'path' || it.kind === 'text')
      .map(it => ({ kind: it.kind, t0: it.t0, t1: it.t1 })),
    eraserIntervals: ERASERS.map(er => ({ kind: 'eraser', t0: er.t0, t1: er.t1 })),
  };

  // =========================================================================
  // DETERMINISTIC FRAME RENDERER
  // =========================================================================
  const bgCanvas = document.getElementById('board-bg');
  const bgCtx = bgCanvas.getContext('2d');
  const overCanvas = document.getElementById('ink-over');
  const overCtx = overCanvas.getContext('2d');
  const bgPattern = bgCtx.createPattern(bgTile, 'repeat');
  const badgeTextEl = document.getElementById('scene-badge-text');
  const progressEl = document.getElementById('progress');

  function groupAlpha(eraseGroup, t) {
    if (!eraseGroup) return 1.0;
    let a = 1.0;
    for (const er of ERASERS) {
      if (er.eraseGroup === eraseGroup && t > er.t0) {
        const p = smooth((t - er.t0) / Math.max(0.001, er.t1 - er.t0));
        a = Math.min(a, 1.0 - p * 0.91);
      }
    }
    return a;
  }

  function drawItems(ctx, layerName, t, activeTips) {
    for (const item of ITEMS) {
      if (item.layer !== layerName || t < item.t0) continue;
      const gAlpha = groupAlpha(item.eraseGroup, t);

      if (item.kind === 'fillRect') {
        const p = smooth((t - item.t0) / Math.max(0.05, item.t1 - item.t0));
        ctx.save();
        ctx.globalAlpha = p * gAlpha;
        ctx.fillStyle = item.fill;
        ctx.fillRect(item.x, item.y, item.w, item.h);
        ctx.restore();
        continue;
      }

      if (item.kind === 'path') {
        const rawP = (t - item.t0) / Math.max(0.02, item.t1 - item.t0);
        const p = rawP >= 1 ? 1 : handCurve(rawP);
        const targetDist = p * item.geom.total;
        const { pts, cum } = item.geom;

        ctx.save();
        ctx.globalAlpha = 0.94 * gAlpha;
        ctx.strokeStyle = item.color;
        ctx.lineWidth = item.width;
        ctx.lineCap = 'round';
        ctx.lineJoin = 'round';
        if (item.dashed) ctx.setLineDash([16, 12]);
        ctx.beginPath();
        ctx.moveTo(pts[0][0], pts[0][1]);

        let tipX = pts[0][0], tipY = pts[0][1];
        for (let i = 1; i < pts.length; i++) {
          if (cum[i] <= targetDist) {
            ctx.lineTo(pts[i][0], pts[i][1]);
            tipX = pts[i][0];
            tipY = pts[i][1];
          } else {
            const seg = cum[i] - cum[i - 1];
            const rem = seg > 0 ? (targetDist - cum[i - 1]) / seg : 0;
            tipX = pts[i - 1][0] + (pts[i][0] - pts[i - 1][0]) * rem;
            tipY = pts[i - 1][1] + (pts[i][1] - pts[i - 1][1]) * rem;
            ctx.lineTo(tipX, tipY);
            break;
          }
        }
        ctx.stroke();

        // Pooled ink start dot inside stroke
        if (!item.dashed) {
          ctx.fillStyle = item.color;
          ctx.beginPath();
          ctx.arc(pts[0][0], pts[0][1], item.width * 0.40, 0, Math.PI * 2);
          ctx.fill();
        }
        ctx.restore();

        if (rawP > 0 && rawP < 1) {
          activeTips.push({ x: tipX, y: tipY, color: item.color });
        }
        continue;
      }

      if (item.kind === 'text') {
        const rawP = (t - item.t0) / Math.max(0.05, item.t1 - item.t0);
        const p = rawP >= 1 ? 1 : handCurve(rawP);

        ctx.save();
        ctx.globalAlpha = 0.96 * gAlpha;
        const family = item.mono
          ? DESIGN.monoFont
          : DESIGN.font;

        let fontSize = item.size;
        ctx.font = `${item.weight} ${fontSize}px ${family}`;
        let measured = ctx.measureText(item.text).width;
        if (item.maxWidth && measured > item.maxWidth) {
          fontSize = Math.max(22, Math.floor(fontSize * (item.maxWidth / measured)));
          ctx.font = `${item.weight} ${fontSize}px ${family}`;
          measured = ctx.measureText(item.text).width;
        }

        ctx.fillStyle = item.color;
        ctx.textAlign = item.align;
        ctx.textBaseline = 'alphabetic';

        const tw = measured + 20;
        let leftX = item.x;
        if (item.align === 'center') leftX = item.x - tw / 2;
        else if (item.align === 'right') leftX = item.x - tw;

        ctx.translate(item.x, item.y);
        ctx.rotate(item.jitterRot);
        ctx.translate(-item.x, -item.y);

        if (p < 1) {
          ctx.beginPath();
          ctx.rect(leftX - 8, item.y - fontSize * 1.25, tw * p + 12, fontSize * 1.75);
          ctx.clip();
        }
        ctx.fillText(item.text, item.x, item.y);
        ctx.restore();

        if (rawP > 0 && rawP < 1) {
          const nibX = leftX + tw * p;
          const nibY = item.y - fontSize * 0.28 + Math.sin(p * 28) * 5;
          activeTips.push({ x: nibX, y: nibY, color: item.color });
        }
      }
    }
  }

  function drawFloatingMarker(ctx, tipX, tipY, color) {
    ctx.save();
    ctx.translate(tipX, tipY);
    ctx.rotate(-0.62);

    ctx.fillStyle = 'rgba(25, 28, 35, 0.16)';
    ctx.beginPath();
    ctx.roundRect(14, 18, 150, 26, 12);
    ctx.fill();

    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.lineTo(18, -7);
    ctx.lineTo(18, 7);
    ctx.closePath();
    ctx.fill();

    ctx.beginPath();
    ctx.roundRect(16, -11, 22, 22, 4);
    ctx.fill();

    ctx.fillStyle = '#ffffff';
    ctx.strokeStyle = '#23262c';
    ctx.lineWidth = 2.5;
    ctx.beginPath();
    ctx.roundRect(36, -13, 112, 26, 6);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = color;
    ctx.fillRect(54, -12, 14, 24);
    ctx.beginPath();
    ctx.roundRect(136, -13, 22, 26, 5);
    ctx.fill();
    ctx.restore();
  }

  function drawFeltEraser(ctx, x, y) {
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(-0.12);
    ctx.fillStyle = 'rgba(25, 28, 35, 0.22)';
    ctx.beginPath();
    ctx.roundRect(-62, -24, 148, 76, 14);
    ctx.fill();
    ctx.fillStyle = '#383d47';
    ctx.beginPath();
    ctx.roundRect(-70, -30, 140, 68, 12);
    ctx.fill();
    ctx.fillStyle = '#ece9e1';
    ctx.strokeStyle = '#23262c';
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.roundRect(-70, -36, 140, 52, 12);
    ctx.fill();
    ctx.stroke();
    ctx.restore();
  }

  const allClips = PIN_CARDS.filter(c => c.videoObj).map(c => c.videoObj);
  window.sceneReady = Promise.all([
    document.fonts.ready,
    ...[...document.images].map(img => img.decode()),
    ...(window.MOTION_VIDEO
      ? allClips.map(({ clip, video }) => window.MOTION_VIDEO.load(video, clip))
      : []),
  ]);

  window.renderFrame = async function(seconds) {
    await window.sceneReady;
    const t = clamp(seconds, 0, totalSeconds);
    const cam = cameraAt(t);

    const cxScreen = 960;
    const cyScreen = 508;

    // Layer 1: Board grain + under-strokes
    bgCtx.save();
    bgCtx.clearRect(0, 0, 1920, 1080);
    const grad = bgCtx.createRadialGradient(960, 460, 120, 960, 540, 1180);
    grad.addColorStop(0, shade(DESIGN.board, 0.25));
    grad.addColorStop(1, shade(DESIGN.board, -0.05));
    bgCtx.fillStyle = grad;
    bgCtx.fillRect(0, 0, 1920, 1080);

    bgCtx.translate(cxScreen, cyScreen);
    bgCtx.scale(cam.z, cam.z);
    bgCtx.translate(-cam.x, -cam.y);

    bgCtx.globalAlpha = 0.85;
    bgCtx.fillStyle = bgPattern;
    bgCtx.fillRect(cam.x - 1250 / cam.z, cam.y - 720 / cam.z, 2500 / cam.z, 1440 / cam.z);
    bgCtx.globalAlpha = 1;

    bgCtx.strokeStyle = DESIGN.frame;
    bgCtx.lineWidth = 22;
    bgCtx.strokeRect(boardLeft, boardTop, boardWidth, boardHeight);

    const activeTips = [];
    drawItems(bgCtx, 'under', t, activeTips);
    bgCtx.restore();

    // Layer 2: CSS DOM #world for crisp pinned cards & paused video seeks
    worldEl.style.transform = `translate(${cxScreen}px, ${cyScreen}px) scale(${cam.z}) translate(${-cam.x}px, ${-cam.y}px)`;

    for (const pc of PIN_CARDS) {
      const dropP = smooth((t - pc.revealAt) / 0.52);
      pc.card.style.opacity = dropP;
      const lift = (1 - dropP) * 26;
      pc.card.style.transform = `translateY(${-lift}px) scale(${0.94 + 0.06 * dropP}) rotate(${pc.rot}deg)`;

      if (pc.videoObj) {
        const { clip, video } = pc.videoObj;
        const local = t - clip.sceneStart - (clip.start || 0);
        const inScene = t >= clip.sceneStart && t < clip.sceneEnd;
        const active = inScene && local >= 0 && local < clip.duration;
        video.style.visibility = active ? 'visible' : 'hidden';
        if (pc.afterImg) {
          pc.afterImg.style.visibility = ((inScene && local >= clip.duration) || t >= clip.sceneEnd) ? 'visible' : 'hidden';
        }
        if (active && window.MOTION_VIDEO) {
          await window.MOTION_VIDEO.seek(video, (clip.in || 0) + local);
        }
      }
    }

    // Layer 3: Top annotation Canvas, strictly ONE floating dry-erase marker (or felt eraser) & glossy sheen
    overCtx.save();
    overCtx.clearRect(0, 0, 1920, 1080);
    overCtx.translate(cxScreen, cyScreen);
    overCtx.scale(cam.z, cam.z);
    overCtx.translate(-cam.x, -cam.y);

    drawItems(overCtx, 'over', t, activeTips);

    let eraserActive = false;
    for (const er of ERASERS) {
      if (t >= er.t0 && t <= er.t1) {
        eraserActive = true;
        const u = smooth((t - er.t0) / (er.t1 - er.t0));
        const ex = er.x0 + (er.x1 - er.x0) * u;
        const ey = er.y0 + (er.y1 - er.y0) * u + Math.sin(u * Math.PI * 10) * 24;
        drawFeltEraser(overCtx, ex, ey);
        break;
      }
    }

    // Strictly ONE pen drawing at a time!
    if (!eraserActive && activeTips.length > 0) {
      const tip = activeTips[activeTips.length - 1];
      const markerScale = cam.z < 0.45 ? (1 / cam.z) * 0.48 : 1.0;
      overCtx.save();
      overCtx.translate(tip.x, tip.y);
      overCtx.scale(markerScale, markerScale);
      drawFloatingMarker(overCtx, 0, 0, tip.color);
      overCtx.restore();
    }
    overCtx.restore();

    // Drifting diagonal window sheen
    overCtx.save();
    const sheenShift = ((cam.x * 0.35 + cam.y * 0.2) % 2200);
    const sheenGrad = overCtx.createLinearGradient(260 - sheenShift * 0.25, 0, 920 - sheenShift * 0.25, 1080);
    sheenGrad.addColorStop(0.0, 'rgba(255,255,255,0)');
    sheenGrad.addColorStop(0.45, 'rgba(255,255,255,0.11)');
    sheenGrad.addColorStop(0.55, 'rgba(255,255,255,0.14)');
    sheenGrad.addColorStop(1.0, 'rgba(255,255,255,0)');
    overCtx.fillStyle = sheenGrad;
    overCtx.fillRect(0, 0, 1920, 1080);
    overCtx.restore();

    // Update HUD & bottom progress bar (use textContent so literal '<canvas>' tags never parse as HTML)
    if (badgeTextEl) badgeTextEl.textContent = cam.badge;
    if (plan.format === 'duo') {
      const activeLine = (timeline.scenes || [])
        .flatMap(s => s.lines || [])
        .find(l => t >= l.start && t < l.end);
      for (const [id, pill] of Object.entries(speakerNodes)) {
        const isSpeaking = Boolean(activeLine && activeLine.speaker === id);
        const tone = pill.dataset.tone || 'primary';
        pill.classList.toggle('active-accent', isSpeaking && tone === 'accent');
        pill.classList.toggle('active-primary', isSpeaking && tone !== 'accent');
      }
    }
    progressEl.style.width = (100 * t / Math.max(0.1, totalSeconds)).toFixed(3) + '%';
  };

  if (!window.MOTION_DEFER_BOOT) {
    window.renderFrame(0);
  }
})();
