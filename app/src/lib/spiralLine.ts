// "Spiral" lyrics: where everything goes. The whole song is one long line of
// type (measured in ems), wound onto a smooth oval spiral. The curve itself
// never changes, so where a letter sits only depends on how far along the
// line it is from the place being sung (`Curve`).
import type { TimedLine } from "./lyricKit";

/** Each turn inwards is about half the size of the one before. */
const TURN = 0.52;
const B = Math.log(TURN) / (2 * Math.PI);
/** The oval's height (half) and the type's size, in units of the picture's height. */
export const R0 = 0.335,
  E0 = 0.096;
/** How far the line is drawn (radians): the bottom is 0, + is what's to come. */
export const PAST = -3.6,
  AHEAD = 11;

/** One letter (or a whole word of a script whose letters join): its middle and width on the line. */
export type Letter = { ch: string; at: number; w: number; t0: number; t1: number };
export type Song = { letters: Letter[]; keys: [number, number][]; lines: { t0: number; mid: number }[] };

/** Letters of these scripts change shape next to each other: never cut a word up. */
const JOINED = /[\p{Script=Arabic}\p{Script=Syriac}\p{Script=Mongolian}\p{Script=Nko}]/u;
const pieces = new Intl.Segmenter(undefined, { granularity: "grapheme" });
export const cut = (word: string) => (JOINED.test(word) ? [word] : [...pieces.segment(word)].map((s) => s.segment));

/** The song laid out on one line. `width`: a text's width in ems. */
export function setSong(lines: TimedLine[], width: (text: string) => number): Song {
  const letters: Letter[] = [],
    keys: [number, number][] = [[0, -2.5]],
    starts: Song["lines"] = [];
  // Times only ever go up here: two words on the same moment (or out of
  // order) must not send the view back.
  const key = (t: number, at: number) => {
    const last = keys[keys.length - 1];
    keys.push([Math.max(t, last[0] + 0.01), at]);
  };
  let at = 0;
  for (const l of lines) {
    if (!l.words.length) continue;
    const from = at;
    l.words.forEach((w, k) => {
      const a = at;
      let pre = "";
      for (const ch of cut(w.text)) {
        const x0 = width(pre),
          x1 = width(pre + ch);
        letters.push({ ch, at: a + (x0 + x1) / 2, w: x1 - x0, t0: w.t0, t1: w.t1 });
        pre += ch;
      }
      at = a + width(w.text);
      if (!k || w.t0 > keys[keys.length - 1][0] + 0.02) key(w.t0, a);
      key(w.t1, at);
      at += 0.27;
    });
    starts.push({ t0: l.words[0].t0, mid: (from + at - 0.27) / 2 });
    at += 0.88;
  }
  key(keys[keys.length - 1][0] + 6, at + 2);
  return { letters, keys, lines: starts };
}

/** The place being sung at `t` (seconds), word by word. */
export function placeAt(keys: Song["keys"], t: number) {
  let a = 0,
    b = keys.length;
  while (a < b) {
    const m = (a + b) >> 1;
    if (keys[m][0] <= t) a = m + 1;
    else b = m;
  }
  if (!a) return keys[0][1];
  if (a >= keys.length) return keys[keys.length - 1][1];
  const p = keys[a - 1],
    q = keys[a];
  return p[1] + ((q[1] - p[1]) * (t - p[0])) / (q[0] - p[0]);
}

const EVEN = Array.from({ length: 25 }, (_, i) => Math.exp(-(((i - 12) / 6) ** 2)));
const SUM = EVEN.reduce((a, b) => a + b);
/** The view's place at `t`: a slow, even glide past the words. */
export const viewAt = (keys: Song["keys"], t: number) => EVEN.reduce((s, w, i) => s + w * placeAt(keys, t + (i - 12) * 0.075), 0) / SUM;
/** Without motion: the middle of the line being sung. */
export function lineView(lines: Song["lines"], t: number) {
  let mid = lines[0]?.mid ?? 0;
  for (const l of lines) if (l.t0 <= t) mid = l.mid;
  return mid;
}

/** The first letter at or after `pos`. */
export function firstFrom(letters: Letter[], pos: number) {
  let a = 0,
    b = letters.length;
  while (a < b) {
    const m = (a + b) >> 1;
    if (letters[m].at < pos) a = m + 1;
    else b = m;
  }
  return a;
}

/** A spot on the spiral: place (picture heights, from its middle), direction, size of an em, angle. */
export type Spot = { x: number; y: number; a: number; em: number; th: number };
export type Curve = { min: number; max: number; at(ems: number, out: Spot): Spot };

const STEP = 0.05;
/** The spiral, `wide` times wider than high, with type `size` times the normal. */
export function curve(wide: number, size = 1): Curve {
  const point = (th: number): [number, number] => {
    const a = Math.PI / 2 - th,
      r = R0 * Math.exp(B * th);
    return [Math.cos(a) * r * wide, Math.sin(a) * r];
  };
  const e = (th: number) => E0 * size * Math.exp(B * th);
  // Turn needed for one em of type; letters stand a little further apart where it bends.
  const per = (th: number) => {
    const h = 0.03,
      [x0, y0] = point(th - h),
      [x1, y1] = point(th),
      [x2, y2] = point(th + h);
    let bend = Math.abs(Math.atan2(y2 - y1, x2 - x1) - Math.atan2(y1 - y0, x1 - x0));
    bend = Math.min(bend, 2 * Math.PI - bend);
    const long = Math.hypot(x2 - x1, y2 - y1),
      speed = Math.hypot(x2 - x0, y2 - y0) / (2 * h);
    return (e(th) * (1 + (0.8 * bend * e(th)) / long)) / speed;
  };
  const walk = (dir: 1 | -1, end: number) => {
    const list: Spot[] = [];
    let th = 0;
    for (;;) {
      const [x, y] = point(th),
        [x2, y2] = point(th + 0.01);
      list.push({ x, y, a: Math.atan2(y2 - y, x2 - x), em: e(th), th });
      if (dir * th >= dir * end) return list;
      th += dir * STEP * per(th + (dir * STEP * per(th)) / 2);
    }
  };
  const ahead = walk(1, AHEAD),
    past = walk(-1, PAST);
  const spots = [...past.slice(1).reverse(), ...ahead],
    zero = past.length - 1;
  return {
    min: -zero * STEP,
    max: (ahead.length - 1) * STEP,
    at(ems, out) {
      const f = Math.min(spots.length - 1.001, Math.max(0, ems / STEP + zero)),
        i = Math.floor(f),
        k = f - i,
        p = spots[i],
        q = spots[i + 1];
      let turn = q.a - p.a;
      if (turn > Math.PI) turn -= 2 * Math.PI;
      if (turn < -Math.PI) turn += 2 * Math.PI;
      out.x = p.x + (q.x - p.x) * k;
      out.y = p.y + (q.y - p.y) * k;
      out.a = p.a + turn * k;
      out.em = p.em + (q.em - p.em) * k;
      out.th = p.th + (q.th - p.th) * k;
      return out;
    },
  };
}

/**
 * How big the picture is for a lyrics box (`h`: the picture's height) and how
 * wide the oval. The turn being sung and the one inside it fit the box; what's
 * been sung runs out over its top and left edge, fading.
 */
export function fitBox(w: number, h: number) {
  const wide = Math.min(1.86, Math.max(1.15, ((w / h) * 0.68 - 0.1) / 0.62));
  return { wide, h: Math.min(h / 0.68, w / (0.62 * wide + 0.1)) };
}
/** The spiral's middle in the box, in picture heights from the box's middle. */
export const MIDDLE = (wide: number) => ({ x: 0.03 * wide, y: -0.06 });
