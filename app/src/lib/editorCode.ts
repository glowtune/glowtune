// "Editor" lyrics: a line of the song written as something that looks like
// code. The words stay whole and in order; only brackets, dots and arrows are
// put between them.
import type { TimedLine, TimedWord } from "./lyricKit";

export type Ink = "" | "you" | "fn" | "go" | "love" | "p";
type Part = { t: string; ink: Ink; w: TimedWord };
/** One character: what it is, its column, and when it's typed. */
export type Key = { ch: string; ink: Ink; at: number; t: number };
export type Row = {
  /** The line it belongs to, and its number in the margin ("" for the rest of a long line). */
  i: number;
  no: string;
  keys: Key[];
  /** When its first character is typed, and when the line's last word ends. */
  t0: number;
  end: number;
  last: boolean;
  /** How often this line was sung before. */
  again: number;
};

const set = (s: string) => new Set(s.split(" "));
const YOU = set(
  "i me my mine myself you your yours he him his she her hers it its we us our they them their who u ya i'm im you're youre he's hes she's shes we're they're i'll i've i'd tu main mera meri mere tera teri tere mainu tenu",
);
const LOVE = set("love heart die kill hate hating forever blood fire cry dil pyaar ishq jaan");
const GO = set(
  "call run give take tell say said talk get got go going gone come came put make made need want feel know see look money time night",
);
const JOIN = set("and or but if when while cause because so then for");
const ARROW = set("that like than till until");
/** Wrap before the row gets longer than this. */
const WRAP = 24;

/** What reads as one letter (a Gurmukhi vowel sign stays with its letter). */
const letters = new Intl.Segmenter(undefined, { granularity: "grapheme" });

/** The word in lower case without the punctuation around it. */
export const bare = (w: string) =>
  w
    .toLowerCase()
    .replace(/’/g, "'")
    .replace(/^[^\p{L}\p{M}\p{N}']+|[^\p{L}\p{M}\p{N}']+$/gu, "") || w;

function write(words: TimedWord[]): Part[][] {
  const out: Part[][] = [[]];
  let depth = 0,
    col = 0;
  const put = (t: string, ink: Ink, w: TimedWord) => {
    if (t) out[out.length - 1].push({ t, ink, w });
    col += t.length;
  };
  words.forEach((w, k) => {
    const x = bare(w.text),
      more = k + 1 < words.length;
    put(x, LOVE.has(x) ? "love" : YOU.has(x) ? "you" : GO.has(x) ? "go" : JOIN.has(x) ? "" : k % 3 === 1 ? "fn" : "", w);
    if (!more) return put(k ? ")".repeat(depth) + ";" : "();", "p", w);
    const opens = JOIN.has(x) || GO.has(x) || (!YOU.has(x) && k % 3 === 0);
    let sep = ".";
    if (ARROW.has(x)) sep = " => ";
    else if (/[,;:]$/.test(w.text)) sep = depth ? ", " : ".";
    else if (opens && depth < 3) {
      sep = "(";
      depth++;
    }
    if (col <= WRAP || sep === " => ") return put(sep, "p", w);
    // A long line goes on in the next row, a little further in.
    if (sep !== ".") put(sep.trimEnd(), "p", w);
    out.push([]);
    col = 0;
    put(sep === "." ? "   ." : "   ", "p", w);
  });
  return out;
}

export function buildCode(lines: TimedLine[]): Row[] {
  const rows: Row[] = [],
    sung = new Map<string, number>();
  let no = 0;
  for (const line of lines) {
    if (!line.words.length) continue;
    const key = line.text.toLowerCase(),
      again = sung.get(key) ?? 0;
    sung.set(key, again + 1);
    no++;
    const parts = write(line.words);
    parts.forEach((row, r) => {
      const keys: Key[] = [];
      for (const p of row) {
        const chars = Array.from(letters.segment(p.t), (q) => q.segment),
          d = (p.w.t1 - p.w.t0) * 0.82;
        chars.forEach((ch, k) => {
          const u = k / chars.length;
          // The word is typed first, the sign after it at the very end.
          keys.push({ ch, ink: p.ink, at: keys.length, t: p.w.t0 + d * (p.ink === "p" ? 0.85 + 0.15 * u : 0.85 * u) });
        });
      }
      rows.push({
        i: line.i,
        no: r ? "" : String(no),
        keys,
        t0: keys[0].t,
        end: line.words[line.words.length - 1].t1,
        last: r === parts.length - 1,
        again: r ? 0 : again,
      });
    });
  }
  return rows;
}

/** The last row that has started, -1 before the first. */
export function rowAt(rows: Row[], t: number) {
  let a = 0,
    b = rows.length;
  while (a < b) {
    const m = (a + b) >> 1;
    if (rows[m].t0 <= t) a = m + 1;
    else b = m;
  }
  return a - 1;
}
