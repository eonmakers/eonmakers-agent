// The science, with no drawing and no page. Runs in Node too, so it can be tested alone.
// A forest is a grid. Every square has its own fixed number from 0 to 1 and holds a tree when that number
// is below the density, so raising the density only ever adds trees. Fire moves to trees directly above,
// below, left and right. (Site percolation on a square grid: on an endless grid the jump is at 59.27%.)
(function (root) {
  function random(seed) {
    let a = seed >>> 0;
    return () => {
      a = (a + 0x6d2b79f5) | 0;
      let x = Math.imul(a ^ (a >>> 15), 1 | a);
      x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
      return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
    };
  }
  /** `clearing(i)` marks squares that never hold a tree, such as the ground under a button. */
  function forest(cols, rows, density, seed, clearing) {
    const r = random(seed);
    const luck = Float32Array.from({ length: cols * rows }, (_, i) => r() + (clearing?.(i) ? 2 : 0));
    return { cols, rows, luck, tree: Uint8Array.from(luck, (v) => (v < density ? 1 : 0)) };
  }
  function plant(f, density) {
    for (let i = 0; i < f.luck.length; i++) f.tree[i] = f.luck[i] < density ? 1 : 0;
  }
  /** Squares fire can reach from square i. Wind carries sparks over one empty square to the right. */
  function near(f, i, wind) {
    const x = i % f.cols, out = [];
    if (x > 0) out.push(i - 1);
    if (x < f.cols - 1) out.push(i + 1);
    if (i >= f.cols) out.push(i - f.cols);
    if (i < f.cols * (f.rows - 1)) out.push(i + f.cols);
    if (wind && x < f.cols - 2) out.push(i + 2);
    return out;
  }
  /** The whole fire at once: a list of steps, each a list of squares that catch fire together. */
  function burn(f, start, wind) {
    if (!f.tree[start]) return [];
    const seen = new Uint8Array(f.tree.length), steps = [[start]];
    seen[start] = 1;
    for (let edge = steps[0]; edge.length; ) {
      const next = [];
      for (const i of edge) for (const j of near(f, i, wind)) if (f.tree[j] && !seen[j]) { seen[j] = 1; next.push(j); }
      if (next.length) steps.push(next);
      edge = next;
    }
    return steps;
  }
  const count = (f) => f.tree.reduce((a, b) => a + b, 0);
  /** The share of trees lost when one tree, picked by the seed, is struck. */
  function trial(cols, rows, density, seed) {
    const f = forest(cols, rows, density, seed), trees = [...f.tree.keys()].filter((i) => f.tree[i]);
    if (!trees.length) return 0;
    const start = trees[Math.floor(random(seed ^ 0x5bd1e995)() * trees.length)];
    return burn(f, start).flat().length / trees.length;
  }
  /** Fewest trees to cut so fire from `start` cannot reach a square next to `home` (a minimum vertex cut). */
  function fewestCuts(f, start, home) {
    const n = f.tree.length, goal = new Set(home.flatMap((h) => near(f, h)).filter((i) => f.tree[i]));
    if (goal.has(start)) return Infinity;
    const flow = new Map(), has = (a, b) => flow.get(a * 2 * n + b) || 0;
    const add = (a, b, v) => flow.set(a * 2 * n + b, has(a, b) + v);
    const room = (a, b) => {
      const ia = a >> 1, ib = b >> 1;
      let cap = 0;
      if (ia === ib) cap = a % 2 === 0 && b % 2 === 1 ? (ia === start ? 99 : 1) : 0;
      else if (a % 2 === 1 && b % 2 === 0 && f.tree[ia] && f.tree[ib]) cap = 99;
      return cap - has(a, b);
    };
    for (let total = 0; total < 30; total++) {
      const from = new Map([[start * 2, -1]]), queue = [start * 2];
      let end = -1;
      while (queue.length && end < 0) {
        const a = queue.shift();
        if (a % 2 === 1 && goal.has(a >> 1)) { end = a; break; }
        const next = [a ^ 1, ...near(f, a >> 1).map((j) => j * 2 + (a % 2 === 1 ? 0 : 1))];
        for (const b of next) if (!from.has(b) && room(a, b) > 0) { from.set(b, a); queue.push(b); }
      }
      if (end < 0) return total;
      for (let b = end; from.get(b) >= 0; b = from.get(b)) { add(from.get(b), b, 1); add(b, from.get(b), -1); }
    }
    return Infinity;
  }
  /** A puzzle whose best answer is exactly `cuts` trees. The seed that worked is returned with it. */
  function puzzle(cols, rows, cuts, seed, home, clearing) {
    for (let k = 0; k < 4000; k++) {
      const f = forest(cols, rows, 0.61 + cuts * 0.02, seed + k * 7919, clearing);
      for (const h of home) f.tree[h] = 0;
      const far = [...f.tree.keys()].filter((i) => f.tree[i] && i % cols > 0 && i % cols < cols - 1 &&
        Math.hypot((i % cols) - (home[0] % cols), Math.floor(i / cols) - Math.floor(home[0] / cols)) > Math.max(cols, rows) * 0.42);
      if (!far.length) continue;
      const start = far[Math.floor(random(seed + k)() * far.length)];
      if (fewestCuts(f, start, home) === cuts) return { f, start };
    }
    return null;
  }
  root.Fire = { random, forest, plant, near, burn, count, trial, fewestCuts, puzzle };
})(globalThis);
