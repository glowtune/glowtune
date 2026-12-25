// node --test scripts/graph-lyrics.test.ts  (run by scripts/check.sh)
import { test } from "node:test";
import assert from "node:assert/strict";
import { buildGraph, cameraAt, lineAt } from "../app/src/lib/graphLayout.ts";

const line = (i: number, start: number, text: string, end = start + 3) => {
  const ws = text ? text.split(" ") : [];
  return { i, text, start, end, words: ws.map((w, k) => ({ text: w, t0: start + k * 0.2, t1: start + k * 0.2 + 0.2 })) };
};
const width = (s: string, px: number) => s.length * px * 0.6;
const room = { W: 1200, H: 600, big: 80 };
const song = [
  line(0, 1, "So I left the porch light on for you"),
  line(1, 4, ""),
  line(2, 14, "Stay"),
  line(3, 16, "We were running out of summer and running out of road"),
  line(4, 19, "the"),
];
const g = buildGraph(song, "a song", width, room);

test("breaks are left out, one word or only small words still work", () => {
  assert.deepEqual(g.placed.map((p) => p.n.length), [9, 1, 11, 1]);
  for (const p of g.placed) for (const q of p.n) assert.ok([q.x, q.y, q.f].every(Number.isFinite));
});

test("every line fits the box and the next one sits below it", () => {
  g.placed.forEach((p, i) => {
    assert.ok(p.b.r - p.b.l <= room.W * 0.86 + 1 && p.b.b - p.b.t <= room.H * 0.62 + 1);
    if (i) assert.ok(p.b.t > g.placed[i - 1].b.b);
  });
});

test("the same song always gives the same graph", () => {
  assert.deepEqual(buildGraph(song, "a song", width, room), g);
});

test("a line rests only when a long break follows", () => {
  assert.notEqual(g.placed[0].rest, Infinity);
  assert.equal(g.placed[1].rest, Infinity);
});

test("the view starts on the first line and ends with the last in the middle", () => {
  assert.equal(lineAt(g.placed, 0), -1);
  assert.equal(lineAt(g.placed, 14.5), 1);
  const cam = cameraAt(g.moves, 60),
    b = g.placed[3].b;
  assert.ok(Math.abs(cam.y + (b.t + b.b) / 2 - room.H / 2) < 1);
  assert.deepEqual(cameraAt([], 3), { x: 0, y: 0 });
});
