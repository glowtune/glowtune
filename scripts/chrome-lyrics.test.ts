// node --test scripts/chrome-lyrics.test.ts  (run by scripts/check.sh)
import { test } from "node:test";
import assert from "node:assert/strict";
import { shapeOf, toEdge } from "../app/src/lib/chromeShape.ts";
import { setLine, spans } from "../app/src/lib/chromeLine.ts";

// A bar 20 px wide in a 60 x 40 picture.
const W = 60,
  H = 40,
  bar = new Float32Array(W * H);
for (let y = 10; y < 30; y++) for (let x = 20; x < 40; x++) bar[y * W + x] = 1;

test("the distance grows from the edge, inside and out", () => {
  const d = toEdge(bar, W, H),
    at = (x: number, y: number) => d[y * W + x];
  assert.equal(at(29, 20), 10);
  assert.equal(at(20, 20), 1);
  assert.equal(at(19, 20), -1);
  assert.equal(at(10, 20), -10);
  assert.ok(Math.abs(at(16, 6) + Math.hypot(4, 4)) < 1e-6);
});

test("the metal is highest in the middle and flat outside, with its points at the corners", () => {
  const { data, tips } = shapeOf(bar, W, H, 60, 8),
    high = (x: number, y: number) => data[(y * W + x) * 2 + 1];
  assert.ok(high(29, 20) > 7.5 && high(29, 20) <= 8);
  assert.ok(high(21, 20) < high(24, 20) && high(24, 20) < high(29, 20));
  assert.equal(high(5, 5), 0);
  assert.equal(tips.length, 3);
  for (const p of tips) assert.ok(Math.min(p.x - 20, 39 - p.x) < 4 || Math.min(p.y - 10, 29 - p.y) < 4);
});

test("an empty picture is no trouble", () => {
  const { data, tips } = shapeOf(new Float32Array(100), 10, 10, 60, 8);
  assert.ok(data.every((v) => Number.isFinite(v)));
  assert.equal(tips.length, 0);
});

test("a short line stays on one row, a long one takes even rows inside the box", () => {
  const short = setLine([200, 150], 40, 180, 1000, 400, 1);
  assert.equal(short.rows.length, 1);
  assert.equal(short.k, 1);
  const w = Array.from({ length: 11 }, (_, i) => 160 + (i % 3) * 90),
    long = setLine(w, 40, 180, 1000, 400, 1);
  assert.ok(long.rows.length > 1);
  assert.deepEqual(long.rows.flat(), w.map((_, i) => i));
  assert.ok(Math.max(...long.widths) * long.k <= 1000.01 && long.rows.length * 180 * long.k <= 400.01);
  assert.ok(Math.min(...long.widths) > Math.max(...long.widths) * 0.5);
  assert.deepEqual(setLine([], 40, 180, 1000, 400, 1).rows, []);
});

test("lines never overlap, and one leaves in a long break", () => {
  const s = spans([
    { t0: 5, t1: 7 },
    { t0: 7.1, t1: 9 },
    { t0: 30, t1: 32 },
  ]);
  assert.deepEqual(s.map((x) => x.from), [4.3, 7.05, 29.3]);
  assert.equal(s[0].to, 7.05);
  assert.equal(s[1].to, 11.4);
});

test("a line that starts as the last one ends comes right then", () => {
  const s = spans([
    { t0: 5, t1: 7 },
    { t0: 7, t1: 9 },
  ]);
  assert.equal(s[0].to, 7);
  assert.equal(s[1].from, 7);
});
