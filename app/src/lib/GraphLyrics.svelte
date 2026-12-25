<script lang="ts">
  // "Graph" lyrics: the song as one long graph. The big words of a line sit on
  // a wandering line of the album's colour, the small ones hang off them on
  // thin threads, and the next line grows out of the last word. The view
  // follows the singing; a line that's over goes soft and fades behind.
  //
  //   song position ──► which words, threads and points are drawn, and where
  //                     the view is (nothing else, so a seek just works)
  //   kick (beat thread, while this style is on) ──► the points light up
  //
  // One canvas, a little bigger than the lyrics box so older lines can run
  // off and fade. Each word is drawn once into its own small picture and only
  // moved after that. The layout is adapted from LyricalStudio (MIT), see
  // graphLayout.ts.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { LyricsFollower } from "./lyrics.svelte";
  import { np } from "./nowPlaying.svelte";
  import { showLyric } from "./clean";
  import { clamp01, css, kickEnvelope, lyricColors, timeLine, type Rgb } from "./lyricKit";
  import { buildGraph, cameraAt, lineAt, type Graph, type Placed } from "./graphLayout";

  let {
    lyr,
    playing = true,
    light = false,
    scale = 1,
  }: { lyr: LyricsFollower; playing?: boolean; light?: boolean; scale?: number } = $props();

  let box: HTMLDivElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  const colors = $derived(lyricColors(np.palette));
  /** The two line colours, taking turns: the song's second and third. */
  const tones = $derived([colors.second, lyricColors([np.palette[2] ?? np.palette[1] ?? np.palette[0] ?? "#6fa8ff"]).main] as [Rgb, Rgb]);

  onMount(() => {
    const host = box!,
      cv = canvas!,
      c = cv.getContext("2d")!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    const FACE = '"Bricolage Grotesque Variable", "Segoe UI Variable Display", system-ui, sans-serif';
    let raf = 0,
      ready = false,
      rectKey = "",
      /** The box in the canvas, its size, and canvas px per layout px. */
      ox = 0,
      oy = 0,
      W = 1,
      H = 1,
      K = 1,
      graph: Graph = { placed: [], moves: [] },
      drawn = "",
      kickAt = -1e9,
      kickPow = 0;

    // ── sizes ───────────────────────────────────────────────────────────────
    // Words are measured and drawn at 100 px and scaled, so the letter shapes
    // are the same at every size.
    const wide = new Map<string, number>();
    function width(text: string, px: number) {
      const k = text.toUpperCase();
      let w = wide.get(k);
      if (w === undefined) {
        c.font = `800 100px ${FACE}`;
        w = c.measureText(k).width / 100;
        wide.set(k, w);
      }
      return w * px;
    }
    /** The canvas: the lyrics box and some room around it, inside the window. */
    function fit() {
      const r = host.getBoundingClientRect(),
        key = [r.left, r.top, r.width, r.height, innerWidth, innerHeight, devicePixelRatio, scale].join("|");
      if (key === rectKey) return;
      rectKey = key;
      const sf = r.width / (host.offsetWidth || 1) || 1; // the scene's own scale on the box
      W = Math.max(1, host.offsetWidth);
      H = Math.max(1, host.offsetHeight);
      const room = (want: number, there: number) => Math.max(0, Math.min(want, there / sf));
      const l = room(W * 0.14, r.left),
        t = room(H * 0.45, r.top),
        rt = room(W * 0.14, innerWidth - r.right),
        b = room(H * 0.2, innerHeight - r.bottom);
      K = Math.min(2, devicePixelRatio || 1) * sf;
      ox = l;
      oy = t;
      Object.assign(cv.style, { left: `${-l}px`, top: `${-t}px`, width: `${W + l + rt}px`, height: `${H + t + b}px` });
      cv.width = Math.max(1, Math.round((W + l + rt) * K));
      cv.height = Math.max(1, Math.round((H + t + b) * K));
      cv.style.setProperty("--fl", `${l}px`);
      cv.style.setProperty("--fr", `${rt}px`);
      cv.style.setProperty("--ft", `${t}px`);
      cv.style.setProperty("--fb", `${b}px`);
      plan();
    }

    function plan() {
      forget();
      const lines = lyr.synced ? lyr.lyrics.lines.map((_, i) => timeLine(lyr.lyrics.lines, i, np.cleanLyrics)) : [];
      const big = Math.min(W * 0.078, Math.max(H * 0.135, 54)) * scale;
      graph = buildGraph(lines, np.track?.title ?? "", width, { W, H, big });
    }

    // ── pictures ────────────────────────────────────────────────────────────
    type Pic = { o: HTMLCanvasElement; l: number; t: number; w: number; h: number };
    let words = new Map<string, Pic>(),
      softs = new Map<number, Pic>(),
      dots = new Map<string, HTMLCanvasElement>();
    function forget() {
      words.clear();
      softs.clear();
      dots.clear();
      drawn = "";
    }
    /** Only the lines still on show keep their pictures. */
    function tidy(k: number) {
      for (const i of softs.keys()) if (i < k - 3 || i > k) softs.delete(i);
      for (const key of words.keys()) {
        const i = +key.slice(0, key.indexOf(":"));
        if (i < k - 1 || i > k) words.delete(key);
      }
    }
    /** One word with its glow, its start on the baseline at (0, 0). */
    function word(i: number, j: number): Pic {
      const key = `${i}:${j}`,
        had = words.get(key);
      if (had) return had;
      const p = graph.placed[i],
        q = p.n[j],
        on = p.lit.has(j),
        ink = on ? css(colors.main) : "#ffffff";
      const pad = q.f * 0.45 + 4,
        w = width(q.text, q.f) + pad * 2,
        h = q.f * 1.5 + pad * 2,
        o = document.createElement("canvas");
      o.width = Math.ceil(w * K);
      o.height = Math.ceil(h * K);
      const g = o.getContext("2d")!,
        s = (q.f / 100) * K;
      g.setTransform(s, 0, 0, s, pad * K, (pad + q.f * 1.1) * K);
      g.font = `800 100px ${FACE}`;
      g.fillStyle = ink;
      if (light) {
        // Over a picture or a bright wallpaper: a dark edge, so it reads.
        g.shadowColor = "rgba(0,0,0,.6)";
        g.shadowBlur = q.f * 0.24 * K;
        g.fillText(q.text, 0, 0);
        g.shadowBlur = q.f * 0.1 * K;
      } else {
        g.shadowColor = on ? css(colors.main) : "rgba(255,255,255,.55)";
        g.shadowBlur = q.f * (on ? 0.17 : 0.1) * K;
      }
      g.fillText(q.text, 0, 0);
      const pic = { o, l: -pad, t: -(pad + q.f * 1.1), w: o.width / K, h: o.height / K };
      words.set(key, pic);
      return pic;
    }
    /** The light round a point on a kick. */
    function dot(col: string) {
      let o = dots.get(col);
      if (!o) {
        o = document.createElement("canvas");
        o.width = o.height = 64;
        const g = o.getContext("2d")!,
          q = g.createRadialGradient(32, 32, 0, 32, 32, 32);
        q.addColorStop(0, col);
        q.addColorStop(0.35, col.replace(/,1\)$/, ",.45)"));
        q.addColorStop(1, col.replace(/,1\)$/, ",0)"));
        g.fillStyle = q;
        g.fillRect(0, 0, 64, 64);
        dots.set(col, o);
      }
      return o;
    }
    /** A line that's over: blurred once into its own picture. */
    function soft(i: number): Pic {
      const had = softs.get(i);
      if (had) return had;
      const p = graph.placed[i],
        pts = p.e.flatMap((e) => e.pts),
        xs = [p.b.l, p.b.r, ...pts.map((q) => q.x)],
        ys = [p.b.t, p.b.b, ...pts.map((q) => q.y)],
        pad = 30;
      const l = Math.min(...xs) - pad,
        t = Math.min(...ys) - pad,
        w = Math.max(...xs) - l + pad,
        h = Math.max(...ys) - t + pad;
      const half = K / 2,
        sharp = document.createElement("canvas"),
        o = document.createElement("canvas");
      sharp.width = o.width = Math.ceil(w * half);
      sharp.height = o.height = Math.ceil(h * half);
      const m = sharp.getContext("2d")!;
      m.setTransform(half, 0, 0, half, -l * half, -t * half);
      drawLine(m, i, p, 1e6, 0);
      const g = o.getContext("2d")!;
      g.filter = `blur(${2.2 * half}px)`;
      g.drawImage(sharp, 0, 0);
      sharp.width = sharp.height = 0;
      const pic = { o, l, t, w: o.width / half, h: o.height / half };
      softs.set(i, pic);
      return pic;
    }

    // ── drawing ─────────────────────────────────────────────────────────────
    const still = () => reduced.matches;
    const out = (x: number) => 1 - Math.pow(1 - clamp01(x), 4);
    const io = (x: number) => ((x = clamp01(x)), x * x * (3 - 2 * x));
    const back = (x: number) => ((x = clamp01(x) - 1), 1 + 2.4 * x * x * x + 1.4 * x * x);

    function drawLine(g: CanvasRenderingContext2D, i: number, p: Placed, t: number, flash: number) {
      const col = css(tones[p.tone]);
      g.lineCap = "round";
      for (const e of p.e) {
        const a = still() ? (t >= e.t0 ? 1 : 0) : out((t - e.t0) / e.d);
        if (a <= 0) continue;
        g.setLineDash([e.L * a, e.L * 2]);
        g.beginPath();
        g.moveTo(e.pts[0].x, e.pts[0].y);
        g.bezierCurveTo(e.pts[1].x, e.pts[1].y, e.pts[2].x, e.pts[2].y, e.pts[3].x, e.pts[3].y);
        if (light) {
          g.globalAlpha = 0.28;
          g.strokeStyle = "#000";
          g.lineWidth = Math.max(1, e.w) + 2.5;
          g.stroke();
        }
        g.strokeStyle = e.hair ? "#fff" : col;
        g.globalAlpha = e.hair ? 0.5 : 1;
        g.lineWidth = Math.max(1, e.w);
        g.stroke();
      }
      g.setLineDash([]);
      p.n.forEach((q, j) => {
        const from = q.leaf ? Math.max(q.t0, p.n[q.par].t0 - 0.2) : q.t0;
        if (t > from) {
          const rad = (q.leaf ? 4 : 7) * p.s * (still() ? 1 : back((t - from) / 0.45));
          if (!q.leaf && flash > 0.01) {
            const R = rad + 24 * p.s;
            g.globalAlpha = flash * 0.85;
            g.drawImage(dot(col), q.x - R, q.y - R, R * 2, R * 2);
          }
          g.globalAlpha = clamp01((t - from) / 0.2);
          g.fillStyle = q.leaf ? "#fff" : col;
          g.beginPath();
          g.arc(q.x, q.y, Math.max(0, rad), 0, 7);
          g.fill();
        }
        const a = (t - q.t0) / 0.5;
        if (a <= 0) return;
        const e = still() ? 1 : out(a),
          sc = 0.85 + 0.15 * e,
          x = q.x + (q.leaf ? 8 : 10) * p.s,
          y = (q.leaf ? q.y + 4 * p.s + q.f * 0.8 : q.y - 10 * p.s) + 6 * (1 - e),
          pic = word(i, j);
        g.globalAlpha = clamp01(a * 1.6);
        g.drawImage(pic.o, x + pic.l * sc, y + pic.t * sc, pic.w * sc, pic.h * sc);
      });
      g.globalAlpha = 1;
    }

    let spare: CanvasRenderingContext2D | null = null;
    /** A second sheet: a line fades as a whole there, so overlaps don't show. */
    function sheet() {
      spare ??= document.createElement("canvas").getContext("2d")!;
      if (spare.canvas.width !== cv.width || spare.canvas.height !== cv.height) {
        spare.canvas.width = cv.width;
        spare.canvas.height = cv.height;
      } else {
        spare.setTransform(1, 0, 0, 1, 0, 0);
        spare.clearRect(0, 0, cv.width, cv.height);
      }
      return spare;
    }

    function clear() {
      c.setTransform(1, 0, 0, 1, 0, 0);
      c.clearRect(0, 0, cv.width, cv.height);
    }
    function paint(t: number, flash: number) {
      const { placed, moves } = graph,
        k = lineAt(placed, t);
      if (k < 0) {
        if (drawn !== "none") clear();
        drawn = "none";
        return;
      }
      const cam = cameraAt(moves, t, still()),
        rest = 1 - 0.7 * io((t - placed[k].rest) / 1.6);
      // Nothing moved since the last frame (a held word, a break): leave it.
      const p = placed[k],
        newest = p.n.reduce((a, q) => (q.t0 <= t ? Math.max(a, q.t0) : a), p.start);
      const quiet = t - newest > 1.5 && flash < 0.01 && (rest === 1 || rest < 0.301);
      const now = `${k}|${cam.x.toFixed(1)}|${cam.y.toFixed(1)}|${rest.toFixed(2)}`;
      if (quiet && drawn === now) return;
      drawn = quiet ? now : "";
      tidy(k);
      clear();
      const at = (g: CanvasRenderingContext2D) => g.setTransform(K, 0, 0, K, (ox + cam.x) * K, (oy + cam.y) * K);
      for (let i = Math.max(0, k - 3); i <= k; i++) {
        const gone = (n: number) => (placed[i + n] && i + n <= k ? io((t - placed[i + n].start + 0.15) / 0.9) : 0);
        const op = (1 - 0.42 * gone(1) - 0.2 * gone(2) - 0.38 * gone(3)) * rest,
          blur = i < k ? io((t - placed[i + 1].start) / 1.1) : 0;
        if (op <= 0.01) continue;
        if (blur < 1) {
          if (op > 0.995) {
            at(c);
            drawLine(c, i, placed[i], t, flash);
          } else {
            const g = sheet();
            at(g);
            drawLine(g, i, placed[i], t, i === k ? flash : 0);
            c.setTransform(1, 0, 0, 1, 0, 0);
            c.globalAlpha = op * (1 - blur);
            c.drawImage(g.canvas, 0, 0);
            c.globalAlpha = 1;
          }
        }
        if (blur > 0) {
          const q = soft(i);
          at(c);
          c.globalAlpha = op * blur;
          c.drawImage(q.o, q.l, q.t, q.w, q.h);
          c.globalAlpha = 1;
        }
      }
    }

    function frame(now: number) {
      raf = 0;
      if (!ready) return;
      fit();
      const t = (np.positionAt() + lyr.lyrics.offsetMs) / 1000;
      paint(t, still() ? 0 : kickEnvelope((now - kickAt) / 1000, kickPow));
      // Paused: one frame, then wait (no work while nothing moves).
      if (playing) raf = requestAnimationFrame(frame);
    }
    const wake = () => {
      if (!raf) raf = requestAnimationFrame(frame);
    };
    const again = () => {
      rectKey = "";
      wake();
    };

    const ro = new ResizeObserver(again);
    ro.observe(host);
    addEventListener("resize", again);
    // Measure only with the real letters.
    document.fonts
      .load(`800 100px ${FACE}`)
      .catch(() => {})
      .then(() => {
        ready = true;
        wide.clear();
        again();
      });

    const kicks = getCurrentWindow().listen<number>("kick", (e) => {
      kickAt = performance.now();
      kickPow = Math.max(0.35, Math.min(1, e.payload));
    });
    const stop = $effect.root(() => {
      // New lyrics, clean words, size: a new graph.
      $effect(() => {
        void lyr.lyrics;
        void np.cleanLyrics;
        void np.track?.title;
        void scale;
        again();
      });
      // New colours: the same graph, drawn afresh.
      $effect(() => {
        void colors;
        void tones;
        void light;
        forget();
        wake();
      });
      $effect(() => {
        void playing;
        void lyr.plan;
        wake();
      });
      $effect(() => {
        invoke("want_kicks", { on: playing && !reduced.matches, who: "graph" }).catch(() => {});
      });
    });

    return () => {
      stop();
      invoke("want_kicks", { on: false, who: "graph" }).catch(() => {});
      kicks.then((f) => f());
      cancelAnimationFrame(raf);
      removeEventListener("resize", again);
      ro.disconnect();
      forget();
    };
  });
</script>

<div class="graph" bind:this={box}>
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  <!-- The line for screen readers (the graph is drawn for the eye). -->
  <p class="sr">{lyr.current ? showLyric(lyr.current.text, np.cleanLyrics) : ""}</p>
</div>

<style>
  .graph {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: clamp(240px, 46vh, 580px);
    pointer-events: none;
  }
  /* Older lines run off past the box and fade out there. */
  canvas {
    position: absolute;
    max-width: none;
    mask-image: linear-gradient(to right, transparent, #000 var(--fl, 0px), #000 calc(100% - var(--fr, 0px)), transparent),
      linear-gradient(to bottom, transparent, #000 var(--ft, 0px), #000 calc(100% - var(--fb, 0px)), transparent);
    mask-composite: intersect;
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
