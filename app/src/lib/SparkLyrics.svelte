<script lang="ts">
  // "Spark" lyrics: one thread of light running through space, the lyrics
  // hanging on it one line after another. A spark races along the thread;
  // where it lands, the next line forms around it, split by the spark, and
  // every sung word flares it and turns bold. The view follows the spark a
  // little behind, so the thread you came along streams past and off the
  // edges of the screen, and the next line appears small up ahead and grows
  // as the view arrives. Our own design.
  //
  //   song position ──► where the spark is on the thread (lands on each line
  //                     as it starts, drifts, races to the next)
  //   kick (beat thread, while this style is on) ──► the spark flares
  //
  // The thread, dust and spark are a 2D canvas the size of the window (the
  // thread runs off the screen edges); the lines are DOM, placed each frame
  // on their point of the thread and scaled by its depth.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { LyricsFollower } from "./lyrics.svelte";
  import { np } from "./nowPlaying.svelte";
  import { showLyric } from "./clean";
  import { ease, easeInOut, hash, lyricColors, mix, rng, timeLine, type Rgb, type TimedLine } from "./lyricKit";
  import latin from "@fontsource-variable/newsreader/files/newsreader-latin-opsz-normal.woff2?url";
  import latinIt from "@fontsource-variable/newsreader/files/newsreader-latin-opsz-italic.woff2?url";
  import latinExt from "@fontsource-variable/newsreader/files/newsreader-latin-ext-opsz-normal.woff2?url";
  import latinExtIt from "@fontsource-variable/newsreader/files/newsreader-latin-ext-opsz-italic.woff2?url";

  let {
    lyr,
    playing = true,
    light = false,
    scale = 1,
  }: { lyr: LyricsFollower; playing?: boolean; light?: boolean; scale?: number } = $props();

  let box: HTMLDivElement | undefined = $state();
  let layer: HTMLDivElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  let linesBox: HTMLDivElement | undefined = $state();
  let shade: HTMLDivElement | undefined = $state();
  const colors = $derived(lyricColors(np.palette));
  /** The light's colour: the song's lively colour, almost white. */
  const ink = $derived(mix(colors.main, [255, 250, 240], 0.7));
  /** The three strands: the song's colour, its second colour, near white. */
  const strandInk = $derived([ink, mix(colors.second, [255, 250, 240], 0.55), mix(colors.main, [255, 255, 255], 0.9)] as Rgb[]);

  // Loaded once per app run, only once Spark is used.
  let fontReady: Promise<unknown> | null = null;
  function loadFont() {
    if (!fontReady) {
      const ext = "U+0100-02BA,U+02BD-02C5,U+02C7-02CC,U+02CE-02D7,U+02DD-02FF,U+1E00-1E9F,U+A720-A7FF";
      const faces = [
        new FontFace("Glowtune Spark", `url(${latin}) format("woff2")`, { weight: "200 800" }),
        new FontFace("Glowtune Spark", `url(${latinIt}) format("woff2")`, { weight: "200 800", style: "italic" }),
        new FontFace("Glowtune Spark", `url(${latinExt}) format("woff2")`, { weight: "200 800", unicodeRange: ext }),
        new FontFace("Glowtune Spark", `url(${latinExtIt}) format("woff2")`, { weight: "200 800", style: "italic", unicodeRange: ext }),
      ];
      faces.forEach((f) => document.fonts.add(f));
      fontReady = Promise.all(faces.map((f) => f.load())).catch(() => {});
    }
    return fontReady;
  }

  type V3 = [number, number, number];
  const add = (a: V3, b: V3): V3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
  const sub = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
  const mul = (a: V3, k: number): V3 => [a[0] * k, a[1] * k, a[2] * k];
  const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const len = (a: V3) => Math.hypot(a[0], a[1], a[2]);
  const norm = (a: V3) => mul(a, 1 / (len(a) || 1));
  const lerp3 = (a: V3, b: V3, k: number) => add(a, mul(sub(b, a), k));

  /** Samples per unit of thread; how much thread behind the spark still glows. */
  const PER = 16;
  const TRAIL = 16;
  /** How far the spark drifts through a line before racing on. */
  const LINGER = 0.3;
  /** Distance of the view from what it looks at. */
  const D = 3.4;

  type Seq = TimedLine & { sungEnd: number };
  type Rec = { el: HTMLDivElement; words: HTMLSpanElement[]; cut: number; gx: number; gy: number; formed: boolean; gone: boolean };

  onMount(() => {
    const host = box!;
    const lay = layer!;
    const cv = canvas!;
    const g = cv.getContext("2d")!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    let W = 1,
      H = 1,
      DPR = 1,
      cx = 0,
      cy = 0,
      F = 1,
      rectKey = "";
    let raf = 0,
      last = performance.now(),
      lastPos = -1e9,
      ready = false;

    // ── the song: its sung lines and the thread through them ─────────────────
    let seq: Seq[] = [];
    let P: V3[] = [],
      S: number[] = [],
      N1: V3[] = [],
      N2: V3[] = [],
      anchorS: number[] = [];
    let made = new Map<number, Rec>();

    function plan() {
      const lines = lyr.lyrics.lines;
      seq = [];
      lines.forEach((line, i) => {
        if (!showLyric(line.text, np.cleanLyrics).trim()) return;
        const L = timeLine(lines, i, np.cleanLyrics);
        if (L.words.length) seq.push({ ...L, sungEnd: L.words[L.words.length - 1].t1 });
      });
      buildPath(hash(`${np.track?.title ?? ""}|${np.track?.artist ?? ""}`));
    }

    function buildPath(seed: number) {
      const r = rng(seed);
      const rv = (k: number): V3 => [(r() - 0.5) * 2 * k, (r() - 0.5) * 1.2 * k, (r() - 0.5) * 2 * k];
      // Anchors: each line a step on from the last, turning left or right and a
      // little up or down.
      let dir = norm([0.2, 0.05, 1]),
        at: V3 = [0, 0, 0];
      const A: V3[] = [at];
      for (let i = 1; i < Math.max(1, seq.length); i++) {
        const yaw = (r() - 0.5) * 2.2,
          pitch = (r() - 0.5) * 0.5;
        dir = norm([dir[0] * Math.cos(yaw) - dir[2] * Math.sin(yaw), dir[1] * 0.4 + pitch, dir[0] * Math.sin(yaw) + dir[2] * Math.cos(yaw)]);
        at = add(at, mul(dir, 5 + r() * 2.5));
        A.push(at);
      }
      // Control points: a long lead-in, then per line the anchor, a small curl
      // just after it and a loose bend on the way to the next.
      const C: V3[] = [],
        tag: number[] = [];
      const d0 = A.length > 1 ? norm(sub(A[1], A[0])) : ([0, 0, 1] as V3);
      for (const [back, wob] of [
        [16, 3],
        [9, 2],
        [3.5, 1.2],
      ]) {
        C.push(add(A[0], add(mul(d0, -back), rv(wob))));
        tag.push(-1);
      }
      A.forEach((a, i) => {
        const next = A[i + 1] ?? add(a, mul(d0, 6));
        const d = norm(sub(next, a)),
          side = norm(cross(d, [0, 1, 0]));
        C.push(a);
        tag.push(i);
        C.push(add(a, add(mul(d, 0.55), add(mul(side, (r() - 0.5) * 0.7), [0, -0.25 - r() * 0.25, 0]))));
        tag.push(-1);
        C.push(add(lerp3(a, next, 0.5), rv(1.8)));
        tag.push(-1);
      });
      C.push(add(C[C.length - 1], mul(d0, 8)));
      tag.push(-1);
      // Catmull-Rom through the control points, sampled evenly.
      P = [];
      S = [];
      anchorS = [];
      let acc = 0;
      for (let k = 0; k < C.length - 1; k++) {
        const p0 = C[Math.max(0, k - 1)],
          p1 = C[k],
          p2 = C[k + 1],
          p3 = C[Math.min(C.length - 1, k + 2)];
        const n = Math.max(2, Math.ceil(len(sub(p2, p1)) * PER));
        if (tag[k] >= 0) anchorS[tag[k]] = acc;
        for (let j = 0; j < n; j++) {
          const u = j / n,
            u2 = u * u,
            u3 = u2 * u;
          const p = [0, 1, 2].map(
            (c) => 0.5 * (2 * p1[c] + (-p0[c] + p2[c]) * u + (2 * p0[c] - 5 * p1[c] + 4 * p2[c] - p3[c]) * u2 + (-p0[c] + 3 * p1[c] - 3 * p2[c] + p3[c]) * u3),
          ) as V3;
          if (P.length) acc += len(sub(p, P[P.length - 1]));
          P.push(p);
          S.push(acc);
        }
      }
      // A frame along the thread, for the strands that wind around it.
      N1 = [];
      N2 = [];
      for (let i = 0; i < P.length; i++) {
        const tg = norm(sub(P[Math.min(P.length - 1, i + 1)], P[Math.max(0, i - 1)]));
        let n1 = cross(tg, [0, 1, 0]);
        if (len(n1) < 0.1) n1 = cross(tg, [1, 0, 0]);
        n1 = norm(n1);
        N1.push(n1);
        N2.push(cross(tg, n1));
      }
    }
    const idxAt = (s: number) => {
      let lo = 0,
        hi = S.length - 1;
      while (lo < hi) {
        const m = (lo + hi) >> 1;
        if (S[m] < s) lo = m + 1;
        else hi = m;
      }
      return lo;
    };
    const pointAt = (s: number): V3 => {
      const i = Math.max(1, idxAt(s)),
        a = S[i - 1],
        b = S[i];
      return lerp3(P[i - 1], P[i], b > a ? Math.min(1, Math.max(0, (s - a) / (b - a))) : 0);
    };

    // ── where the spark is ───────────────────────────────────────────────────
    function lineAt(t: number) {
      let lo = 0,
        hi = seq.length - 1,
        k = -1;
      while (lo <= hi) {
        const m = (lo + hi) >> 1;
        if (seq[m].start <= t) {
          k = m;
          lo = m + 1;
        } else hi = m - 1;
      }
      return k;
    }
    /** When the spark leaves line j for the next one (s of song time). */
    function leaveAt(j: number) {
      const next = seq[j + 1];
      if (!next) return Infinity;
      const travel = Math.min(1.1, Math.max(0.45, next.start - seq[j].sungEnd + 0.35));
      return Math.max(seq[j].start + 0.3, next.start - travel);
    }
    function sparkS(t: number) {
      if (!seq.length) return 0;
      const j = lineAt(t);
      if (j < 0) return anchorS[0] - 12 * (1 - easeInOut(1 - (seq[0].start - t) / 2.4));
      const leave = leaveAt(j);
      if (t < leave) return anchorS[j] + LINGER * ease((t - seq[j].start) / Math.max(0.5, Math.min(leave, seq[j].sungEnd + 1) - seq[j].start));
      const from = anchorS[j] + LINGER;
      return from + (anchorS[j + 1] - from) * easeInOut((t - leave) / (seq[j + 1].start - leave));
    }

    // ── the view: a little behind and above the spark, catching up ───────────
    const cam = { target: [0, 0, 0] as V3, back: [0, 0, -1] as V3, eye: [0, 0, -D] as V3, f: [0, 0, 1] as V3, r: [1, 0, 0] as V3, u: [0, 1, 0] as V3 };
    function aim(head: V3, tangent: V3, dt: number, snap: boolean, t: number) {
      const k = snap ? 1 : 1 - Math.exp(-dt * 3.4),
        kb = snap ? 1 : 1 - Math.exp(-dt * 0.9);
      cam.target = lerp3(cam.target, head, k);
      cam.back = norm(lerp3(cam.back, mul(tangent, -1), kb));
      const side = norm(cross(cam.back, [0, 1, 0]));
      const off = norm(add(add(cam.back, mul(side, 0.55 * Math.sin(t * 0.11))), [0, 0.32, 0]));
      cam.eye = add(cam.target, mul(off, D));
      cam.f = norm(sub(cam.target, cam.eye));
      cam.r = norm(cross(cam.f, [0, 1, 0]));
      cam.u = cross(cam.r, cam.f);
    }
    function project(p: V3) {
      const d = sub(p, cam.eye),
        z = dot(d, cam.f);
      if (z < 0.12) return null;
      const f = F / z;
      return { x: cx + dot(d, cam.r) * f, y: cy - dot(d, cam.u) * f, z, k: D / z };
    }

    // ── size: the canvas covers the whole window, wherever the box is ─────────
    function fit() {
      const r = host.getBoundingClientRect();
      const key = `${r.left}|${r.top}|${r.width}|${r.height}|${innerWidth}|${innerHeight}|${devicePixelRatio}`;
      if (key === rectKey) return;
      rectKey = key;
      const sf = r.width / (host.offsetWidth || 1) || 1; // the scene's own scale on the box
      W = innerWidth / sf;
      H = innerHeight / sf;
      const left = -r.left / sf,
        top = -r.top / sf;
      lay.style.left = `${left}px`;
      lay.style.top = `${top}px`;
      lay.style.width = `${W}px`;
      lay.style.height = `${H}px`;
      DPR = Math.min(1.5, devicePixelRatio || 1) * sf;
      cv.width = Math.max(1, Math.round(W * DPR));
      cv.height = Math.max(1, Math.round(H * DPR));
      // The view centres on the lyrics box.
      cx = -left + host.offsetWidth / 2;
      cy = -top + host.offsetHeight / 2;
      F = H * 1.05;
      const px = Math.max(22, Math.min(host.offsetWidth * 0.05, 56)) * scale;
      lay.style.setProperty("--fs", `${px}px`);
    }

    // ── drawing ───────────────────────────────────────────────────────────────
    let glow = 0.3;
    type Spark = { x: number; y: number; vx: number; vy: number; t0: number; life: number };
    let sparks: Spark[] = [];
    let star = { x: 0, y: 0 };
    const dust = Array.from({ length: 160 }, (_, i) => {
      const r = rng(i * 7919 + 3);
      return { o: [r() * 18 - 9, r() * 10 - 5, r() * 18 - 9] as V3, ph: r() * 6.28, sp: 0.5 + r() };
    });
    const tint = (a: number) => `rgba(${ink[0]},${ink[1]},${ink[2]},${a.toFixed(3)})`;
    function flare(strong: boolean) {
      glow = Math.min(1.25, glow + (strong ? 0.9 : 0.5));
      if (reduced.matches) return;
      const now = performance.now() / 1000;
      for (let k = 0; k < (strong ? 10 : 4); k++) {
        const a = Math.random() * 6.28,
          v = 16 + Math.random() * 55;
        sparks.push({ x: star.x, y: star.y, vx: Math.cos(a) * v, vy: Math.sin(a) * v - 8, t0: now, life: 0.7 + Math.random() * 0.6 });
      }
      if (sparks.length > 80) sparks = sparks.slice(-80);
    }

    // The thread: three strands braided around one line, the braid turning
    // slowly on its own axis (one turn every ~4 s). They meet in the spark.
    // A strand facing you is brighter than one behind, so the turn reads.
    const SPIN = 1.5;
    function strandAt(i: number, k: number, sHead: number, now: number) {
      const rad = (0.095 + 0.035 * Math.sin(S[i] * 0.55 + k * 2)) * Math.min(1, (sHead - S[i]) / 1.4);
      const a = S[i] * 1.6 + k * 2.094 + now * SPIN;
      const o = add(mul(N1[i], Math.cos(a)), mul(N2[i], Math.sin(a)));
      return { p: add(P[i], mul(o, rad)), face: dot(o, norm(sub(cam.eye, P[i]))) };
    }
    function drawThread(sHead: number, now: number) {
      g.lineCap = "butt"; // runs meet end to end: round caps would bead at every join
      g.lineJoin = "round";
      const i1 = idxAt(sHead),
        i0 = idxAt(sHead - TRAIL);
      const under = light ? 0.26 : 0.16;
      const fade = (i: number) => Math.pow(Math.max(0, 1 - (sHead - S[i]) / TRAIL), 1.4);
      // Short runs, each one stroke per layer.
      const stroke = (pts: { x: number; y: number }[], style: string, w: number) => {
        g.beginPath();
        g.moveTo(pts[0].x, pts[0].y);
        for (let j = 1; j < pts.length; j++) g.lineTo(pts[j].x, pts[j].y);
        g.strokeStyle = style;
        g.lineWidth = w;
        g.stroke();
      };
      const walk = (point: (i: number) => { p: V3; face: number }, paint: (run: { x: number; y: number }[], a: number, w: number, face: number) => void) => {
        let run: { x: number; y: number }[] = [];
        for (let i = i0; i <= i1; i++) {
          const pt = point(i);
          const q = project(pt.p);
          if (!q || q.x < -W || q.x > 2 * W || q.y < -H || q.y > 2 * H) {
            run = [];
            continue;
          }
          run.push(q);
          if (run.length >= 4 || i === i1) {
            if (run.length > 1) paint(run, fade(i), Math.min(15, Math.max(1.4, 2.5 * q.k)), pt.face);
            run = [run[run.length - 1]];
          }
        }
      };
      // A soft haze along the braid.
      walk(
        (i) => ({ p: i === i1 ? pointAt(sHead) : P[i], face: 0 }),
        (run, a, w) => stroke(run, tint(a * 0.07), w * 7),
      );
      // The strands: a dark edge (readable on bright walls), then the light.
      for (let k = 0; k < 3; k++) {
        const col = strandInk[k];
        walk(
          (i) => (i === i1 ? { p: pointAt(sHead), face: 1 } : strandAt(i, k, sHead, now)),
          (run, a, w, face) => {
            const lit = a * (0.42 + 0.58 * (0.5 + 0.5 * face));
            stroke(run, `rgba(0,0,0,${(a * under).toFixed(3)})`, w * 2.4);
            stroke(run, `rgba(${col[0]},${col[1]},${col[2]},${(lit * 0.16).toFixed(3)})`, w * 3.4);
            stroke(run, `rgba(${col[0]},${col[1]},${col[2]},${lit.toFixed(3)})`, w * (0.75 + 0.35 * (0.5 + 0.5 * face)));
          },
        );
      }
      // The way ahead, barely there: where the next line will be.
      const ahead = Math.min(S[S.length - 1], sHead + 5),
        j1 = idxAt(ahead);
      g.beginPath();
      let on = false;
      for (let i = i1; i <= j1; i += 2) {
        const q = project(P[i]);
        if (!q) {
          on = false;
          continue;
        }
        if (on) g.lineTo(q.x, q.y);
        else g.moveTo(q.x, q.y);
        on = true;
      }
      g.strokeStyle = tint(0.1);
      g.lineWidth = 0.9;
      g.stroke();
    }

    function draw(now: number, dt: number, sHead: number) {
      g.setTransform(DPR, 0, 0, DPR, 0, 0);
      g.clearRect(0, 0, W, H);
      if (!P.length) return;
      // Dust hanging in space around the view: it drifts past as the view moves.
      const box3: V3 = [18, 10, 18];
      for (const d of dust) {
        const p = [0, 1, 2].map((c) => {
          const span = box3[c];
          return cam.target[c] + ((((d.o[c] - cam.target[c]) % span) + span * 1.5) % span) - span / 2;
        }) as V3;
        const q = project(p);
        if (!q || q.z > 14) continue;
        const a = (0.2 + 0.25 * Math.sin(now * d.sp * 1.6 + d.ph)) * Math.min(1, q.k * 1.2) * (1 - q.z / 14);
        if (a <= 0.01) continue;
        g.fillStyle = tint(a);
        g.beginPath();
        g.arc(q.x, q.y, Math.min(2.6, 0.5 + 0.7 * q.k), 0, 6.28);
        g.fill();
      }
      drawThread(sHead, now);
      sparks = sparks.filter((p) => now - p.t0 < p.life);
      for (const p of sparks) {
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        p.vx *= 0.97;
        p.vy *= 0.97;
        g.fillStyle = tint(0.9 * (1 - (now - p.t0) / p.life));
        g.beginPath();
        g.arc(p.x, p.y, 1.1, 0, 6.28);
        g.fill();
      }
      // The spark: a soft halo, a thin cross and a bright core.
      const q = project(pointAt(sHead));
      if (!q) return;
      star = { x: q.x, y: q.y };
      glow += (0.32 - glow) * Math.min(1, dt * 2.6);
      const e = Math.min(1.25, glow),
        sc = Math.min(1.6, Math.max(0.6, q.k)),
        sx = q.x,
        sy = q.y;
      const halo = (22 + 46 * e) * sc,
        hg = g.createRadialGradient(sx, sy, 0, sx, sy, halo);
      hg.addColorStop(0, tint(0.38 * e + 0.1));
      hg.addColorStop(0.4, tint(0.12 * e));
      hg.addColorStop(1, tint(0));
      g.fillStyle = hg;
      g.beginPath();
      g.arc(sx, sy, halo, 0, 6.28);
      g.fill();
      const ray = (l: number, w: number, ang: number) => {
        const dx = Math.cos(ang) * l * sc,
          dy = Math.sin(ang) * l * sc,
          lg = g.createLinearGradient(sx - dx, sy - dy, sx + dx, sy + dy);
        lg.addColorStop(0, tint(0));
        lg.addColorStop(0.5, "rgba(255,255,255,0.95)");
        lg.addColorStop(1, tint(0));
        g.strokeStyle = lg;
        g.lineWidth = w;
        g.beginPath();
        g.moveTo(sx - dx, sy - dy);
        g.lineTo(sx + dx, sy + dy);
        g.stroke();
      };
      ray(18 + 30 * e, 1.3, Math.PI / 2);
      ray(22 + 40 * e, 1.3, 0);
      ray(7 + 9 * e, 1, Math.PI / 4);
      ray(7 + 9 * e, 1, -Math.PI / 4);
      const cr = (4 + 3 * e) * sc,
        core = g.createRadialGradient(sx, sy, 0, sx, sy, cr);
      core.addColorStop(0, "#fff");
      core.addColorStop(0.5, "rgba(255,255,255,0.8)");
      core.addColorStop(1, tint(0));
      g.fillStyle = core;
      g.beginPath();
      g.arc(sx, sy, cr, 0, 6.28);
      g.fill();
    }

    // ── the lines: each hangs at its point on the thread, facing you ──────────
    // Split where the spark sits: near the middle, after a comma if close.
    function splitAt(words: string[]) {
      if (words.length < 2) return words.length;
      const total = words.join(" ").length;
      let best = 1,
        score = 1e9,
        run = 0;
      for (let k = 1; k < words.length; k++) {
        run += words[k - 1].length + 1;
        const s = Math.abs(run - total / 2) - (/[,;:]$/.test(words[k - 1]) ? total * 0.18 : 0);
        if (s < score) {
          score = s;
          best = k;
        }
      }
      return best;
    }
    function build(j: number): Rec {
      const L = seq[j];
      const el = document.createElement("div");
      el.className = "line";
      const texts = L.words.map((w) => w.text);
      const cut = splitAt(texts);
      // A few longer words in italics, never two in a row.
      const r = rng(hash(L.text) + j);
      let prev = false;
      const it = texts.map((w) => {
        const yes = !prev && w.replace(/\W/g, "").length >= 5 && r() < 0.42;
        prev = yes;
        return yes;
      });
      const words: HTMLSpanElement[] = [];
      const half = (cls: string, from: number, to: number) => {
        const h = document.createElement("span");
        h.className = `half ${cls}`;
        for (let k = from; k < to; k++) {
          const s = document.createElement("span");
          s.className = `w hid${it[k] ? " it" : ""}`;
          s.dataset.t = texts[k];
          s.textContent = texts[k];
          h.append(s);
          words.push(s);
        }
        return h;
      };
      const gap = document.createElement("span");
      gap.className = "gap";
      el.append(half("a", 0, cut), gap, half("b", cut, texts.length));
      linesBox!.append(el);
      const gx = gap.offsetLeft + gap.offsetWidth / 2,
        gy = el.offsetHeight * 0.62;
      el.style.transformOrigin = `${gx}px ${gy}px`;
      const rec: Rec = { el, words, cut, gx, gy, formed: false, gone: false };
      made.set(j, rec);
      return rec;
    }
    function form(rec: Rec, instant: boolean) {
      rec.formed = true;
      rec.words.forEach((w, k) => {
        const d = k < rec.cut ? rec.cut - 1 - k : k - rec.cut;
        if (instant || reduced.matches) w.classList.remove("hid");
        else setTimeout(() => w.classList.remove("hid"), 40 + d * 60);
      });
    }
    function leave(rec: Rec) {
      if (rec.gone) return;
      rec.gone = true;
      rec.el.classList.add("gone");
      setTimeout(() => rec.el.remove(), 1200);
    }
    function clearLines() {
      linesBox!.textContent = "";
      made = new Map();
    }

    function update(t: number, instant: boolean) {
      const j = Math.max(0, lineAt(t + 0.7));
      for (const [k, rec] of made) {
        const next = seq[k + 1];
        const live = t < (next ? next.start + 0.6 : seq[k].sungEnd + 2.5);
        if (!live || k > j) {
          leave(rec);
          made.delete(k);
        }
      }
      for (let k = Math.max(0, j - 1); k <= j && k < seq.length; k++) {
        const L = seq[k],
          next = seq[k + 1];
        if (t < L.start - 0.7 || t >= (next ? next.start + 0.6 : L.sungEnd + 2.5)) continue;
        const rec = made.get(k) ?? build(k);
        if (!rec.formed && t >= L.start - 0.22) form(rec, instant);
        // Faded once the spark moves on (or a while after a line before a break).
        rec.el.classList.toggle("past", t >= Math.min(leaveAt(k), L.sungEnd + 3));
        rec.words.forEach((w, i) => {
          const on = t >= L.words[i].t0;
          if (on && !w.classList.contains("on")) {
            w.classList.add("on");
            if (!instant) flare(i === 0);
          } else if (!on && w.classList.contains("on")) w.classList.remove("on");
        });
      }
    }
    function place() {
      let main: { x: number; y: number } | null = null;
      for (const [j, rec] of made) {
        const q = project(pointAt(anchorS[j]));
        if (!q) {
          rec.el.style.visibility = "hidden";
          continue;
        }
        rec.el.style.visibility = "";
        const s = Math.min(2.4, Math.max(0.25, q.k));
        rec.el.style.transform = `translate(${(q.x - rec.gx).toFixed(1)}px, ${(q.y - rec.gy).toFixed(1)}px) scale(${s.toFixed(3)})`;
        if (!rec.el.classList.contains("past")) main = q;
      }
      if (main && shade) {
        shade.style.left = `${main.x}px`;
        shade.style.top = `${main.y}px`;
        shade.style.opacity = "1";
      } else if (shade) shade.style.opacity = "0";
    }

    // ── the loop ──────────────────────────────────────────────────────────────
    function frame(ms: number) {
      raf = 0;
      if (!ready) return;
      const now = ms / 1000,
        dt = Math.min(0.1, (ms - last) / 1000);
      last = ms;
      fit();
      const t = (np.positionAt() + lyr.lyrics.offsetMs) / 1000;
      const jump = Math.abs(t - lastPos) > 2.5 || t < lastPos - 0.3;
      if (jump) clearLines();
      lastPos = t;
      if (lyr.synced && seq.length) {
        update(t, jump);
        const s = sparkS(t),
          head = pointAt(s),
          tangent = norm(sub(pointAt(s + 0.4), pointAt(s - 0.4)));
        aim(head, tangent, playing ? dt : 0, jump || reduced.matches, t);
        draw(now, playing ? dt : 0, s);
        place();
      } else {
        g.setTransform(1, 0, 0, 1, 0, 0);
        g.clearRect(0, 0, cv.width, cv.height);
        if (made.size) clearLines();
      }
      // Paused: one frame, then wait (no work while nothing moves).
      if (playing) raf = requestAnimationFrame(frame);
    }
    const wake = () => {
      if (!raf) {
        last = performance.now();
        raf = requestAnimationFrame(frame);
      }
    };

    const ro = new ResizeObserver(() => {
      rectKey = "";
      wake();
    });
    ro.observe(host);
    loadFont().then(() => {
      ready = true;
      rectKey = "";
      clearLines();
      wake();
    });

    const kicks = getCurrentWindow().listen<number>("kick", (e) => {
      if (playing && ready) glow = Math.min(1.25, glow + 0.35 * Math.max(0.35, Math.min(1, e.payload)));
    });
    const stop = $effect.root(() => {
      // New lyrics, clean words or song: a new thread.
      $effect(() => {
        void lyr.lyrics;
        void np.cleanLyrics;
        void np.track?.title;
        plan();
        clearLines();
        lastPos = -1e9;
        wake();
      });
      $effect(() => {
        void scale;
        rectKey = "";
        clearLines();
        wake();
      });
      $effect(() => {
        void playing;
        void lyr.plan;
        void ink;
        wake();
      });
      $effect(() => {
        invoke("want_kicks", { on: playing && !reduced.matches, who: "spark" }).catch(() => {});
      });
    });

    return () => {
      stop();
      invoke("want_kicks", { on: false, who: "spark" }).catch(() => {});
      kicks.then((f) => f());
      cancelAnimationFrame(raf);
      ro.disconnect();
      linesBox && (linesBox.textContent = "");
    };
  });
</script>

<div class="spark" class:light bind:this={box} style:--ink={(ink as Rgb).join(",")}>
  <div class="layer" bind:this={layer} aria-hidden="true">
    <div class="shade" bind:this={shade}></div>
    <canvas bind:this={canvas}></canvas>
    <div class="lines" bind:this={linesBox}></div>
  </div>
  <!-- The line for screen readers (the thread is drawn for the eye). -->
  <p class="sr">{lyr.current ? showLyric(lyr.current.text, np.cleanLyrics) : ""}</p>
</div>

<style>
  .spark {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: clamp(260px, 46vh, 580px);
    pointer-events: none;
    --shade: 0.32;
  }
  .spark.light {
    --shade: 0.5;
  }
  /* The size of the window (set in code): the thread runs off its edges. */
  .layer {
    position: absolute;
    overflow: hidden;
    pointer-events: none;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  /* A soft dark patch under the line being sung, so the light reads on any
     wallpaper. */
  .shade {
    position: absolute;
    left: 0;
    top: 0;
    width: 76%;
    height: 44%;
    translate: -50% -50%;
    opacity: 0;
    transition: opacity 0.6s;
    background: radial-gradient(closest-side, rgba(4, 3, 8, var(--shade)), rgba(4, 3, 8, calc(var(--shade) * 0.5)) 55%, transparent);
  }
  .lines {
    position: absolute;
    inset: 0;
  }
  .lines :global(.line) {
    position: absolute;
    left: 0;
    top: 0;
    display: flex;
    align-items: baseline;
    white-space: nowrap;
    font-family: "Glowtune Spark", Georgia, serif;
    font-optical-sizing: auto;
    font-size: var(--fs, 40px);
    letter-spacing: 0.005em;
    line-height: 1;
    will-change: transform;
  }
  .lines :global(.gap) {
    width: 1.7em;
    flex: none;
  }
  .lines :global(.line.past) {
    opacity: 0;
    filter: blur(4px);
    transition:
      opacity 0.5s,
      filter 0.5s;
  }
  .lines :global(.line.gone) {
    opacity: 0;
    filter: blur(6px);
    transition:
      opacity 0.8s,
      filter 0.8s;
  }
  .lines :global(.w) {
    display: inline-block;
    margin: 0 0.13em;
    color: rgba(255, 255, 255, 0.58);
    font-weight: 340;
    text-shadow: 0 1px 3px rgba(0, 0, 0, 0.45);
    transition:
      font-weight 0.3s,
      color 0.3s,
      text-shadow 0.4s,
      opacity 0.45s,
      filter 0.45s,
      translate 0.45s cubic-bezier(0.2, 1, 0.3, 1);
  }
  .light .lines :global(.w) {
    text-shadow:
      0 1px 3px rgba(0, 0, 0, 0.6),
      0 0 14px rgba(0, 0, 0, 0.35);
  }
  .lines :global(.w.it) {
    font-style: italic;
  }
  /* Each word is as wide as its bold self, so nothing moves when it turns bold. */
  .lines :global(.w::after) {
    content: attr(data-t);
    display: block;
    height: 0;
    overflow: hidden;
    visibility: hidden;
    font-weight: 640;
  }
  .lines :global(.a .w) {
    text-align: right;
  }
  .lines :global(.b .w) {
    text-align: left;
  }
  .lines :global(.w.hid) {
    opacity: 0;
    filter: blur(5px);
  }
  .lines :global(.a .w.hid) {
    translate: 0.5em 0;
  }
  .lines :global(.b .w.hid) {
    translate: -0.5em 0;
  }
  .lines :global(.w.on) {
    color: #fff;
    font-weight: 640;
    text-shadow:
      0 0 22px rgba(var(--ink), 0.45),
      0 1px 3px rgba(0, 0, 0, 0.5);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
  @media (prefers-reduced-motion: reduce) {
    .lines :global(.w),
    .lines :global(.line.past),
    .lines :global(.line.gone),
    .shade {
      transition: none;
    }
  }
</style>
