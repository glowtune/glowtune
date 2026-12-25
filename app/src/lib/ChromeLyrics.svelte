<script lang="ts">
  // "Chrome" lyrics: the line being sung, in polished blackletter metal, set
  // across the screen (long ones take two or three rows). Words still to come
  // are faint and turn solid as they're sung; light slides over the metal and
  // flares on the points of the word being sung.
  //
  //   words ──► drawn once, small (here) ──► shaped (chromeWorker.ts)
  //         ──► kept on the graphics card ──► lit every frame (chromeMetal.ts)
  //
  // The next line's words are shaped ahead, off the page's thread.
  import { onMount } from "svelte";
  import type { LyricsFollower } from "./lyrics.svelte";
  import { np } from "./nowPlaying.svelte";
  import { showLyric } from "./clean";
  import { clamp01, hash, lyricColors, timeLine, type TimedWord } from "./lyricKit";
  import { metal, type Metal, type Word } from "./chromeMetal";
  import type { Answer, Ask } from "./chromeWorker";
  import { setLine, spans, type Rows, type Span } from "./chromeLine";
  import latin from "@fontsource/pirata-one/files/pirata-one-latin-400-normal.woff2?url";
  import latinExt from "@fontsource/pirata-one/files/pirata-one-latin-ext-400-normal.woff2?url";

  let {
    lyr,
    playing = true,
    scale = 1,
  }: { lyr: LyricsFollower; playing?: boolean; scale?: number } = $props();

  let box: HTMLDivElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  const colors = $derived(lyricColors(np.palette));

  let fontReady: Promise<unknown> | null = null;
  function loadFont() {
    if (!fontReady) {
      const faces = [
        new FontFace("Glowtune Chrome", `url(${latin}) format("woff2")`),
        new FontFace("Glowtune Chrome", `url(${latinExt}) format("woff2")`, {
          unicodeRange: "U+0100-02BA,U+02BD-02C5,U+02C7-02CC,U+02CE-02D7,U+02DD-02FF,U+1E00-1E9F",
        }),
      ];
      faces.forEach((f) => document.fonts.add(f));
      fontReady = Promise.all(faces.map((f) => f.load())).catch(() => {});
    }
    return fontReady;
  }

  onMount(() => {
    const host = box!,
      cv = canvas!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    /** Letter size the words are shaped at. */
    const EM = 150,
      PAD = 26,
      /** Shaped words kept: this line, the next and some of the last. */
      KEEP = 48,
      GAP = EM * 0.24,
      ROW = EM * 1.18,
      FACE = '"Glowtune Chrome", "Bricolage Grotesque Variable", "Nirmala UI", system-ui, sans-serif';
    type Made = { word: Word | null; w: number; h: number; ink: number; up: number; tips: { x: number; y: number }[]; seed: number };
    type Line = { words: (TimedWord & { show: string })[]; t0: number; t1: number; set: Rows | null };
    let m: Metal | null = null,
      raf = 0,
      ready = false,
      before = 0,
      lines: Line[] = [],
      when: Span[] = [],
      ox = 0,
      oy = 0,
      W = 1,
      H = 1,
      K = 1,
      blank = true,
      asked = 0;
    const made = new Map<string, Made>(),
      waiting = new Map<number, Made>();

    const worker = new Worker(new URL("./chromeWorker.ts", import.meta.url), { type: "module" });
    worker.onmessage = (e: MessageEvent<Answer>) => {
      const s = waiting.get(e.data.id);
      waiting.delete(e.data.id);
      if (!s || !m) return;
      s.word = m.word(e.data.data, s.w, s.h);
      s.tips = e.data.tips;
      wake();
    };

    const pen = document.createElement("canvas"),
      g = pen.getContext("2d", { willReadFrequently: true })!;
    function get(text: string): Made {
      const had = made.get(text);
      if (had) {
        // Back to the end: the oldest is let go first.
        made.delete(text);
        made.set(text, had);
        return had;
      }
      const font = () => {
        g.font = `400 ${EM}px ${FACE}`;
        g.letterSpacing = `${EM * 0.05}px`;
        g.textBaseline = "alphabetic";
      };
      font();
      const mt = g.measureText(text),
        left = Math.max(0, mt.actualBoundingBoxLeft),
        ink = Math.ceil(left + Math.max(mt.width, mt.actualBoundingBoxRight)),
        up = Math.ceil(Math.max(EM * 0.86, mt.actualBoundingBoxAscent)),
        down = Math.ceil(Math.max(EM * 0.26, mt.actualBoundingBoxDescent));
      const w = (pen.width = ink + PAD * 2),
        h = (pen.height = up + down + PAD * 2);
      font();
      g.fillText(text, PAD + left, PAD + up);
      const seed = hash(text),
        s: Made = {
          word: null,
          w,
          h,
          ink,
          up,
          tips: [],
          seed: (seed % 97) / 7,
        };
      const ask: Ask = { id: ++asked, rgba: g.getImageData(0, 0, w, h).data.buffer as ArrayBuffer, w, h, em: EM, round: 8 };
      waiting.set(ask.id, s);
      worker.postMessage(ask, [ask.rgba]);
      made.set(text, s);
      if (made.size > KEEP) {
        const [k, old] = made.entries().next().value!;
        if (old.word) m?.free(old.word);
        made.delete(k);
        for (const [id, q] of waiting) if (q === old) waiting.delete(id);
      }
      return s;
    }
    function forget() {
      for (const s of made.values()) if (s.word) m?.free(s.word);
      made.clear();
      waiting.clear();
    }

    /** The canvas: the lyrics box and some room around it, inside the window. */
    function fit() {
      const r = host.getBoundingClientRect(),
        sf = r.width / (host.offsetWidth || 1) || 1;
      W = Math.max(1, host.offsetWidth);
      H = Math.max(1, host.offsetHeight);
      const room = (want: number, there: number) => Math.max(0, Math.min(want, there / sf));
      const l = room(W * 0.05, r.left),
        t = room(H * 0.32, r.top),
        rt = room(W * 0.05, innerWidth - r.right),
        b = room(H * 0.32, innerHeight - r.bottom);
      K = Math.min(2, devicePixelRatio || 1) * sf;
      ox = l;
      oy = t;
      Object.assign(cv.style, { left: `${-l}px`, top: `${-t}px`, width: `${W + l + rt}px`, height: `${H + t + b}px` });
      const w = Math.max(1, Math.round((W + l + rt) * K)),
        h = Math.max(1, Math.round((H + t + b) * K));
      if (cv.width !== w || cv.height !== h) {
        cv.width = w;
        cv.height = h;
      }
      blank = false;
      for (const l of lines) l.set = null;
    }

    function plan() {
      const all = lyr.synced ? lyr.lyrics.lines : [];
      lines = all
        .map((_, i) => {
          const words = timeLine(all, i, np.cleanLyrics).words.map((w) => ({
            ...w,
            show: w.text.replace(/^[^\p{L}\p{M}\p{N}]+|[^\p{L}\p{M}\p{N}!?]+$/gu, "").toLowerCase() || w.text,
          }));
          return { words, t0: words[0]?.t0 ?? 0, t1: words.at(-1)?.t1 ?? 0, set: null };
        })
        .filter((l) => l.words.length);
      when = spans(lines);
    }

    const twinkle = (t: number, i: number, speed: number) => Math.pow(Math.max(0, Math.sin(t * speed + i * 2.4)), 10);
    const ease = (x: number) => ((x = clamp01(x)), x * x * (3 - 2 * x));

    function paint(t: number) {
      let a = 0,
        b = lines.length;
      while (a < b) {
        const c = (a + b) >> 1;
        if (when[c].from <= t) a = c + 1;
        else b = c;
      }
      const i = a - 1;
      // The words ahead are made while there's time: one a frame.
      ahead: for (let j = Math.max(0, i); j < Math.min(lines.length, Math.max(0, i) + 2); j++)
        for (const w of lines[j].words)
          if (!made.has(w.show)) {
            get(w.show);
            break ahead;
          }
      m!.clear();
      let drew = false;
      // The line before is still leaving while this one comes in.
      for (let j = Math.max(0, i - 1); j <= i; j++) if (t < when[j].to + 0.1) drew = line(j, t) || drew;
      blank = !drew;
    }

    function line(j: number, t: number) {
      const l = lines[j],
        still = reduced.matches,
        // In by the time its first word is sung. It leaves as its own last word
        // ends, in a blink, so two lines never stand in one place.
        leave = Math.max(when[j].to - 0.1, Math.min(when[j].to, l.t1)),
        come = clamp01((t - when[j].from) / Math.max(0.1, Math.min(0.4, l.t0 - when[j].from))),
        go = clamp01((t - leave) / 0.1),
        shown = come * (1 - go);
      if (shown <= 0) return false;
      const shapes = l.words.map((w) => get(w.show)),
        set = (l.set ??= setLine(
          shapes.map((s) => s.ink),
          GAP,
          ROW,
          W * 0.98,
          H * 1.05,
          (Math.min(H * 0.34, W * 0.13) * scale) / EM,
        )),
        k = set.k,
        tint = colors.main.map((v) => v / 255),
        time = still ? 0 : t,
        drift = still ? 0 : (Math.pow(1 - come, 3) - go * go) * H * 0.12;
      set.rows.forEach((row, r) => {
        let x = W / 2 - (set.widths[r] * k) / 2;
        // A row's letters stand on this line; the block sits in the box's middle.
        const base = H / 2 + ((r - set.rows.length / 2) * ROW + EM * 0.82) * k + drift;
        for (const n of row) {
          const s = shapes[n],
            w = l.words[n],
            at = x;
          x += (s.ink + GAP) * k;
          if (!s.word) continue;
          const sung = ease((t - w.t0 + 0.04) / 0.16),
            now = t >= w.t0 - 0.04 && t < Math.max(w.t1, w.t0 + 0.25),
            // It lifts a touch as it's sung, and settles.
            pop = still ? 0 : sung * Math.exp(-Math.max(0, t - w.t0) * 5) * 0.07,
            q = k * (1 + pop),
            left = at - PAD * q - (s.ink * (q - k)) / 2,
            top = base - (PAD + s.up) * q + EM * 0.35 * (q - k),
            alpha = (0.3 + 0.7 * sung) * shown;
          m!.draw(s.word, (ox + left) * K, (oy + top) * K, s.w * q * K, s.h * q * K, {
            tint,
            time: time + s.seed,
            alpha,
            seed: s.seed,
            depth: Math.max(0.4, k * 0.9) * K,
          });
          if (!now) continue;
          s.tips.forEach((p, c) => {
            const hit = c < 2 && !still ? Math.exp(-Math.max(0, t - w.t0 - 0.05) * 7) : 0,
              v = Math.max(twinkle(time, c + s.seed, 1.6 + (c % 3) * 0.5), hit);
            if (v < 0.03) return;
            m!.flare((ox + left + p.x * q) * K, (oy + top + p.y * q) * K, EM * k * (0.34 + 0.16 * ((c * 7) % 3)) * (0.7 + 0.5 * v) * K, v * alpha);
          });
        }
      });
      return true;
    }

    function frame(now: number) {
      raf = 0;
      if (!ready || !m) return;
      // At most ~60 a second, whatever the screen does.
      if (!playing || now - before >= 1000 / 63) {
        before = now;
        if (lines.length) paint((np.positionAt() + lyr.lyrics.offsetMs) / 1000);
        else m.clear();
      }
      // Paused: one frame, then wait (no work while nothing moves).
      if (playing) raf = requestAnimationFrame(frame);
    }
    function wake() {
      if (!raf) raf = requestAnimationFrame(frame);
    }
    const again = () => {
      fit();
      wake();
    };
    const lost = (e: Event) => {
      e.preventDefault();
      made.clear();
      waiting.clear();
      m = null;
    };
    const restored = () => {
      m = metal(cv);
      again();
    };
    cv.addEventListener("webglcontextlost", lost);
    cv.addEventListener("webglcontextrestored", restored);
    const ro = new ResizeObserver(again);
    ro.observe(host);
    addEventListener("resize", again);
    m = metal(cv);
    loadFont().then(() => {
      ready = true;
      forget();
      again();
    });

    const stop = $effect.root(() => {
      $effect(() => {
        void lyr.lyrics;
        void np.cleanLyrics;
        plan();
        wake();
      });
      $effect(() => {
        void colors;
        void scale;
        void playing;
        void lyr.plan;
        again();
      });
    });
    return () => {
      stop();
      cancelAnimationFrame(raf);
      ready = false;
      cv.removeEventListener("webglcontextlost", lost);
      cv.removeEventListener("webglcontextrestored", restored);
      removeEventListener("resize", again);
      ro.disconnect();
      worker.terminate();
      forget();
      m?.end();
      m = null;
    };
  });
</script>

<div class="chrome" bind:this={box}>
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  <!-- The line for screen readers (the metal is drawn for the eye). -->
  <p class="sr">{lyr.current ? showLyric(lyr.current.text, np.cleanLyrics) : ""}</p>
</div>

<style>
  .chrome {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: clamp(240px, 46vh, 580px);
    pointer-events: none;
  }
  canvas {
    position: absolute;
    max-width: none;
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
