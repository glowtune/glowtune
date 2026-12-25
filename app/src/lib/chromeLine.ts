// "Chrome" lyrics, the layout: a line of words set in as few rows as keep it
// big, and when each line comes and goes. No drawing here.

export type Rows = { k: number; rows: number[][]; widths: number[] };

/** Words into rows no wider than `most`. */
function wrap(w: number[], gap: number, most: number): number[][] {
  const rows: number[][] = [];
  let x = Infinity;
  w.forEach((v, i) => {
    if (x + gap + v > most) {
      rows.push([]);
      x = -gap;
    }
    rows[rows.length - 1].push(i);
    x += gap + v;
  });
  return rows;
}

/**
 * `w` = each word's width, `gap` between words and `row` = a row's height, all
 * at the size the words were made. `k` is the size to draw at: up to `want`,
 * smaller when the box (`W` x `H`) asks for it. Another row is only taken when
 * it makes the words clearly bigger.
 */
export function setLine(w: number[], gap: number, row: number, W: number, H: number, want: number): Rows {
  const width = (r: number[]) => r.reduce((s, i) => s + w[i], 0) + gap * (r.length - 1);
  let best: Rows = { k: 0, rows: [], widths: [] };
  if (!w.length) return best;
  for (let n = 1; n <= Math.min(3, w.length); n++) {
    // The narrowest measure that still gives n rows: even rows, no lone last word.
    let a = Math.max(...w),
      b = width(w.map((_, i) => i));
    for (let s = 0; s < 24; s++) {
      const m = (a + b) / 2;
      if (wrap(w, gap, m).length <= n) b = m;
      else a = m;
    }
    const rows = wrap(w, gap, b + 1e-6),
      widths = rows.map(width),
      k = Math.min(want, W / Math.max(...widths), H / (rows.length * row));
    if (k > best.k * (n > 1 ? 1.22 : 1)) best = { k, rows, widths };
  }
  return best;
}

export type Span = { from: number; to: number };

/** When a line is on show: from a moment before its first word (after the last
 *  line's end) until the next one comes, or a while after it in a break. */
export function spans(lines: { t0: number; t1: number }[], early = 0.7, stay = 2.4): Span[] {
  const from = lines.map((l, i) => Math.min(l.t0, Math.max(i ? lines[i - 1].t1 + 0.05 : -Infinity, l.t0 - early)));
  return lines.map((l, i) => ({ from: from[i], to: Math.max(from[i], Math.min(from[i + 1] ?? Infinity, l.t1 + stay)) }));
}
