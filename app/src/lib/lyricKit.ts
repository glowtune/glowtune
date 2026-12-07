// Small shared pieces for the canvas lyric styles (Stack, Lens, Poster):
// colours from the song's palette, easing curves, and each line's words with
// the time each is sung.
import type { Line } from "./lyrics.svelte";
import { showLyric } from "./clean";

export type Rgb = [number, number, number];

export const clamp01 = (x: number) => Math.min(1, Math.max(0, x));
export const ease = (x: number) => 1 - Math.pow(1 - clamp01(x), 3);
export const easeInOut = (x: number) => {
  x = clamp01(x);
  return x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2;
};

export function rgb(hex: string): Rgb {
  const n = parseInt(hex.replace("#", "").padEnd(6, "0").slice(0, 6), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}
export const css = (c: Rgb, a = 1) => `rgba(${c[0]},${c[1]},${c[2]},${a})`;
export const mix = (a: Rgb, b: Rgb, k: number): Rgb => [0, 1, 2].map((i) => Math.round(a[i] + (b[i] - a[i]) * k)) as Rgb;
export const WHITE: Rgb = [255, 255, 255];

function toHsl([r, g, b]: Rgb): Rgb {
  (r /= 255), (g /= 255), (b /= 255);
  const max = Math.max(r, g, b),
    min = Math.min(r, g, b);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  const h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, s, l];
}
function fromHsl([h, s, l]: Rgb): Rgb {
  const k = (n: number) => (n + h / 30) % 12;
  const a = s * Math.min(l, 1 - l);
  const f = (n: number) => l - a * Math.max(-1, Math.min(k(n) - 3, 9 - k(n), 1));
  return [Math.round(f(0) * 255), Math.round(f(8) * 255), Math.round(f(4) * 255)];
}
/** The colour with at least `minS` saturation and its lightness held in `l`. */
function lift(hex: string, minS: number, l: [number, number]): Rgb {
  const [h, s, li] = toHsl(rgb(hex));
  return fromHsl([h, Math.max(minS, s), Math.min(l[1], Math.max(l[0], li))]);
}

/**
 * Four colours from the song's palette, lifted so they read on a dark wall
 * (covers are often dark or grey): main (lively), second, deep (dark, for
 * shading) and soft (pale, for text tints).
 */
export function lyricColors(p: string[]) {
  const a = p[0] ?? "#b06bff",
    b = p[1] ?? a,
    c = p[2] ?? b;
  return {
    main: lift(a, 0.55, [0.55, 0.66]),
    second: lift(b, 0.5, [0.6, 0.74]),
    deep: lift(c, 0.4, [0.16, 0.24]),
    soft: lift(a, 0.45, [0.84, 0.9]),
  };
}
export type LyricColors = ReturnType<typeof lyricColors>;

export type TimedWord = { text: string; t0: number; t1: number };
export type TimedLine = { i: number; text: string; words: TimedWord[]; start: number; end: number };

/**
 * Line `i` with each word's time (seconds of song time). Real per-word times
 * when the lyrics have them; otherwise the line's time is spread over its
 * words by length, but never slower than a natural pace (a long gap after a
 * line isn't filled by dragging its words out).
 */
export function timeLine(lines: Line[], i: number, cleanOn: boolean): TimedLine {
  const line = lines[i];
  const start = line.timeMs / 1000;
  const end = (lines[i + 1]?.timeMs ?? line.timeMs + 4000) / 1000;
  const text = showLyric(line.text, cleanOn).trim();
  const ws = text ? text.split(/\s+/) : [];
  const real = line.words?.length === ws.length ? line.words : null;
  const durMs = (end - start) * 1000;
  const sung = Math.min(durMs * 0.86, Math.max(900, ws.length * 420)) / 1000;
  const weights = ws.map((w) => w.length + 1);
  const total = weights.reduce((a, b) => a + b, 0) || 1;
  let acc = 0;
  const words = ws.map((w, k) => {
    const t0 = real ? real[k].timeMs / 1000 : start + (acc / total) * sung;
    acc += weights[k];
    const t1 = real ? (real[k + 1]?.timeMs ?? Math.min(end * 1000, real[k].timeMs + 1500)) / 1000 : start + (acc / total) * sung;
    return { text: w, t0, t1: Math.max(t1, t0 + 0.08) };
  });
  return { i, text, words, start, end };
}

export function rng(seed: number) {
  let s = seed >>> 0 || 1;
  return () => (s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296;
}
export function hash(str: string) {
  let h = 2166136261;
  for (const ch of str) h = Math.imul(h ^ ch.charCodeAt(0), 16777619);
  return h >>> 0;
}

/** The kick envelope: a quick (not instant) rise over ~50 ms, then a long fall. */
export function kickEnvelope(sinceKick: number, strength: number) {
  if (sinceKick < 0) return 0;
  if (sinceKick < 0.05) return strength * Math.sin(((sinceKick / 0.05) * Math.PI) / 2);
  return strength * Math.pow(Math.max(0, 1 - (sinceKick - 0.05) / 0.45), 3);
}
