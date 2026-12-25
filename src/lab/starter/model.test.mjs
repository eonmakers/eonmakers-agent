// The model alone, without a page: node --test
import assert from 'node:assert/strict';
import test from 'node:test';
import './model.js';
const F = globalThis.Fire;

test('a few more trees turn a small fire into a giant one', () => {
  const mean = (p) => Array.from({ length: 60 }, (_, i) => F.trial(80, 80, p, i + 1)).reduce((a, b) => a + b) / 60;
  assert.ok(mean(0.5) < 0.05 && mean(0.68) > 0.85);
});
test('more trees only add trees, and clearings stay empty', () => {
  const f = F.forest(30, 20, 0.4, 9, (i) => i < 30), was = [...f.tree];
  F.plant(f, 0.7);
  assert.ok(was.every((t, i) => !t || f.tree[i]) && f.tree.slice(0, 30).every((t) => !t) && F.count(f) > 300);
});
test('puzzles have the promised answer', () => {
  const home = [10 * 28 + 14];
  for (const n of [1, 2, 3]) {
    const p = F.puzzle(28, 18, n, 5, home);
    assert.equal(F.fewestCuts(p.f, p.start, home), n);
  }
});
