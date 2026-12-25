<script lang="ts">
  // "Spiral" lyrics: the song is one long line of type wound onto a smooth
  // spiral. The words being sung pass along the bottom, large and upright;
  // what's next is already on its way out from the middle, and what's been
  // sung turns away over the top, soft and fading.
  //
  //   song position ──► the view's place on the line ──► each letter's spot
  //                     on the spiral (spiralLine.ts; a seek just works)
  //
  // Two canvases, a little bigger than the lyrics box: the sharp one, and a
  // small blurred one for the past. Each letter is drawn once with its shadow
  // (and once with its glow) and only stamped after that.
  import { onMount } from "svelte";
  import type { LyricsFollower } from "./lyrics.svelte";
  import { np } from "./nowPlaying.svelte";
  import { showLyric } from "./clean";
  import { clamp01, css, lyricColors, timeLine } from "./lyricKit";
  import { curve, firstFrom, fitBox, lineView, MIDDLE, setSong, viewAt, type Curve, type Letter, type Song, type Spot } from "./spiralLine";

  let {
    lyr,
    playing = true,
    light = false,
    scale = 1,
  }: { lyr: LyricsFollower; playing?: boolean; light?: boolean; scale?: number } = $props();

  let box: HTMLDivElement | undefined = $state();
  let sharp: HTMLCanvasElement | undefined = $state();
  let past: HTMLCanvasElement | undefined = $state();
  const colors = $derived(lyricColors(np.palette));

  onMount(() => {
    const host = box!,
      cvs = [sharp!, past!],
      cs = cvs.map((c) => c.getContext("2d")!);
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    const FACE = '"Bricolage Grotesque Variable", "Nirmala UI", "Segoe UI Variable Display", system-ui, sans-serif';
    const font = (px: number) => `640 ${px}px ${FACE}`;
    let raf = 0,
      ready = false,
      rectKey = "",
      last = 0,
      /** The spiral's middle in the canvases, its height, and canvas px per layout px. */
      cx = 0,
      cy = 0,
      H = 1,
      K = 1,
      /** Biggest letter picture needed (px). */
      top = 100,
      line: Curve | null = null,
      song: Song = { letters: [], keys: [[0, 0]], lines: [] };
    const spot: Spot = { x: 0, y: 0, a: 0, em: 0, th: 0 };

    const ruler = document.createElement("canvas").getContext("2d")!;
    const wide = new Map<string, number>();
    /** A text's width in ems, set a touch open. */
    function width(text: string) {
      let w = wide.get(text);
      if (w === undefined) {
        ruler.font = font(100);
        ruler.letterSpacing = "2px";
        w = ruler.measureText(text).width / 100;
        wide.set(text, w);
      }
      return w;
    }

    function fit() {
      const r = host.getBoundingClientRect(),
        key = [r.left, r.top, r.width, r.height, innerWidth, innerHeight, devicePixelRatio, scale].join("|");
      if (key === rectKey) return;
      rectKey = key;
      const sf = r.width / (host.offsetWidth || 1) || 1, // the scene's own scale on the box
        W = Math.max(1, host.offsetWidth),
        Hb = Math.max(1, host.offsetHeight),
        f = fitBox(W, Hb),
        mid = MIDDLE(f.wide);
      H = f.h;
      const room = (want: number, there: number) => Math.max(0, Math.min(want, there / sf));
      const l = room(H * 0.3, r.left),
        t = room(H * 0.15, r.top),
        rt = room(H * 0.16, innerWidth - r.right),
        b = room(H * 0.1, innerHeight - r.bottom);
      K = Math.min(2, devicePixelRatio || 1) * sf;
      cx = l + W / 2 + mid.x * H;
      cy = t + Hb / 2 + mid.y * H;
      cvs.forEach((cv, i) => {
        const k = i ? 0.5 * sf : K;
        Object.assign(cv.style, { left: `${-l}px`, top: `${-t}px`, width: `${W + l + rt}px`, height: `${Hb + t + b}px` });
        cv.width = Math.max(1, Math.round((W + l + rt) * k));
        cv.height = Math.max(1, Math.round((Hb + t + b) * k));
        cs[i].imageSmoothingQuality = "medium";
        for (const [n, v] of [["l", l], ["r", rt], ["t", t], ["b", b]] as const) cv.style.setProperty(`--f${n}`, `${v}px`);
      });
      cvs[1].style.filter = `blur(${(H * 0.0046).toFixed(2)}px)`;
      line = curve(f.wide, scale);
      top = Math.min(220, Math.max(40, Math.ceil(line.at(-1.2, spot).em * H * K)));
      stamps.clear();
    }

    function plan() {
      const lines = lyr.synced ? lyr.lyrics.lines.map((_, i) => timeLine(lyr.lyrics.lines, i, np.cleanLyrics)) : [];
      song = setSong(lines, width);
    }

    // ── letters ─────────────────────────────────────────────────────────────
    type Stamp = { o: HTMLCanvasElement; w: number; h: number; up: number };
    const stamps = new Map<string, Stamp>();
    /** One letter with its shadow or its glow, in three sizes; measured in ems. */
    function stamp(ch: string, glow: boolean, px: number): Stamp {
      const key = `${glow ? "g" : "s"}${px}${ch}`,
        had = stamps.get(key);
      if (had) return had;
      // A long song in a script with many letters: start over now and then.
      if (stamps.size > 320) stamps.clear();
      ruler.font = font(px);
      ruler.letterSpacing = "0px";
      const pad = Math.ceil(px * 0.45),
        up = Math.ceil(px * 1.15) + pad,
        o = document.createElement("canvas");
      o.width = Math.ceil(ruler.measureText(ch).width) + pad * 2;
      o.height = up + Math.ceil(px * 0.45) + pad;
      const g = o.getContext("2d")!;
      g.font = font(px);
      g.textAlign = "center";
      g.fillStyle = "#fff";
      g.shadowColor = glow ? css(colors.main) : light ? "rgba(4,8,20,.8)" : "rgba(0,0,0,.6)";
      g.shadowBlur = px * (glow ? 0.34 : light ? 0.24 : 0.16);
      g.shadowOffsetY = glow ? 0 : px * 0.02;
      g.fillText(ch, o.width / 2, up);
      const s = { o, w: o.width / px, h: o.height / px, up: up / px };
      stamps.set(key, s);
      return s;
    }

    function letter(l: Letter, t: number) {
      const p = spot,
        inn = clamp01((p.th - 1.2) / 9.5),
        out = clamp01((-p.th - 1.05) / 1.35),
        age = t - l.t1,
        lit = clamp01((t - l.t0) / 0.14) * (1 - 0.45 * clamp01(age / 1.6));
      const alpha = ((light ? 0.6 : 0.46) + (light ? 0.4 : 0.54) * lit) * Math.pow(1 - inn, light ? 0.95 : 1.1) * (1 - out);
      if (alpha < 0.015) return;
      const i = p.th < -2 ? 1 : 0,
        c = cs[i],
        k = i ? cvs[1].width / cvs[0].width : 1,
        em = p.em * H * K * k,
        cos = Math.cos(p.a) * em,
        sin = Math.sin(p.a) * em;
      c.setTransform(cos, sin, -sin, cos, (cx + p.x * H) * K * k, (cy + p.y * H) * K * k);
      const px = em > top * 0.55 ? top : em > top * 0.27 ? Math.ceil(top / 2) : Math.ceil(top / 4);
      const hot = t < l.t0 - 0.04 ? 0 : t < Math.max(l.t1, l.t0 + 0.12) ? 1 : clamp01(1 - age / 0.35);
      const put = (glow: boolean, a: number) => {
        const s = stamp(l.ch, glow, px);
        c.globalAlpha = a;
        c.drawImage(s.o, -s.w / 2, -s.up, s.w, s.h);
      };
      if (hot < 1) put(false, alpha);
      if (hot > 0) put(true, alpha * hot);
    }

    let blank = [true, true];
    function paint(t: number, now: number) {
      const still = reduced.matches,
        pos = still ? lineView(song.lines, t) : viewAt(song.keys, t),
        tilt = -0.05 + (still ? 0 : 0.02 * Math.sin(now * 0.00021));
      cs.forEach((c, i) => {
        if (blank[i]) return;
        c.setTransform(1, 0, 0, 1, 0, 0);
        c.clearRect(0, 0, cvs[i].width, cvs[i].height);
      });
      blank = [true, true];
      if (!line || !song.letters.length) return;
      const ct = Math.cos(tilt),
        st = Math.sin(tilt),
        list = song.letters;
      const draw = (l: Letter) => {
        line!.at(l.at - pos, spot);
        const { x, y } = spot;
        spot.x = x * ct - y * st;
        spot.y = x * st + y * ct;
        spot.a += tilt;
        blank[spot.th < -2 ? 1 : 0] = false;
        letter(l, t);
      };
      const from = firstFrom(list, pos);
      // What's to come from the inside out, so bigger letters lie on top.
      let end = from;
      while (end < list.length && list[end].at - pos < line.max) end++;
      for (let i = end - 1; i >= from; i--) draw(list[i]);
      for (let i = from - 1; i >= 0 && list[i].at - pos > line.min; i--) draw(list[i]);
    }

    function frame(now: number) {
      raf = 0;
      if (!ready) return;
      // At most about 70 a second, also on a fast screen.
      if (!playing || now - last > 13) {
        last = now;
        fit();
        paint((np.positionAt() + lyr.lyrics.offsetMs) / 1000, now);
      }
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
      .load(font(100))
      .catch(() => {})
      .then(() => {
        ready = true;
        wide.clear();
        plan();
        again();
      });

    const stop = $effect.root(() => {
      $effect(() => {
        void lyr.lyrics;
        void np.cleanLyrics;
        if (ready) plan();
        wake();
      });
      $effect(() => {
        void scale;
        again();
      });
      $effect(() => {
        void colors;
        void light;
        stamps.clear();
        wake();
      });
      $effect(() => {
        void playing;
        void lyr.plan;
        wake();
      });
    });

    return () => {
      stop();
      cancelAnimationFrame(raf);
      removeEventListener("resize", again);
      ro.disconnect();
      stamps.clear();
    };
  });
</script>

<div class="spiral" bind:this={box}>
  <canvas bind:this={past} aria-hidden="true"></canvas>
  <canvas bind:this={sharp} aria-hidden="true"></canvas>
  <!-- The line for screen readers (the spiral is drawn for the eye). -->
  <p class="sr">{lyr.current ? showLyric(lyr.current.text, np.cleanLyrics) : ""}</p>
</div>

<style>
  .spiral {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: clamp(260px, 52vh, 640px);
    pointer-events: none;
  }
  /* The song runs off past the box and fades out there. */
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
