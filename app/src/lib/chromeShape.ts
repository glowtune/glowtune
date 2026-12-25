// "Chrome" lyrics: a drawn word becomes a rounded metal shape. For every
// pixel: how far it is from the letter's edge, and how high the metal stands
// there. Done once per word, in a worker (chromeWorker.ts).

export type Tip = { x: number; y: number };
export type Shape = { data: Float32Array<ArrayBuffer>; tips: Tip[] };

const FAR = 1e12;

/** Squared distance to the nearest zero of `f`, in place (Felzenszwalb's way). */
function spread(f: Float64Array, w: number, h: number) {
  const m = Math.max(w, h),
    v = new Int32Array(m),
    z = new Float64Array(m + 1),
    a = new Float64Array(m),
    d = new Float64Array(m);
  const one = (n: number) => {
    let k = 0;
    v[0] = 0;
    z[0] = -FAR;
    z[1] = FAR;
    for (let q = 1; q < n; q++) {
      let s: number;
      do {
        const r = v[k];
        s = (a[q] + q * q - a[r] - r * r) / (2 * q - 2 * r);
      } while (s <= z[k] && --k > -1);
      k++;
      v[k] = q;
      z[k] = s;
      z[k + 1] = FAR;
    }
    k = 0;
    for (let q = 0; q < n; q++) {
      while (z[k + 1] < q) k++;
      const r = q - v[k];
      d[q] = r * r + a[v[k]];
    }
  };
  for (let x = 0; x < w; x++) {
    for (let y = 0; y < h; y++) a[y] = f[y * w + x];
    one(h);
    for (let y = 0; y < h; y++) f[y * w + x] = d[y];
  }
  for (let y = 0; y < h; y++) {
    const o = y * w;
    for (let x = 0; x < w; x++) a[x] = f[o + x];
    one(w);
    for (let x = 0; x < w; x++) f[o + x] = d[x];
  }
}

/** Distance to the edge in px: above 0 inside the letters, below 0 outside. */
export function toEdge(alpha: Float32Array, w: number, h: number) {
  const n = w * h,
    inside = new Float64Array(n),
    outside = new Float64Array(n);
  for (let k = 0; k < n; k++) {
    const a = alpha[k];
    if (a >= 1) inside[k] = FAR;
    else if (a <= 0) outside[k] = FAR;
    else {
      const e = 0.5 - a;
      if (e > 0) outside[k] = e * e;
      else inside[k] = e * e;
    }
  }
  spread(outside, w, h);
  spread(inside, w, h);
  const d = new Float32Array(n);
  for (let k = 0; k < n; k++) d[k] = Math.sqrt(inside[k]) - Math.sqrt(outside[k]);
  return d;
}

/** A soft blur (a box, twice), in place. */
function blur(a: Float32Array, w: number, h: number, r: number) {
  r = Math.round(r);
  if (r < 1) return a;
  const t = new Float32Array(a.length),
    q = 1 / (2 * r + 1);
  for (let times = 0; times < 2; times++) {
    for (let y = 0; y < h; y++) {
      const o = y * w;
      let s = 0;
      for (let x = -r; x <= r; x++) s += a[o + Math.min(w - 1, Math.max(0, x))];
      for (let x = 0; x < w; x++) {
        t[o + x] = s * q;
        s += a[o + Math.min(w - 1, x + r + 1)] - a[o + Math.max(0, x - r)];
      }
    }
    for (let x = 0; x < w; x++) {
      let s = 0;
      for (let y = -r; y <= r; y++) s += t[Math.min(h - 1, Math.max(0, y)) * w + x];
      for (let y = 0; y < h; y++) {
        a[y * w + x] = s * q;
        s += t[Math.min(h - 1, y + r + 1) * w + x] - t[Math.max(0, y - r) * w + x];
      }
    }
  }
  return a;
}

/** Sharp points of the letters (little of them around), the sharpest first: the light sparkles there. */
function points(alpha: Float32Array, w: number, h: number, r: number, most: number, apart: number): Tip[] {
  const b = blur(alpha.slice(), w, h, r),
    found: [number, number, number][] = [];
  for (let y = 2; y < h - 2; y += 2)
    for (let x = 2; x < w - 2; x += 2) {
      const k = y * w + x;
      if (alpha[k] > 0.6 && b[k] < 0.42) found.push([b[k], x, y]);
    }
  found.sort((p, q) => p[0] - q[0]);
  const out: Tip[] = [];
  for (const [, x, y] of found) {
    if (out.length >= most) break;
    if (!out.some((q) => Math.hypot(q.x - x, q.y - y) < apart)) out.push({ x, y });
  }
  return out;
}

/**
 * `alpha` 0..1 per pixel, `em` the letters' size in px, `round` how far in from
 * the edge the metal keeps rising. `data` is [distance, height] per pixel.
 */
export function shapeOf(alpha: Float32Array, w: number, h: number, em: number, round: number): Shape {
  const d = toEdge(alpha, w, h),
    z = new Float32Array(w * h);
  for (let i = 0; i < z.length; i++) {
    const u = 1 - Math.min(1, Math.max(0, d[i]) / round);
    z[i] = round * Math.sqrt(Math.max(0, 1 - u * u));
  }
  blur(z, w, h, 1);
  const data = new Float32Array(w * h * 2);
  for (let i = 0; i < z.length; i++) {
    data[i * 2] = d[i];
    data[i * 2 + 1] = z[i];
  }
  return { data, tips: points(alpha, w, h, em * 0.06, 3, em * 0.3) };
}
