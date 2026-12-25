// Where every word of the "Graph" lyrics goes. Pure numbers, no drawing:
// GraphLyrics.svelte draws what this returns.
//
// The layout (main words on a wandering line, small words hanging off them on
// thin threads, the next line growing out of the last word) is adapted from
// LyricalStudio (https://github.com/arijit-debug/LyricalStudio),
// Copyright (c) 2026 LyricalStudio contributors, MIT License. See
// THIRD-PARTY-NOTICES.md.
import type { TimedLine } from "./lyricKit";

export type Pt = { x: number; y: number };
export type Bez = [Pt, Pt, Pt, Pt];
type Box = { l: number; t: number; r: number; b: number };
/** A word: its point, its type size, and (for a small one) who it hangs off. */
export type Node = { text: string; x: number; y: number; f: number; leaf: boolean; par: number; t0: number };
/** A thread, drawn from `t0` over `d` seconds; `L` is its length. */
export type Edge = { pts: Bez; w: number; hair: boolean; t0: number; d: number; L: number };
export type Placed = {
  n: Node[];
  e: Edge[];
  b: Box;
  /** How much the line was shrunk to fit. */
  s: number;
  /** Words in the album's lively colour. */
  lit: Set<number>;
  tone: 0 | 1;
  start: number;
  /** When the singing stops, if a long break follows (else Infinity). */
  rest: number;
  last: number;
};
export type Move = { t: number; x: number; y: number; w: number };
export type Graph = { placed: Placed[]; moves: Move[] };

const SMALL = new Set(
  "a an the to of in on at by for from with into onto my your his her our their its and or but so as if is am are was were be been i i'm it it's me we you you're that this just all up out them who".split(" "),
);
const clean = (s: string) => s.toLowerCase().replace(/[^\p{L}']/gu, "");
const hyp = Math.hypot;
function hash(s: string) {
  let h = 2166136261;
  for (const ch of s) h = Math.imul(h ^ ch.charCodeAt(0), 16777619);
  return h >>> 0;
}
function rng(a: number) {
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

type Spot = Omit<Node, "t0">;
/** `width(text, px)`: how wide a word is, in capitals. */
type Measure = (text: string, px: number) => number;
type Room = { W: number; H: number; big: number };

function layout(words: string[], seed: number, rowW: number, width: Measure, { W, big }: Room) {
  const r = rng(seed ^ 0x2545f491),
    ampK = 0.55 + r() * 0.45;
  let walk = (r() * 2 - 1) * 0.8;
  const sm = big * 0.42,
    gap = W * 0.045,
    amp = big * 0.72;
  const row = amp * 2 + big * 2 + sm * 2.6 + 14;
  const leaf = words.map((w, i) => i < words.length - 1 && SMALL.has(clean(w)));
  const par = words.map((_, i) => {
    for (let j = i; j < words.length; j++) if (!leaf[j]) return j;
    return i;
  });
  const n: Spot[] = words.map((w, i) => ({ text: w.toUpperCase(), x: 0, y: 0, f: leaf[i] ? sm : big, leaf: leaf[i], par: par[i] }));
  // How far the small words of `i` reach out to its left.
  const reach = (i: number) => words.reduce((a, w, j) => (leaf[j] && par[j] === i ? a + width(w, sm) + sm * 1.5 : a), 0);
  let x = 0,
    rows = 0,
    k = 0,
    inRow = 0,
    prev = -1;
  words.forEach((w, i) => {
    if (leaf[i]) return;
    const l = reach(i);
    if (prev < 0) x = l;
    else {
      const g = gap * (0.6 + r() * 1.1),
        nx = x + Math.max(width(words[prev], big) + 10 + g, l + g);
      if (inRow && nx + width(w, big) > rowW) {
        rows++;
        inRow = 0;
        x = l + r() * W * 0.12;
      } else x = nx;
    }
    if (k) walk = Math.max(-1, Math.min(1, walk + (r() * 2 - 1) * 1.1));
    n[i].x = x;
    n[i].y = rows * row + amp * ampK * walk;
    prev = i;
    k++;
    inRow++;
  });
  words.forEach((_, i) => {
    if (!leaf[i]) return;
    const sib = words.map((_, j) => j).filter((j) => leaf[j] && par[j] === par[i]),
      o = sib.indexOf(i),
      p = n[par[i]];
    let dx = 0;
    for (let q = sib.length - 1; q >= o; q--) dx += width(words[sib[q]], sm) + sm * 1.5;
    n[i].x = p.x - dx;
    n[i].y = p.y + big * 0.72 + (o % 2) * sm * 1.3;
  });
  const b: Box = { l: 1e9, t: 1e9, r: -1e9, b: -1e9 };
  for (const q of n) {
    b.l = Math.min(b.l, q.x - 8);
    b.r = Math.max(b.r, q.x + 10 + width(q.text, q.f));
    b.t = Math.min(b.t, q.leaf ? q.y - 8 : q.y - 10 - q.f);
    b.b = Math.max(b.b, q.leaf ? q.y + 4 + q.f : q.y + 8);
  }
  return { n, b, rows: rows + 1 };
}

/** The number of rows that lets the words be biggest in the room there is. */
function fit(words: string[], seed: number, width: Measure, room: Room) {
  const aw = room.W * 0.86,
    ah = room.H * (room.H < 340 ? 0.86 : 0.62);
  let best: (ReturnType<typeof layout> & { s: number }) | undefined;
  for (const f of [1e9, 2.2, 1.7, 1.35, 1.05, 0.8]) {
    const l = layout(words, seed, aw * f, width, room);
    const s = Math.min(1, aw / (l.b.r - l.b.l), ah / (l.b.b - l.b.t));
    if (!best || s > best.s + 0.02 || (Math.abs(s - best.s) <= 0.02 && l.rows < best.rows)) best = { ...l, s };
  }
  return best!;
}

/** Bends a random amount to either side; a wrap swings round like a branch. */
function curve(a: Pt, b: Pt, r: () => number, bend: number): Bez {
  if (b.y - a.y > Math.abs(b.x - a.x) * 0.2 && b.x < a.x) {
    const m = (a.y + b.y) / 2,
      s = 70 + r() * 140;
    return [a, { x: a.x + s, y: m + (r() - 0.5) * 60 }, { x: b.x - s, y: m + (r() - 0.5) * 60 }, b];
  }
  const dx = b.x - a.x,
    dy = b.y - a.y,
    L = hyp(dx, dy) || 1,
    nx = -dy / L,
    ny = dx / L;
  const t1 = 0.15 + r() * 0.3,
    t2 = 0.55 + r() * 0.3,
    b1 = (r() * 2 - 1) * L * bend,
    b2 = (r() * 2 - 1) * L * bend;
  return [a, { x: a.x + dx * t1 + nx * b1, y: a.y + dy * t1 + ny * b1 }, { x: a.x + dx * t2 + nx * b2, y: a.y + dy * t2 + ny * b2 }, b];
}
function curveLen(p: Bez) {
  let L = 0,
    q = p[0];
  for (let i = 1; i <= 24; i++) {
    const t = i / 24,
      u = 1 - t;
    const at = (k: "x" | "y") => u * u * u * p[0][k] + 3 * u * u * t * p[1][k] + 3 * u * t * t * p[2][k] + t * t * t * p[3][k];
    const x = at("x"),
      y = at("y");
    L += hyp(x - q.x, y - q.y);
    q = { x, y };
  }
  return L * 1.01;
}

/** A break this long after the singing (s) lets the line rest. */
const BREAK = 5;

/**
 * The whole song as one graph, in a box of `W` x `H`, plus where the view
 * should be at each word. Lines without words (breaks) are left out.
 */
export function buildGraph(lines: TimedLine[], song: string, width: Measure, room: Room): Graph {
  const { W, H } = room;
  const songSeed = hash(song),
    placed: Placed[] = [],
    moves: Move[] = [];
  for (const line of lines) {
    if (!line.words.length) continue;
    const words = line.words.map((w) => w.text),
      seed = (songSeed ^ hash(line.text) ^ Math.imul(line.i, 977)) >>> 0,
      t = fit(words, seed, width, room),
      prev = placed.at(-1),
      r = rng(seed ^ 0x9e3779b9);
    let ox = 0,
      oy = 0;
    if (prev) {
      const w = (t.b.r - t.b.l) * t.s,
        mid = (prev.b.l + prev.b.r) / 2,
        sh = (r() < 0.5 ? -1 : 1) * W * (0.05 + r() * 0.26);
      const lx = Math.min(prev.b.r - W * 0.1, Math.max(prev.b.l + W * 0.1 - w, mid + sh - w / 2));
      ox = lx - t.b.l * t.s;
      oy = prev.b.b + H * 0.05 * (0.6 + r()) - t.b.t * t.s;
    }
    const n: Node[] = t.n.map((q, i) => ({ ...q, x: ox + q.x * t.s, y: oy + q.y * t.s, f: q.f * t.s, t0: line.words[i].t0 }));
    const b: Box = { l: ox + t.b.l * t.s, t: oy + t.b.t * t.s, r: ox + t.b.r * t.s, b: oy + t.b.b * t.s };
    const trunk = n.map((q, i) => (q.leaf ? -1 : i)).filter((i) => i >= 0);
    const lit = new Set<number>(),
      pool = trunk.slice();
    for (let q = Math.max(1, Math.round(words.length * 0.24)); q-- && pool.length; ) lit.add(pool.splice(Math.floor(r() * pool.length), 1)[0]);
    const er = rng(seed ^ 0x6a09e667),
      e: Edge[] = [];
    const add = (pts: Bez, w: number, hair: boolean, t0: number, d: number) => e.push({ pts, w, hair, t0, d, L: curveLen(pts) });
    if (prev) add(curve(prev.n[prev.last], n[trunk[0]], er, 0.4), 3 * t.s, false, n[trunk[0]].t0 - 0.12, 0.7);
    n.forEach((q, i) => {
      if (q.leaf) {
        const p = n[q.par];
        add([p, p, q, q], 1.5 * t.s, true, Math.max(q.t0, p.t0), 0.45);
        return;
      }
      const j = trunk[trunk.indexOf(i) - 1];
      if (j !== undefined) add(curve(n[j], q, er, 0.25), 3 * t.s, false, q.t0 - 0.08, 0.5);
    });
    // A long break after the line before this one: it rests meanwhile.
    if (prev && line.start - prev.rest < BREAK) prev.rest = Infinity;
    placed.push({ n, b, s: t.s, e, lit, tone: (placed.length % 2) as 0 | 1, start: line.start, rest: line.words[line.words.length - 1].t1 + 1.5, last: trunk[trunk.length - 1] });
    // The view: the line in the middle, drifting toward the newest word.
    const cx = W / 2 - (b.l + b.r) / 2,
      cy = H / 2 - (b.t + b.b) / 2,
      slack = Math.max(0, (W * 0.9 - (b.r - b.l)) / 2);
    n.forEach((q, i) => {
      const d = Math.max(-slack, Math.min(slack, (W / 2 - (cx + q.x)) * 0.3));
      moves.push({ t: q.t0, x: cx + d, y: cy, w: i ? 4.2 : 7.5 });
    });
  }
  return { placed, moves };
}

const spring = (x: number, w: number) => (x <= 0 ? 0 : 1 - (1 + w * x) * Math.exp(-w * x));

/** Where the view is at `t`: every move so far, each settling on its own spring. */
export function cameraAt(moves: Move[], t: number, still = false): Pt {
  if (!moves.length) return { x: 0, y: 0 };
  let lo = 0,
    hi = moves.length;
  while (lo < hi) {
    const m = (lo + hi) >> 1;
    if (moves[m].t > t) hi = m;
    else lo = m + 1;
  }
  const i = Math.max(1, lo);
  if (still) return moves[i - 1];
  const j = Math.max(0, i - 14);
  let { x, y } = moves[j];
  for (let k = j + 1; k < i; k++) {
    const s = spring(t - moves[k].t, moves[k].w);
    x += (moves[k].x - moves[k - 1].x) * s;
    y += (moves[k].y - moves[k - 1].y) * s;
  }
  return { x, y };
}

/** The line on show at `t`: the last one that has started (-1 before the first). */
export function lineAt(placed: Placed[], t: number) {
  let lo = 0,
    hi = placed.length;
  while (lo < hi) {
    const m = (lo + hi) >> 1;
    if (placed[m].start - 0.15 > t) hi = m;
    else lo = m + 1;
  }
  return lo - 1;
}
