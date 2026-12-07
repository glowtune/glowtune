<script lang="ts">
  // "Garden" lyrics: as each word is sung, stems sprout from the edges of its
  // letters, curl, put out leaves and buds, and open a flower in the album's
  // colours. Flowers swell on each kick. When a line ends its petals let go
  // and fall, and the stems fade.
  //
  //   song position ──► line + word times ──► stems grow from letter edges
  //   kick (beat thread, while this style is on) ──► flowers swell
  //   line over ──► petals fall (slow songs: every line; fast songs: the last
  //                 two lines' gardens stay dimmed behind the new one, and
  //                 a gap in the singing lets them all go)
  //
  // Fast lines (rap) get fewer stems in all, none on 1–2 letter words, and
  // grow quicker, so the garden is full by the end of a 2 s line.
  // Our own design: a garden grows from your letters.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { LyricsFollower } from "./lyrics.svelte";
  import { np } from "./nowPlaying.svelte";
  import { showLyric } from "./clean";

  let {
    lyr,
    playing = true,
    light = false,
    scale = 1,
  }: { lyr: LyricsFollower; playing?: boolean; light?: boolean; scale?: number } = $props();

  let box: HTMLDivElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();

  type Pt = [number, number];
  type Flower = { r: number; petals: number; layers: number; spin: number; tone: number };
  type Plant = {
    pts: Pt[];
    start: number;
    grow: number;
    pace: number;
    leaves: { at: number; side: number; s: number }[];
    flower: Flower | null;
    width: number;
    bud: { at: number; side: number; len: number; r: number } | null;
  };
  type Placed = { text: string; x: number; y: number; w: number; t0: number; row: number };
  type Petal = { x: number; y: number; vx: number; vy: number; a: number; va: number; r: number; col: string; born: number };
  type Garden = {
    i: number;
    css: string;
    words: Placed[];
    plants: Plant[];
    petals: Petal[];
    end: number;
    fast: boolean;
    withering: boolean;
    restedAt: number;
    dim: number;
  };

  // ── colours ─────────────────────────────────────────────────────────────
  // [bloom, bloom 2, stem, leaf] from the album palette, lifted so they read
  // on a dark wall (covers are often dark or grey).
  function hsl(hex: string): [number, number, number] {
    const n = parseInt(hex.replace("#", "").padEnd(6, "0").slice(0, 6), 16);
    const r = ((n >> 16) & 255) / 255,
      g = ((n >> 8) & 255) / 255,
      b = (n & 255) / 255;
    const max = Math.max(r, g, b),
      min = Math.min(r, g, b);
    const l = (max + min) / 2;
    if (max === min) return [0, 0, l];
    const d = max - min;
    const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    const h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return [h * 60, s, l];
  }
  const css = ([h, s, l]: [number, number, number], a = 1) => `hsla(${h.toFixed(0)},${(s * 100).toFixed(0)}%,${(l * 100).toFixed(0)}%,${a})`;
  const lift = (hex: string, minS: number, l: [number, number]): [number, number, number] => {
    const [h, s, li] = hsl(hex);
    return [h, Math.max(minS, s), Math.min(l[1], Math.max(l[0], li))];
  };
  const colors = $derived.by(() => {
    const p = np.palette;
    const a = p[0],
      b = p[1] ?? p[0],
      c = p[2] ?? p[1] ?? p[0];
    const stem = lift(c, 0.45, [0.42, 0.6]);
    return {
      bloom: [lift(a, 0.6, [0.55, 0.68]), lift(b, 0.55, [0.6, 0.74])],
      stem,
      leaf: [stem[0], stem[1], Math.min(0.72, stem[2] + 0.1)] as [number, number, number],
    };
  });

  // ── helpers ─────────────────────────────────────────────────────────────
  function rng(seed: number) {
    let s = seed >>> 0 || 1;
    return () => ((s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296);
  }
  function hash(str: string) {
    let h = 2166136261;
    for (const ch of str) h = Math.imul(h ^ ch.charCodeAt(0), 16777619);
    return h >>> 0;
  }
  const clamp01 = (x: number) => Math.min(1, Math.max(0, x));
  const ease = (x: number) => 1 - Math.pow(1 - clamp01(x), 3);
  /** How far a stem may lean off straight up (or down), in radians. */
  const MAX_OFF = 0.8;
  const easeBack = (x: number) => {
    x = clamp01(x);
    const c = 1.9;
    return 1 + (c + 1) * Math.pow(x - 1, 3) + c * Math.pow(x - 1, 2);
  };

  onMount(() => {
    const cv = canvas!;
    const host = box!;
    let g = cv.getContext("2d")!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    let W = 0,
      H = 0,
      DPR = 1;
    // The area the text sits in (the lyrics box), inside the bigger canvas
    // that lets stems and flowers grow past the box.
    let area = { x: 0, y: 0, w: 0, h: 0 };
    let current: Garden | null = null;
    let past: Garden[] = [];
    let pulse = 0;
    let raf = 0;
    let last = performance.now();
    let lastSong = 0;

    function size() {
      // Layout sizes, not on-screen ones: the scene may scale the lyrics box
      // (a CSS scale), and the canvas is scaled with it.
      // Kept low: a full-screen canvas at 2x costs memory for little gain.
      DPR = Math.min(1.5, devicePixelRatio || 1);
      W = cv.offsetWidth;
      H = cv.offsetHeight;
      cv.width = Math.max(1, Math.round(W * DPR));
      cv.height = Math.max(1, Math.round(H * DPR));
      g.setTransform(DPR, 0, 0, DPR, 0, 0);
      area = { x: -cv.offsetLeft, y: -cv.offsetTop, w: host.offsetWidth, h: host.offsetHeight };
      current = null; // re-lay at the new size
      past = [];
    }

    function fontFamily() {
      return getComputedStyle(host).getPropertyValue("--font-lyrics").trim() || "system-ui, sans-serif";
    }

    // ── laying out a line ──────────────────────────────────────────────────
    function lay(i: number): Garden {
      const lines = lyr.lyrics.lines;
      const line = lines[i];
      const end = (lines[i + 1]?.timeMs ?? line.timeMs + 4000) / 1000;
      const start = line.timeMs / 1000;
      const text = showLyric(line.text, np.cleanLyrics).trim();
      const fam = fontFamily();
      let px = Math.max(26, Math.min(area.w * 0.075, 96)) * scale;
      const maxW = area.w * 0.9;
      // Long (rap) lines: smaller type, so a line never takes more than two rows.
      for (let k = 0; k < 6; k++) {
        g.font = `650 ${px}px ${fam}`;
        if (g.measureText(text).width < maxW * 1.8 || px < 28) break;
        px *= 0.9;
      }
      const font = `650 ${px}px ${fam}`;
      g.font = font;
      const words = text ? text.split(/\s+/) : [];
      const space = g.measureText(" ").width;
      const width = (ws: string[]) => ws.reduce((n, w, k) => n + g.measureText(w).width + (k ? space : 0), 0);
      let rows: string[][] = [words];
      if (width(words) > maxW) {
        // Two rows, split where they come out about even (no lone word below).
        let best = 1,
          diff = Infinity;
        for (let k = 1; k < words.length; k++) {
          const a = width(words.slice(0, k)),
            b = width(words.slice(k));
          if (Math.abs(a - b) < diff) {
            diff = Math.abs(a - b);
            best = k;
          }
        }
        rows = [words.slice(0, best), words.slice(best)];
      }
      const lineH = px * 1.18;
      const top = area.y + area.h / 2 - (rows.length * lineH) / 2;
      // Word times: real ones when the lyrics have them; otherwise the line's
      // time spread by length (as the other styles do).
      const durMs = (end - start) * 1000;
      const real = line.words?.length === words.length ? line.words : null;
      const weights = words.map((w) => w.length + 2);
      const total = weights.reduce((a, b) => a + b, 0) || 1;
      const sung = Math.min(durMs * 0.85, Math.max(900, words.length * 420));
      const placed: Placed[] = [];
      let acc = 0,
        k = 0;
      rows.forEach((row, r) => {
        let x = area.x + (area.w - width(row)) / 2;
        const y = top + r * lineH + px * 0.86;
        for (const w of row) {
          const ww = g.measureText(w).width;
          const t0 = real ? real[k].timeMs / 1000 : start + (acc / total) * (sung / 1000);
          acc += weights[k];
          k++;
          placed.push({ text: w, x, y, w: ww, t0, row: rows.length > 1 ? r : -1 });
          x += ww + space;
        }
      });
      const fast = end - start < 3.2;
      const pace = Math.min(1, Math.max(0.35, (end - start) / 4.2));
      const budget = Math.max(5, Math.min(14, Math.round((end - start) * 3.2)));
      const counts = placed.map(() => 0);
      const order = placed
        .map((_, n) => n)
        .filter((n) => !fast || placed[n].text.length > 2)
        .sort((a, b) => placed[b].text.length - placed[a].text.length);
      for (let left = budget, round = 0; left > 0 && order.length && round < 4; round++)
        for (const n of order)
          if (left > 0 && counts[n] < Math.ceil(placed[n].text.length / 2)) {
            counts[n]++;
            left--;
          }
      const rand = rng(hash(text) ^ Math.imul(i, 7919));
      const plants: Plant[] = [];
      placed.forEach((wd, n) => {
        const next = placed[n + 1]?.t0 ?? wd.t0 + 0.6;
        plants.push(...sprout(wd, next, px, font, rand, counts[n], pace));
      });
      return { i, css: font, words: placed, plants, petals: [], end, fast, withering: false, restedAt: 0, dim: 1 };
    }

    // Root points: pixels on the edge of the word's letters (the word drawn
    // into a small mask). Stems prefer the tops and bottoms of letters.
    function sprout(wd: Placed, t1: number, px: number, font: string, rand: () => number, n: number, pace: number): Plant[] {
      if (!n) return [];
      const pad = Math.ceil(px * 0.3);
      const mw = Math.ceil(wd.w + pad * 2),
        mh = Math.ceil(px * 1.6);
      const m = new OffscreenCanvas(mw, mh).getContext("2d", { willReadFrequently: true })!;
      m.font = font;
      m.fillStyle = "#fff";
      const base = Math.round(px * 1.15);
      m.fillText(wd.text, pad, base);
      const data = m.getImageData(0, 0, mw, mh).data;
      const inside = (x: number, y: number) => x >= 0 && y >= 0 && x < mw && y < mh && data[(y * mw + x) * 4 + 3] > 140;
      const top: Pt[] = [],
        bottom: Pt[] = [];
      for (let y = 1; y < mh - 1; y += 2)
        for (let x = 1; x < mw - 1; x += 2) {
          if (!inside(x, y)) continue;
          if (!inside(x, y - 2)) top.push([x, y]);
          else if (!inside(x, y + 2)) bottom.push([x, y]);
        }
      const out: Plant[] = [];
      for (let k = 0; k < n; k++) {
        // Away from the text: a two-row line grows up from its top row and
        // down from its bottom row, never into the other row.
        const up = wd.row === 0 ? true : wd.row === 1 ? false : rand() < 0.62;
        const pool = up ? top : bottom;
        if (!pool.length) continue;
        const slice = pool.filter(([x]) => x >= pad + (wd.w * k) / n && x <= pad + (wd.w * (k + 1)) / n);
        const from = slice.length ? slice : pool;
        const [rx, ry] = from[Math.floor(rand() * from.length)];
        const start = wd.t0 + (t1 - wd.t0) * (k / n) * 0.8;
        // The row's edge (cap top or descender bottom) the flower must clear.
        const edge = up ? wd.y - px * 0.8 : wd.y + px * 0.26;
        out.push(plant(wd.x - pad + rx, wd.y - base + ry, up, edge, px, start, rand, pace));
      }
      return out;
    }

    // A stem: a walk whose bend drifts, ending in a flower or a curl. It
    // keeps heading away from the text (at most 0.8 rad off straight up or
    // down), and a flower's stem is long enough that the open flower sits
    // clear of the row's edge, so nothing covers the words.
    function plant(x: number, y: number, up: boolean, edge: number, px: number, start: number, rand: () => number, pace: number): Plant {
      let len = px * (0.8 + rand() * 1.9) * (0.7 + 0.3 * pace);
      const steps = 40;
      const pts: Pt[] = [[x, y]];
      const away = up ? -Math.PI / 2 : Math.PI / 2;
      let a = away + (rand() - 0.5) * 1.5;
      let bend = (rand() - 0.5) * 0.08;
      const flower = rand() < 0.74;
      const r = px * (0.22 + rand() * 0.24);
      // Each step rises at least cos(MAX_OFF) of its length.
      if (flower) len = Math.max(len, (Math.abs(y - edge) + r * 1.3 + px * 0.12) / Math.cos(MAX_OFF));
      for (let s = 1; s <= steps; s++) {
        bend += (rand() - 0.5) * 0.03;
        // A curl: the last stretch winds tighter and tighter.
        const curling = !flower && s > steps * 0.62;
        const tail = curling ? (s - steps * 0.62) * 0.05 * Math.sign(bend || 1) : 0;
        a += bend + tail;
        if (!curling && Math.abs(a - away) > MAX_OFF) {
          a = away + Math.sign(a - away) * MAX_OFF;
          bend *= -0.5;
        }
        const [qx, qy] = pts[s - 1];
        pts.push([qx + Math.cos(a) * (len / steps), qy + Math.sin(a) * (len / steps)]);
      }
      const leaves = [];
      const nl = 2 + Math.floor(rand() * 3);
      for (let k = 0; k < nl; k++) leaves.push({ at: 0.25 + rand() * 0.55, side: k % 2 ? 1 : -1, s: px * (0.2 + rand() * 0.14) });
      const kind = rand();
      return {
        pts,
        start,
        grow: (0.9 + rand() * 0.7) * pace,
        pace,
        leaves,
        flower: flower
          ? { r, petals: kind < 0.4 ? 5 : kind < 0.75 ? 6 : 8, layers: kind < 0.3 ? 1 : kind < 0.8 ? 2 : 3, spin: rand() * Math.PI * 2, tone: rand() < 0.7 ? 0 : 1 }
          : null,
        width: Math.max(1.6, px * 0.036),
        bud: rand() < 0.45 ? { at: 0.35 + rand() * 0.3, side: rand() < 0.5 ? -1 : 1, len: px * (0.25 + rand() * 0.25), r: px * (0.08 + rand() * 0.05) } : null,
      };
    }

    // ── drawing ───────────────────────────────────────────────────────────
    function leaf(x: number, y: number, ang: number, s: number, k: number) {
      if (k <= 0) return;
      g.save();
      g.translate(x, y);
      g.rotate(ang);
      g.scale(k, k);
      g.beginPath();
      g.moveTo(0, 0);
      g.quadraticCurveTo(s * 0.55, -s * 0.42, s, 0);
      g.quadraticCurveTo(s * 0.55, s * 0.42, 0, 0);
      g.fill();
      g.strokeStyle = "rgba(0,0,0,0.25)";
      g.lineWidth = 1;
      g.beginPath();
      g.moveTo(s * 0.1, 0);
      g.lineTo(s * 0.8, 0);
      g.stroke();
      g.restore();
    }

    function bloom(f: Flower, x: number, y: number, open: number, beat: number) {
      if (open <= 0) return;
      const r = f.r * (0.35 + 0.65 * open) * (1 + beat * 0.14);
      const [h, s, l] = colors.bloom[f.tone];
      g.save();
      g.translate(x, y);
      g.rotate(f.spin + open * 0.6);
      const glow = g.createRadialGradient(0, 0, 0, 0, 0, r * 2.2);
      glow.addColorStop(0, css([h, s, l], 0.33));
      glow.addColorStop(1, css([h, s, l], 0));
      g.fillStyle = glow;
      g.beginPath();
      g.arc(0, 0, r * 2.2, 0, Math.PI * 2);
      g.fill();
      // Outer layers first; inner ones open a little later, turned half a petal.
      for (let L = f.layers; L >= 1; L--) {
        const inner = f.layers - L;
        const lr = r * (1 - inner * 0.26) * (inner ? Math.min(1, open * (1 + inner * 0.1)) : 1);
        const shade = g.createRadialGradient(0, 0, lr * 0.1, 0, 0, lr);
        shade.addColorStop(0, css([h, s, l * (0.65 + inner * 0.1)]));
        shade.addColorStop(1, css([h, s, inner ? Math.min(0.85, l + 0.08) : l]));
        g.fillStyle = shade;
        g.strokeStyle = css([h, s, l * 0.55]);
        g.lineWidth = Math.max(0.8, r * 0.035);
        for (let k = 0; k < f.petals; k++) {
          g.save();
          g.rotate((k / f.petals) * Math.PI * 2 + inner * (Math.PI / f.petals));
          g.beginPath();
          g.moveTo(0, 0);
          g.bezierCurveTo(lr * 0.5, -lr * 0.55, lr * 1.1, -lr * 0.32, lr, 0);
          g.bezierCurveTo(lr * 1.1, lr * 0.32, lr * 0.5, lr * 0.55, 0, 0);
          g.fill();
          g.stroke();
          g.restore();
        }
      }
      const other = colors.bloom[1 - f.tone];
      g.fillStyle = css([other[0], other[1], Math.min(0.85, other[2] + 0.1)]);
      g.beginPath();
      g.arc(0, 0, r * 0.2, 0, Math.PI * 2);
      g.fill();
      g.restore();
    }

    function drawPlant(p: Plant, t: number, beat: number) {
      const age = (t - p.start) / p.grow;
      if (age <= 0) return;
      const grown = ease(age);
      // Tapered: thick at the root, thin at the tip; one filled ribbon.
      const n = Math.max(1, Math.floor(grown * (p.pts.length - 1)));
      const Lp: Pt[] = [],
        Rp: Pt[] = [];
      for (let s = 0; s <= n; s++) {
        const [ax, ay] = p.pts[Math.max(0, s - 1)],
          [bx, by] = p.pts[Math.min(n, s + 1)];
        const d = Math.hypot(bx - ax, by - ay) || 1;
        const hw = (p.width * (1 - 0.65 * (s / (p.pts.length - 1)))) / 2;
        const [x, y] = p.pts[s];
        Lp.push([x - ((by - ay) / d) * hw, y + ((bx - ax) / d) * hw]);
        Rp.push([x + ((by - ay) / d) * hw, y - ((bx - ax) / d) * hw]);
      }
      g.fillStyle = css(colors.stem);
      g.beginPath();
      g.moveTo(Lp[0][0], Lp[0][1]);
      for (const [x, y] of Lp) g.lineTo(x, y);
      for (const [x, y] of Rp.reverse()) g.lineTo(x, y);
      g.closePath();
      g.fill();
      const tip = p.pts[n];
      if (p.bud && grown > p.bud.at) {
        const i = Math.floor(p.bud.at * (p.pts.length - 1));
        const [x0, y0] = p.pts[i],
          [x1, y1] = p.pts[i + 1];
        const ang = Math.atan2(y1 - y0, x1 - x0) + p.bud.side * 0.75;
        const k = ease((grown - p.bud.at) * 2.5);
        const bx = x0 + Math.cos(ang) * p.bud.len * k,
          by = y0 + Math.sin(ang) * p.bud.len * k;
        g.strokeStyle = css(colors.stem);
        g.lineCap = "round";
        g.lineWidth = p.width * 0.45;
        g.beginPath();
        g.moveTo(x0, y0);
        g.quadraticCurveTo(x0 + Math.cos(ang - p.bud.side * 0.5) * p.bud.len * 0.6 * k, y0 + Math.sin(ang - p.bud.side * 0.5) * p.bud.len * 0.6 * k, bx, by);
        g.stroke();
        if (k > 0.8) {
          const [h, s, l] = colors.bloom[1];
          g.fillStyle = css([h, s, l * 0.85]);
          g.save();
          g.translate(bx, by);
          g.rotate(ang);
          const br = p.bud.r * easeBack((k - 0.8) * 5) * (1 + beat * 0.1);
          g.beginPath();
          g.ellipse(br * 0.4, 0, br, br * 0.65, 0, 0, Math.PI * 2);
          g.fill();
          g.restore();
        }
      }
      g.fillStyle = css(colors.leaf);
      for (const l of p.leaves) {
        if (grown < l.at) continue;
        const i = Math.floor(l.at * (p.pts.length - 1));
        const [x0, y0] = p.pts[i],
          [x1, y1] = p.pts[i + 1];
        leaf(x0, y0, Math.atan2(y1 - y0, x1 - x0) + l.side * 0.9, l.s, easeBack((grown - l.at) * 4));
      }
      if (p.flower && age > 0.85) bloom(p.flower, tip[0], tip[1], easeBack((t - p.start - p.grow * 0.85) / (0.7 * p.pace)), beat);
    }

    function drawWords(L: Garden, t: number) {
      g.font = L.css;
      g.textBaseline = "alphabetic";
      // A soft dark halo keeps the words clear of the flowers behind them.
      g.shadowColor = light ? "rgba(0,0,0,0.6)" : "rgba(0,0,0,0.5)";
      g.shadowBlur = light ? 16 : 12;
      for (const w of L.words) {
        const k = t >= w.t0 ? ease((t - w.t0) / 0.25) : 0;
        g.globalAlpha = 0.3 + 0.7 * k;
        g.fillStyle = "#f5f4f8";
        g.fillText(w.text, w.x, w.y - k * 2);
      }
      g.globalAlpha = 1;
      g.shadowBlur = 0;
    }

    // Dimmed or fading gardens: drawn whole on a layer, then faded as one
    // picture (fading petal by petal shows them through each other).
    const layer = document.createElement("canvas");
    const lg = layer.getContext("2d")!;
    function faded(alpha: number, draw: () => void) {
      if (alpha <= 0.01) return;
      if (layer.width !== cv.width || layer.height !== cv.height) {
        layer.width = cv.width;
        layer.height = cv.height;
      }
      lg.setTransform(DPR, 0, 0, DPR, 0, 0);
      lg.clearRect(0, 0, W, H);
      const main = g;
      g = lg;
      draw();
      g = main;
      g.save();
      g.setTransform(1, 0, 0, 1, 0, 0);
      g.globalAlpha = alpha;
      g.drawImage(layer, 0, 0);
      g.restore();
    }

    function shed(L: Garden, t: number) {
      const rand = rng(L.i * 131 + 7);
      for (const p of L.plants) {
        if (!p.flower || t - p.start < p.grow) continue;
        const tip = p.pts[p.pts.length - 1];
        for (let k = 0; k < p.flower.petals; k++)
          L.petals.push({ x: tip[0], y: tip[1], vx: (rand() - 0.5) * 60, vy: -20 - rand() * 40, a: rand() * 6.28, va: (rand() - 0.5) * 4, r: p.flower.r * 0.5, col: css(colors.bloom[p.flower.tone]), born: t });
      }
    }
    function letGo(L: Garden, t: number) {
      if (L.withering) return;
      L.withering = true;
      // Reduced motion: gone at once, no falling petals.
      L.end = reduced.matches ? t - 3 : t;
      if (!reduced.matches) shed(L, t);
    }
    function drawPetals(L: Garden, t: number, dt: number) {
      for (const q of L.petals) {
        q.vy += 90 * dt;
        q.vx *= 0.99;
        q.x += (q.vx + Math.sin((t - q.born) * 3 + q.a) * 22) * dt;
        q.y += q.vy * dt;
        q.a += q.va * dt;
        const life = 1 - (t - q.born) / 2.2;
        if (life <= 0) continue;
        g.save();
        g.translate(q.x, q.y);
        g.rotate(q.a);
        g.globalAlpha = life;
        g.fillStyle = q.col;
        g.beginPath();
        g.ellipse(0, 0, q.r, q.r * 0.45, 0, 0, Math.PI * 2);
        g.fill();
        g.restore();
      }
    }

    // ── the clock ─────────────────────────────────────────────────────────
    function frame(now: number) {
      raf = 0;
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const lines = lyr.lyrics.lines;
      const pos = (np.positionAt() + lyr.lyrics.offsetMs) / 1000;
      // A seek (or a new song): start clean.
      if (Math.abs(pos - lastSong) > 2.5 || pos < lastSong - 0.3) {
        current = null;
        past = [];
      }
      const songDt = Math.max(0, pos - lastSong);
      lastSong = pos;
      const i = lyr.synced ? lyr.lineAt(pos * 1000) : -1;
      if (!current || current.i !== i) {
        if (current && current.words.length) {
          current.restedAt = pos;
          past.unshift(current);
        }
        current = i >= 0 && lines[i] && W > 0 ? lay(i) : null;
        const keep = current && current.words.length && current.fast ? 2 : 0;
        past.forEach((L, k) => k >= keep && letGo(L, pos));
      }
      pulse *= Math.exp(-dt / 0.18);
      const beat = reduced.matches ? 0 : pulse;

      g.clearRect(0, 0, W, H);
      past = past.filter((L) => !L.withering || pos - L.end < 2.4);
      for (const L of [...past].reverse()) {
        if (L.withering) {
          const k = 1 - (pos - L.end) / 0.9;
          faded(k * L.dim, () => L.plants.forEach((p) => drawPlant(p, L.end, 0)));
          drawPetals(L, pos, songDt);
        } else {
          const target = past.indexOf(L) === 0 ? 0.5 : 0.28;
          L.dim = 1 - (1 - target) * ease((pos - L.restedAt) / 0.5);
          faded(L.dim, () => L.plants.forEach((p) => drawPlant(p, pos, beat * 0.5)));
        }
      }
      if (current) {
        // Reduced motion: the grown garden, no growth.
        const t = reduced.matches ? current.end : pos;
        // The garden behind, the words on top.
        for (const p of current.plants) drawPlant(p, t, beat);
        drawWords(current, pos);
      }
      // Paused: one frame, then wait (no work while nothing moves).
      if (playing || past.some((L) => L.withering)) raf = requestAnimationFrame(frame);
    }
    const wake = () => {
      if (!raf) {
        last = performance.now();
        raf = requestAnimationFrame(frame);
      }
    };

    const ro = new ResizeObserver(() => {
      size();
      wake();
    });
    ro.observe(host);
    size();
    document.fonts.ready.then(() => {
      current = null;
      wake();
    });

    // Kicks from the beat thread swell the flowers.
    const kicks = getCurrentWindow().listen<number>("kick", (e) => {
      pulse = Math.max(pulse, Math.max(0.35, Math.min(1, e.payload)));
    });
    const stop = $effect.root(() => {
      // New lyrics or a new size: lay the line out again.
      $effect(() => {
        void lyr.lyrics;
        void scale;
        current = null;
        past = [];
        wake();
      });
      // Playing again, a re-plan (seek, new line) or new colours: draw.
      $effect(() => {
        void playing;
        void lyr.plan;
        void colors;
        void light;
        wake();
      });
      $effect(() => {
        invoke("want_kicks", { on: playing && !reduced.matches, who: "garden" }).catch(() => {});
      });
    });

    return () => {
      stop();
      invoke("want_kicks", { on: false, who: "garden" }).catch(() => {});
      kicks.then((f) => f());
      cancelAnimationFrame(raf);
      ro.disconnect();
    };
  });
</script>

<div class="garden" bind:this={box} style:--ls={scale}>
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  <!-- The line for screen readers (the canvas draws it). -->
  <p class="sr">{lyr.current ? showLyric(lyr.current.text, np.cleanLyrics) : ""}</p>
</div>

<style>
  .garden {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: clamp(260px, 46vh, 580px);
    font-family: var(--font-lyrics);
    pointer-events: none;
  }
  /* Bigger than the lyrics box, so stems and flowers can grow past it. */
  canvas {
    position: absolute;
    left: -8%;
    top: -22%;
    width: 116%;
    height: 144%;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
</style>
