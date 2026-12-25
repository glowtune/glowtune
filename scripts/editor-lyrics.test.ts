// node --test scripts/editor-lyrics.test.ts  (run by scripts/check.sh)
import { test } from "node:test";
import assert from "node:assert/strict";
import { bare, buildCode, rowAt } from "../app/src/lib/editorCode.ts";

const line = (i: number, start: number, text: string) => ({
  i,
  text,
  start,
  end: start + 3,
  words: (text ? text.split(" ") : []).map((w, k) => ({ text: w, t0: start + k * 0.2, t1: start + k * 0.2 + 0.2 })),
});
const song = [
  line(0, 1, "So I left the porch light on, for you"),
  line(1, 4, ""),
  line(2, 14, "Stay"),
  line(3, 16, "We were running out of summer and out of road because the night was going to end like that"),
  line(4, 26, "Stay"),
  line(5, 30, "ਮੈਂ ਤੇਰਾ!"),
];
const rows = buildCode(song);
const text = (i: number) =>
  rows
    .filter((r) => r.i === i)
    .map((r) => r.keys.map((k) => k.ch).join(""))
    .join("");

test("every word stays whole and in order, and the brackets close", () => {
  for (const l of song) {
    if (!l.words.length) continue;
    const code = text(l.i);
    let from = 0;
    for (const w of l.words) {
      const at = code.indexOf(bare(w.text), from);
      assert.ok(at >= 0, `${w.text} in ${code}`);
      from = at + bare(w.text).length;
    }
    assert.equal(code.split("(").length, code.split(")").length, code);
    assert.ok(code.endsWith(";"));
  }
});

test("long lines wrap, empty ones are left out, and typing never goes back", () => {
  assert.ok(rows.filter((r) => r.i === 3).length > 1);
  assert.ok(rows.every((r) => r.keys.length < 50));
  assert.ok(!rows.some((r) => r.i === 1));
  let t = 0;
  for (const r of rows)
    for (const k of r.keys) {
      assert.ok(k.t >= t - 1e-9);
      t = k.t;
    }
  assert.deepEqual(rows.filter((r) => r.i === 4).map((r) => r.again), [1]);
});

test("the row for a moment", () => {
  assert.equal(rowAt(rows, 0), -1);
  assert.equal(rows[rowAt(rows, 15)].i, 2);
  assert.equal(rowAt(rows, 1e6), rows.length - 1);
  assert.equal(rowAt([], 5), -1);
});
