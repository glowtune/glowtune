<script lang="ts">
  // "Lens" lyrics: the whole line sits on one row, soft and out of focus. A
  // glass lens glides from word to word as each one is sung: under it the
  // letters swell, come sharp and catch the album's light, and the letters
  // either side bend away around the glass like through a real magnifier. On
  // the kick the lens breathes and a ripple runs off its rim. The next line
  // waits small and soft underneath and rises into focus when its time comes;
  // the old line lifts away, going soft.
  //
  //   song position ──► line, word, where the lens is
  //   kick (beat thread, while this style is on) ──► lens breathes, ripple
  //
  // Smooth and cheap: each line is drawn once into a few pictures (sharp,
  // sharp in the album tint, soft, soft tint, glow). Each frame those are
  // only cut into thin columns and stretched through the lens: no text, blur
  // filters or shadows per frame. Our own take on "the sung word comes into
  // focus" (an idea seen in other lyric apps; nothing taken from them).
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { LyricsFollower } from "./lyrics.svelte";
  import { np } from "./nowPlaying.svelte";
  import { showLyric } from "./clean";
  import { clamp01, css, ease, easeInOut, kickEnvelope, lyricColors, mix, timeLine, WHITE, type TimedWord } from "./lyricKit";

  let {
    lyr,
    playing = true,
    light = false,
    scale = 1,
    look = "glass",
  }: {
    lyr: LyricsFollower;
    playing?: boolean;
    light?: boolean;
    scale?: number;
    /** Glass: a lens you can see; the letters bend hard round it. Focus: no
     *  glass, a gentler swell and more blur, like a camera pulling focus,
     *  with a soft pool of the album's light under the sung word. */
    look?: "glass" | "focus";
  } = $props();

  let box: HTMLDivElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  const colors = $derived(lyricColors(np.palette));

  /** How hard the letters swell under the lens, and how soft the rest is. */
  const LOOKS = {
    glass: { mag: 0.85, blur: 0.055, ring: true },
    focus: { mag: 0.5, blur: 0.085, ring: false },
  };
  const LOOK = $derived(LOOKS[look] ?? LOOKS.glass);
  const SQRT_PI_2 = Math.sqrt(Math.PI) / 2;
  // Error function (Abramowitz and Stegun 7.1.26). The bend is the integral
  // of the swell, so the letters never overlap or swap places.
  function erf(x: number) {
    const s = Math.sign(x);
    x = Math.abs(x);
    const t = 1 / (1 + 0.3275911 * x);
    return s * (1 - ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * Math.exp(-x * x));
  }

  type Pic = HTMLCanvasElement & { k: number };
  type Placed = TimedWord & { x: number; w: number; c: number; b: number };
  type Row = {
    i: number;
    text: string;
    font: string;
    size: number;
    words: Placed[];
    lineW: number;
    start: number;
    end: number;
    pad: number;
    rowW: number;
    rowH: number;
    space: number;
    scroll: boolean;
    inT: number;
    born: number;
    left: number;
    pics: { sharp: Pic; sharpT: Pic; soft: Pic; softT: Pic; glow: Pic };
  };

  onMount(() => {
    const cv = canvas!;
    const host = box!;
    const g = cv.getContext("2d")!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    let W = 0,
      H = 0,
      DPR = 1;
    let area = { x: 0, y: 0, w: 0, h: 0 };
    let current: Row | null = null,
      next: Row | null = null,
      leaving: Row | null = null,
      lineIdx = -2,
      lastPos = 0;
    let raf = 0;
    let kickAt = -1e9,
      kickPow = 0;
    let ripples: { born: number; s: number }[] = [];

    function size() {
      DPR = Math.min(1.5, devicePixelRatio || 1);
      W = cv.offsetWidth;
      H = cv.offsetHeight;
      cv.width = Math.max(1, Math.round(W * DPR));
      cv.height = Math.max(1, Math.round(H * DPR));
      area = { x: -cv.offsetLeft, y: -cv.offsetTop, w: host.offsetWidth, h: host.offsetHeight };
      relay();
    }
    function free(L: Row | null) {
      if (L) for (const p of Object.values(L.pics)) p.width = p.height = 0;
    }
    function relay() {
      for (const L of new Set([current, next, leaving])) free(L);
      current = next = leaving = null;
      lineIdx = -2;
    }
    function fontFamily() {
      return getComputedStyle(host).getPropertyValue("--font-lyrics").trim() || "system-ui, sans-serif";
    }

    // ── a line, drawn once ─────────────────────────────────────────────────
    function layLine(i: number): Row | null {
      const lines = lyr.lyrics.lines;
      if (i < 0 || !lines[i]) return null;
      const T = timeLine(lines, i, np.cleanLyrics);
      if (!T.words.length) return null;
      const fam = fontFamily();
      // Shrink until the row, plus the room the lens takes, fits the box.
      let size = Math.max(26, Math.min(area.w * 0.052, area.h * 0.22, 78)) * scale;
      let font = "",
        space = 0,
        lineW = 0;
      for (let k = 0; k < 10; k++) {
        font = `650 ${size}px ${fam}`;
        g.font = font;
        space = g.measureText(" ").width;
        lineW = g.measureText(T.text).width;
        if (lineW + LOOK.mag * size * 1.15 * 2 * SQRT_PI_2 * 1.4 + size * 1.2 < area.w * 0.94 || size <= 24) break;
        size *= 0.92;
      }
      let x = 0;
      const words = T.words.map((w) => {
        const ww = g.measureText(w.text).width;
        const p = { ...w, x, w: ww, c: x + ww / 2, b: x + ww + space / 2 };
        x += ww + space;
        return p;
      });
      const pad = Math.ceil(size * 0.7);
      const L = {
        i,
        text: T.text,
        font,
        size,
        words,
        lineW,
        start: T.start,
        end: T.end,
        pad,
        rowW: lineW + pad * 2,
        rowH: Math.ceil(size * 2.1),
        space,
        scroll: lineW + LOOK.mag * size * 1.15 * 2 * SQRT_PI_2 > area.w * 1.02,
        // Time to come into focus (and to leave): shorter for fast lines.
        inT: Math.min(0.5, Math.max(0.22, (T.end - T.start) * 0.13)),
        born: T.start,
        left: 0,
      } as Row;
      // Sharp pictures above screen resolution (the lens magnifies them);
      // soft ones at half (they're blurred anyway).
      const hi = Math.min(DPR * 1.8, 7000 / L.rowW),
        lo = Math.max(0.4, DPR * 0.5);
      const sung = css(mix(WHITE, colors.second, 0.38));
      L.pics = {
        sharp: paint(L, hi, "#fff", 0, 1),
        sharpT: paint(L, hi, sung, 0, 1),
        soft: paint(L, lo, "#fff", size * LOOK.blur, 1),
        softT: paint(L, lo, sung, size * LOOK.blur, 1),
        glow: paint(L, lo, css(colors.main), size * 0.2, 2),
      };
      return L;
    }
    function paint(L: Row, k: number, color: string, blur: number, times: number): Pic {
      const c = document.createElement("canvas") as Pic;
      c.width = Math.ceil(L.rowW * k);
      c.height = Math.ceil(L.rowH * k);
      const x = c.getContext("2d")!;
      x.scale(k, k);
      x.font = L.font;
      x.textBaseline = "middle";
      x.fillStyle = color;
      if (blur) x.filter = `blur(${(blur * k).toFixed(2)}px)`;
      else if (light) {
        // Busy walls (cover, video): a soft dark edge keeps the words clear.
        x.shadowColor = "rgba(0,0,0,0.55)";
        x.shadowBlur = L.size * 0.14 * k;
      }
      for (let n = 0; n < times; n++) x.fillText(L.text, L.pad, L.rowH / 2);
      c.k = k;
      return c;
    }

    // Where the lens is at time t and how wide: centred on the sung word, it
    // glides to each word as it starts (a smooth ease, at most 0.3 s).
    // (It used to creep across the word too; that left the glass off the word.)
    function lensAt(L: Row, t: number) {
      const ws = L.words;
      let k = 0;
      while (k + 1 < ws.length && ws[k + 1].t0 <= t) k++;
      const radius = (w: Placed) => Math.max(L.size * 1.1, w.w * 0.6);
      if (k === 0 || reduced.matches) return { u: ws[k].c, R: radius(ws[k]), k, p: 1 };
      const glide = Math.min(0.3, (ws[k].t1 - ws[k].t0) * 0.6);
      const p = easeInOut((t - ws[k].t0) / glide);
      return { u: ws[k - 1].c + (ws[k].c - ws[k - 1].c) * p, R: radius(ws[k - 1]) + (radius(ws[k]) - radius(ws[k - 1])) * p, k, p };
    }

    // ── the bend ──────────────────────────────────────────────────────────
    // Where a point u of the row lands, as an offset from the lens (row
    // units), for the lens on one word (centre c, radius R):
    //   swell  u − c + reach × erf((u − c) / R): the letters under the glass
    //          grow (height 1 + M × e^(−((u − c) / R)²)), the rest move out
    //   push   (Glass) the neighbours step further out, so the glass fits
    //          round the whole word without sitting on them; the step happens
    //          only in the spaces either side of the word, never in a word
    // While the lens glides from one word to the next, the two words' bends
    // are blended (so the glass never cuts a word in two). Each only grows
    // with u, so the blend does too: the row never folds over itself.
    type Bend = { F: (u: number) => number; G: (u: number, s?: number) => number; ga: number; gb: number; u: number; span: number; M: number };
    const smooth = (x: number) => (x <= 0 ? 0 : x >= 1 ? 1 : x * x * (3 - 2 * x));
    function makeBend(L: Row, lens: ReturnType<typeof lensAt>, M: number): Bend {
      const ws = L.words,
        p = lens.p;
      const one = (j: number) => {
        const w = ws[j],
          c = w.c,
          R = Math.max(L.size * 1.1, w.w * 0.6),
          reach = M * R * SQRT_PI_2;
        const lo = w.x,
          hi = w.x + w.w;
        const swell = (u: number) => u - c + reach * erf((u - c) / R);
        const half = (swell(hi) - swell(lo)) / 2;
        const push = M <= 0 || !LOOK.ring ? 0 : (glassHalf(L, half) - half + L.size * 0.12) * (M / LOOK.mag);
        const gap = Math.max(1, L.space);
        const F = (u: number) => swell(u) + (u > hi ? push * smooth((u - hi) / gap) : u < lo ? -push * smooth((lo - u) / gap) : 0);
        return { c, R, lo, hi, F, span: reach + push };
      };
      const b1 = one(lens.k),
        b0 = lens.k > 0 && p < 1 ? one(lens.k - 1) : b1;
      const q = b0 === b1 ? 1 : p;
      const F = b0 === b1 ? b1.F : (u: number) => (1 - q) * b0.F(u) + q * b1.F(u);
      const G = (u: number, s = 1) =>
        (b0 === b1 ? 0 : (1 - q) * Math.exp(-(((u - b0.c) / (b0.R * s)) ** 2))) + q * Math.exp(-(((u - b1.c) / (b1.R * s)) ** 2));
      return { F, G, ga: (1 - q) * F(b0.lo) + q * F(b1.lo), gb: (1 - q) * F(b0.hi) + q * F(b1.hi), u: lens.u, span: Math.max(b0.span, b1.span), M };
    }
    /** Half the glass's width (row units) for a word whose swollen half-width is `half`. */
    function glassHalf(L: Row, half: number) {
      // An oval narrows towards its top and bottom, and the end letters are
      // tall: wider than the word by a share, so no letter crosses the rim.
      return Math.max((half + L.size * 0.1) * 1.24, L.size * 0.95);
    }
    /** The row point that lands at bent offset q (the bend only grows: halving). */
    function unbend(b: Bend, q: number) {
      let lo = b.u + q - b.span - 2,
        hi = b.u + q + b.span + 2;
      for (let n = 0; n < 22; n++) {
        const mid = (lo + hi) / 2;
        if (b.F(mid) < q) lo = mid;
        else hi = mid;
      }
      return (lo + hi) / 2;
    }

    // ── a row through the lens ─────────────────────────────────────────────
    // Cut into thin columns on the screen (3 pixels near the lens, wider away
    // from it), each stretched from the pictures: screen x = lens + scale ×
    // bend(u − lensU), height = scale × (1 + M × e^(−((u − lensU) / R)²)).
    // Columns sit on whole pixels and never overlap (no seams); the part of
    // the picture each one takes comes from undoing the bend.
    type Draw = { t: number; u: number; bend: Bend; focus: number; alpha: number; cx: number; cy: number; sc: number; glow: number };
    function drawRow(L: Row, o: Draw) {
      if (o.alpha <= 0.004) return;
      const { M, G } = o.bend;
      const X = (u: number) => o.cx + o.sc * o.bend.F(u);
      const U = (sx: number) => unbend(o.bend, (sx - o.cx) / o.sc);
      const D = DPR;
      g.setTransform(1, 0, 0, 1, 0, 0);
      const end = Math.min(cv.width, Math.ceil(X(L.lineW + L.pad) * D));
      const cyD = o.cy * D;
      let x = Math.max(0, Math.floor(X(-L.pad) * D)),
        ua = U(x / D),
        w = 0;
      const col = (c: Pic, xb: number, ub: number, top: number, h: number, alpha: number, add = false) => {
        if (alpha <= 0.004) return;
        const sx = Math.max(0, (L.pad + ua) * c.k),
          sw = Math.min(c.width - sx, (ub - ua) * c.k);
        if (sw <= 0) return;
        g.globalAlpha = Math.min(1, alpha);
        g.globalCompositeOperation = add ? "lighter" : "source-over";
        g.drawImage(c, sx, 0, sw, c.height, x, top, xb - x, h);
      };
      while (x < end) {
        const near = M > 0.02 && G(ua) > 4e-4;
        const xb = Math.min(end, x + (near ? Math.max(3, Math.round(2.5 * D)) : Math.round(24 * D)));
        const ub = U(xb / D);
        const f = G((ua + ub) / 2);
        const h = L.rowH * o.sc * (1 + M * f) * D,
          top = cyD - h / 2;
        while (w + 1 < L.words.length && (ua + ub) / 2 > L.words[w].b) w++;
        const done = o.t >= L.words[w].t1;
        const base = done ? 0.7 : 0.56;
        const a = o.alpha * (base + (1 - base) * f * o.focus);
        // Sharp near the lens, soft away from it; the soft picture stays
        // under the sharp one as a faint halo.
        const sharp = o.focus * G((ua + ub) / 2, 1.7);
        if (o.glow > 0.01 && f > 0.05) col(L.pics.glow, xb, ub, top, h, o.glow * f * f, !light);
        col(done ? L.pics.softT : L.pics.soft, xb, ub, top, h, a * (1 - 0.55 * sharp));
        if (sharp > 0.01) col(done ? L.pics.sharpT : L.pics.sharp, xb, ub, top, h, a * sharp);
        x = xb;
        ua = ub;
      }
      g.globalAlpha = 1;
      g.globalCompositeOperation = "source-over";
      g.setTransform(D, 0, 0, D, 0, 0);
    }
    // Where the lens sits on screen: the row centred on what you see (the
    // bend pushes the two ends out by different amounts), or for a row too
    // long for the box, the lens walks across while the row slides under it.
    function place(L: Row, lens: { u: number }, b: Bend, sc: number) {
      const cx = area.x + area.w / 2;
      if (L.scroll) {
        const m = area.w * 0.04 + b.span * sc;
        return area.x + m + (lens.u / L.lineW) * (area.w - 2 * m);
      }
      return cx - (sc * (b.F(0) + b.F(L.lineW))) / 2;
    }

    // ── the glass ──────────────────────────────────────────────────────────
    // Under the letters: a soft shadow (the glass sits above the row) and a
    // faint tint. Over them: a sheen on the top half, a rim with a colour
    // fringe (the album's two colours split a little apart, like real glass),
    // highlights where the light catches it, and ripples on the kick.
    function glassUnder(x: number, y: number, rx: number, ry: number, alpha: number) {
      if (alpha <= 0.01) return;
      g.save();
      g.globalAlpha = alpha;
      g.translate(x, y + ry * 0.18);
      g.scale(1, ry / rx);
      const sh = g.createRadialGradient(0, 0, rx * 0.6, 0, 0, rx * 1.25);
      sh.addColorStop(0, "rgba(0,0,0,0.42)");
      sh.addColorStop(1, "rgba(0,0,0,0)");
      g.fillStyle = sh;
      g.beginPath();
      g.arc(0, 0, rx * 1.25, 0, Math.PI * 2);
      g.fill();
      g.restore();
      g.save();
      g.globalAlpha = alpha;
      g.translate(x, y);
      g.scale(1, ry / rx);
      const body = g.createRadialGradient(-rx * 0.3, -rx * 0.4, rx * 0.1, 0, 0, rx);
      body.addColorStop(0, css(mix(WHITE, colors.main, 0.5), 0.12));
      body.addColorStop(0.75, css(colors.deep, 0.14));
      body.addColorStop(1, css(colors.main, 0.1));
      g.fillStyle = body;
      g.beginPath();
      g.arc(0, 0, rx, 0, Math.PI * 2);
      g.fill();
      g.restore();
    }
    function glassOver(x: number, y: number, rx: number, ry: number, alpha: number, pulse: number) {
      if (alpha <= 0.01) return;
      const lw = Math.max(1.4, ry * 0.035);
      g.save();
      g.globalAlpha = alpha;
      g.save();
      g.beginPath();
      g.ellipse(x, y, rx, ry, 0, 0, Math.PI * 2);
      g.clip();
      const sheen = g.createLinearGradient(0, y - ry, 0, y + ry * 0.1);
      sheen.addColorStop(0, "rgba(255,255,255,0.16)");
      sheen.addColorStop(1, "rgba(255,255,255,0)");
      g.fillStyle = sheen;
      g.fillRect(x - rx, y - ry, rx * 2, ry * 1.1);
      g.restore();
      g.globalCompositeOperation = "lighter";
      g.lineWidth = lw;
      g.strokeStyle = css(colors.main, 0.32 + 0.25 * pulse);
      g.beginPath();
      g.ellipse(x - lw * 0.9, y, rx, ry, 0, 0, Math.PI * 2);
      g.stroke();
      g.strokeStyle = css(colors.second, 0.26 + 0.25 * pulse);
      g.beginPath();
      g.ellipse(x + lw * 0.9, y + lw * 0.3, rx, ry, 0, 0, Math.PI * 2);
      g.stroke();
      g.globalCompositeOperation = "source-over";
      const rim = g.createLinearGradient(0, y - ry, 0, y + ry);
      rim.addColorStop(0, "rgba(255,255,255,0.7)");
      rim.addColorStop(0.5, "rgba(255,255,255,0.12)");
      rim.addColorStop(1, "rgba(255,255,255,0.4)");
      g.strokeStyle = rim;
      g.lineWidth = lw * 0.7;
      g.beginPath();
      g.ellipse(x, y, rx, ry, 0, 0, Math.PI * 2);
      g.stroke();
      g.lineCap = "round";
      g.strokeStyle = "rgba(255,255,255,0.75)";
      g.lineWidth = lw * 1.6;
      g.beginPath();
      g.ellipse(x, y, rx * 0.88, ry * 0.8, 0, Math.PI * 1.08, Math.PI * 1.36);
      g.stroke();
      g.lineWidth = lw * 2.2;
      g.beginPath();
      g.ellipse(x, y, rx * 0.88, ry * 0.8, 0, Math.PI * 1.43, Math.PI * 1.46);
      g.stroke();
      g.strokeStyle = css(mix(WHITE, colors.second, 0.4), 0.45);
      g.lineWidth = lw * 1.1;
      g.beginPath();
      g.ellipse(x, y, rx * 0.9, ry * 0.84, 0, Math.PI * 0.12, Math.PI * 0.32);
      g.stroke();
      g.restore();
    }
    function drawRipples(x: number, y: number, rx: number, ry: number, alpha: number, now: number) {
      ripples = ripples.filter((r) => now - r.born < 800);
      if (alpha <= 0.01) return;
      g.save();
      g.strokeStyle = css(mix(WHITE, colors.main, 0.35));
      for (const r of ripples) {
        const age = (now - r.born) / 800;
        const k = 1 + 0.42 * ease(age);
        g.globalAlpha = alpha * 0.5 * r.s * (1 - age) * (1 - age);
        g.lineWidth = Math.max(1, ry * 0.05 * (1 - age));
        g.beginPath();
        g.ellipse(x, y, rx * k, ry * (1 + (k - 1) * 0.7), 0, 0, Math.PI * 2);
        g.stroke();
      }
      g.restore();
    }

    // Focus look: a soft pool of the album's light under the sung word.
    function pool(x: number, y: number, rx: number, ry: number, alpha: number, pulse: number) {
      if (alpha <= 0.01) return;
      g.save();
      g.globalAlpha = alpha * (0.55 + 0.3 * pulse);
      if (!light) g.globalCompositeOperation = "lighter";
      g.translate(x, y);
      g.scale(1, (ry * 1.1) / rx);
      const p = g.createRadialGradient(0, 0, 0, 0, 0, rx * 1.3);
      p.addColorStop(0, css(colors.main, light ? 0.22 : 0.32));
      p.addColorStop(0.6, css(colors.deep, 0.14));
      p.addColorStop(1, css(colors.deep, 0));
      g.fillStyle = p;
      g.beginPath();
      g.arc(0, 0, rx * 1.3, 0, Math.PI * 2);
      g.fill();
      g.restore();
    }

    // One line on screen through the lens. k: 0..1 how far it has come into
    // focus (1 = the line being sung).
    function drawLine(L: Row, t: number, k: number, cy: number, sc: number, alpha: number, pulse: number, now: number) {
      const lens = lensAt(L, t);
      const M = (reduced.matches ? 0 : LOOK.mag) * k * (1 + 0.12 * pulse);
      const bend = makeBend(L, lens, M);
      const cx = place(L, lens, bend, sc);
      // The glass goes round the sung word as it shows on screen (swollen),
      // from where its two ends land; while gliding, between the two words'.
      const a = bend.ga,
        b = bend.gb;
      const gx = cx + (sc * (a + b)) / 2;
      const rx = glassHalf(L, (b - a) / 2) * sc,
        ry = L.size * sc * (0.74 + 0.36 * M);
      const glassA = alpha * clamp01(k * 1.4 - 0.4);
      if (LOOK.ring) glassUnder(gx, cy, rx, ry, glassA);
      else pool(gx, cy, rx, ry, glassA, pulse);
      drawRow(L, { t, u: lens.u, bend, focus: k, alpha, cx, cy, sc, glow: k * (LOOK.ring ? 0.55 : 0.8) * (0.8 + 0.4 * pulse) });
      if (LOOK.ring) {
        glassOver(gx, cy, rx, ry, glassA, pulse);
        drawRipples(gx, cy, rx, ry, glassA, now);
      }
    }

    function nextLine(i: number) {
      const lines = lyr.lyrics.lines;
      for (let j = i + 1; j < lines.length; j++) if (showLyric(lines[j].text, np.cleanLyrics).trim()) return j;
      return -1;
    }

    // ── the clock ─────────────────────────────────────────────────────────
    function frame(now: number) {
      raf = 0;
      const t = (np.positionAt() + lyr.lyrics.offsetMs) / 1000;
      // A seek (or a new song): start clean.
      if (Math.abs(t - lastPos) > 2.5 || t < lastPos - 0.3) relay();
      lastPos = t;
      const pulse = reduced.matches ? 0 : kickEnvelope((now - kickAt) / 1000, kickPow);
      const i = lyr.synced ? lyr.lineAt(t * 1000) : -1;
      if (i !== lineIdx && W > 0) {
        if (leaving) free(leaving);
        leaving = current;
        if (leaving) leaving.left = t;
        // Before the first line, the first one waits underneath.
        const ni = lyr.synced ? nextLine(i) : -1;
        const cur = next && next.i === i ? next : layLine(i);
        if (next && next !== cur) free(next);
        current = cur;
        // Comes into focus from its line time (a seek lands on a settled line).
        if (current) current.born = Math.min(t, current.start);
        next = ni >= 0 ? layLine(ni) : null;
        lineIdx = i;
      }

      g.setTransform(DPR, 0, 0, DPR, 0, 0);
      g.clearRect(0, 0, W, H);
      const mid = area.y + area.h / 2;
      const below = (L: Row) => L.size * 1.55;
      if (leaving) {
        const k = ease((t - leaving.left) / (leaving.inT * 0.9));
        if (k >= 1 || reduced.matches) {
          free(leaving);
          leaving = null;
        } else drawLine(leaving, leaving.end, 1 - k, mid - k * leaving.size * 1.2, 1 + 0.06 * k, 1 - k, 0, now);
      }
      if (next) {
        // Waits underneath once its time is near (or always, between lines);
        // after a line change it comes up from lower down once the new line
        // has risen out of its way.
        const after = current ? ease((t - current.born - current.inT * 0.7) / 0.5) : 1;
        const soon = clamp01((6 - (next.start - t)) / 1.2) * after;
        if (soon > 0.01) drawLine(next, next.start, 0, mid + below(current ?? next) + next.size * (0.1 + 0.6 * (1 - after)), 0.6, 0.4 * soon, 0, now);
      }
      if (current) {
        const k = reduced.matches ? 1 : easeInOut((t - current.born) / current.inT);
        const from = mid + below(current) + current.size * 0.1;
        drawLine(current, t, k, from + (mid - from) * k, 0.6 + 0.4 * k, 0.4 + 0.6 * k, pulse, now);
      }
      // Paused: one frame, then wait (no work while nothing moves).
      if (playing) raf = requestAnimationFrame(frame);
    }
    const wake = () => {
      if (!raf) raf = requestAnimationFrame(frame);
    };

    const ro = new ResizeObserver(() => {
      size();
      wake();
    });
    ro.observe(host);
    size();
    // The pictures are painted once, so the font must be in first (text drawn
    // only into a canvas never asks the browser to load its font).
    document.fonts.load(`650 40px ${fontFamily()}`).catch(() => {}).then(() => {
      relay();
      wake();
    });

    const kicks = getCurrentWindow().listen<number>("kick", (e) => {
      kickAt = performance.now();
      kickPow = Math.max(0.35, Math.min(1, e.payload));
      if (!reduced.matches && playing) ripples.push({ born: kickAt, s: kickPow });
      if (ripples.length > 4) ripples.shift();
    });
    const stop = $effect.root(() => {
      // New lyrics, clean words, size or colours: lay the lines out again.
      $effect(() => {
        void lyr.lyrics;
        void np.cleanLyrics;
        void scale;
        void colors;
        void light;
        void look;
        relay();
        wake();
      });
      $effect(() => {
        void playing;
        void lyr.plan;
        wake();
      });
      $effect(() => {
        invoke("want_kicks", { on: playing && !reduced.matches, who: "lens" }).catch(() => {});
      });
    });

    return () => {
      stop();
      invoke("want_kicks", { on: false, who: "lens" }).catch(() => {});
      kicks.then((f) => f());
      cancelAnimationFrame(raf);
      ro.disconnect();
      relay();
    };
  });
</script>

<div class="lens" bind:this={box} style:--ls={scale}>
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  <!-- The line for screen readers (the canvas draws it). -->
  <p class="sr">{lyr.current ? showLyric(lyr.current.text, np.cleanLyrics) : ""}</p>
</div>

<style>
  .lens {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: clamp(220px, 36vh, 480px);
    font-family: var(--font-lyrics);
    pointer-events: none;
  }
  /* Bigger than the lyrics box: the glass and the swollen word reach past
     it, the old line lifts above it and the next waits below. */
  canvas {
    position: absolute;
    left: -6%;
    top: -40%;
    width: 112%;
    height: 180%;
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
