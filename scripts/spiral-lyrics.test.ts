import test from "node:test";
import assert from "node:assert/strict";
import { AHEAD, PAST, curve, cut, firstFrom, fitBox, placeAt, setSong, viewAt, type Spot } from "../app/src/lib/spiralLine.ts";
import type { TimedLine } from "../app/src/lib/lyricKit.ts";

const width = (s: string) => [...s].length * 0.55;
const line = (i: number, start: number, words: [string, number, number][]): TimedLine => ({
  i,
  text: words.map((w) => w[0]).join(" "),
  words: words.map(([text, t0, t1]) => ({ text, t0, t1 })),
  start,
  end: start + 3,
});
const song = [line(0, 1, [["Porch", 1, 1.4], ["light", 1.4, 2]]), line(1, 4, []), line(2, 6, [["Stay", 6, 7]])];
const spot = (): Spot => ({ x: 0, y: 0, a: 0, em: 0, th: 0 });

test("letters follow each other along one line, an empty line adds nothing", () => {
  const s = setSong(song, width);
  assert.equal(s.letters.length, 14);
  s.letters.forEach((l, i) => i && assert.ok(l.at > s.letters[i - 1].at));
  assert.equal(s.lines.length, 2);
});

test("the view only moves forward, also with words on the same moment", () => {
  const s = setSong([line(0, 1, [["a", 1, 1], ["b", 1, 1], ["c", 0.5, 0.6], ["d", 2, 2.2]])], width);
  s.keys.forEach((k, i) => i && assert.ok(k[0] > s.keys[i - 1][0], `key ${i}`));
  let last = -Infinity;
  for (let t = 0; t < 10; t += 0.05) {
    const p = viewAt(s.keys, t);
    assert.ok(Number.isFinite(p) && p >= last - 1e-9);
    last = p;
  }
});

test("the word being sung is where the view is", () => {
  const s = setSong(song, width),
    stay = s.letters.slice(-4);
  const p = placeAt(s.keys, 6.5);
  assert.ok(p > stay[0].at && p < stay[3].at);
  assert.equal(firstFrom(s.letters, p), 12);
});

test("no lyrics: nothing to draw, nothing breaks", () => {
  const s = setSong([], width);
  assert.equal(s.letters.length, 0);
  assert.ok(Number.isFinite(viewAt(s.keys, 3)));
  assert.equal(firstFrom(s.letters, 0), 0);
});

test("joined scripts keep their words whole, others are cut by letter", () => {
  assert.deepEqual(cut("سلام"), ["سلام"]);
  assert.equal(cut("light").length, 5);
  assert.equal(cut("रात").length, 2); // a vowel sign stays with its letter
});

test("the spiral: upright and biggest-but-one at the bottom, shrinking inwards, no collisions", () => {
  for (const wide of [1.15, 1.5, 1.86]) {
    const c = curve(wide),
      at0 = { ...c.at(0, spot()) };
    assert.ok(Math.abs(at0.x) < 1e-6 && at0.y > 0.3 && Math.abs(at0.a) < 0.1);
    assert.ok(c.at(c.max, spot()).th >= AHEAD - 0.1 && c.at(c.min, spot()).th <= PAST + 0.1);
    let p = { ...c.at(c.min, spot()) };
    for (let s = c.min + 0.5; s < c.max; s += 0.5) {
      const q = { ...c.at(s, spot()) };
      assert.ok(q.em < p.em && q.th > p.th);
      // Half an em along the line is never less than that on the curve.
      assert.ok(Math.hypot(q.x - p.x, q.y - p.y) > 0.46 * q.em, `at ${s}`);
      p = q;
    }
  }
});

test("it fits its box, tall or wide", () => {
  for (const [w, h] of [[900, 500], [1600, 500], [500, 900], [300, 240]]) {
    const f = fitBox(w, h);
    assert.ok(f.h * 0.68 <= h + 0.01 && f.h * (0.62 * f.wide + 0.1) <= w + 0.01);
    assert.ok(f.h > 0 && f.wide >= 1.15 && f.wide <= 1.86);
  }
});
