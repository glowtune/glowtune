<script lang="ts">
  // "Editor" lyrics: every line is typed as code while it's sung, by a cursor
  // with the artist's name on it. The view leans a different way on every row
  // and swings across when the row changes; older rows go soft. In a long
  // break a small card shows the song.
  //
  //   song position ──► which letters are typed, where the cursor and the view
  //                     are (nothing else, so a seek just works)
  //
  // Only the rows on show are in the page; each letter is switched on once.
  import { onMount } from "svelte";
  import type { LyricsFollower } from "./lyrics.svelte";
  import { formatTime, np } from "./nowPlaying.svelte";
  import { showLyric } from "./clean";
  import { clamp01, css, hash, lyricColors, rng, timeLine } from "./lyricKit";
  import { buildCode, rowAt, type Row } from "./editorCode";
  import latin7 from "@fontsource/jetbrains-mono/files/jetbrains-mono-latin-700-normal.woff2?url";
  import ext7 from "@fontsource/jetbrains-mono/files/jetbrains-mono-latin-ext-700-normal.woff2?url";
  import cyr7 from "@fontsource/jetbrains-mono/files/jetbrains-mono-cyrillic-700-normal.woff2?url";

  let {
    lyr,
    playing = true,
    light = false,
    scale = 1,
  }: { lyr: LyricsFollower; playing?: boolean; light?: boolean; scale?: number } = $props();

  let box: HTMLDivElement | undefined = $state();
  let code: HTMLDivElement | undefined = $state();
  let cursor: HTMLDivElement | undefined = $state();
  let card: HTMLDivElement | undefined = $state();
  let clock: HTMLElement | undefined = $state();
  const colors = $derived(lyricColors(np.palette));
  /** CSS's own "ease" curve. */
  function ease(x: number) {
    let p = x;
    for (let k = 0; k < 5; k++) {
      const q = 1 - p;
      p -= (0.75 * p * q * q + 0.75 * p * p * q + p * p * p - x) / (0.75 * q * q + 2.25 * p * p);
    }
    return 0.3 * p * (1 - p) ** 2 + 3 * p * p * (1 - p) + p ** 3;
  }
  /** The name on the cursor: the first artist, short. */
  const who = $derived((np.track?.artist ?? "").split(/,|&| feat| x /i)[0].trim().toLowerCase().slice(0, 18));

  let fontReady: Promise<unknown> | null = null;
  function loadFont() {
    const face = (url: string, unicodeRange?: string) =>
      new FontFace("Glowtune Code", `url(${url}) format("woff2")`, { weight: "700", ...(unicodeRange ? { unicodeRange } : {}) });
    if (!fontReady) {
      const faces = [
        face(latin7),
        face(ext7, "U+0100-02BA,U+02BD-02C5,U+02C7-02CC,U+02CE-02D7,U+02DD-02FF,U+1E00-1E9F"),
        face(cyr7, "U+0400-045F,U+0490-0491,U+04B0-04B1"),
      ];
      faces.forEach((f) => document.fonts.add(f));
      fontReady = Promise.all(faces.map((f) => f.load())).catch(() => {});
    }
    return fontReady;
  }

  onMount(() => {
    const host = box!,
      sheet = code!,
      cur = cursor!,
      info = card!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    /** Row height, in em. */
    const ROW = 1.62;
    /** How close the camera is. (1 was dizzying with fast lyrics.) It pulls
     *  back a little more while the singer rests. */
    const ZOOM = 0.76;
    /** Rows on show, the newest included. */
    const SHOW = 7;
    /** How strong and how soft a row is, by how many rows ago it was typed. */
    const AGE: Tone[] = [
      { o: 1, b: 0 },
      { o: 0.9, b: 0 },
      { o: 0.72, b: 0.6 },
      { o: 0.72, b: 0.6 },
      { o: 0.5, b: 1.6 },
      { o: 0.3, b: 3 },
      { o: 0, b: 0 },
    ];
    /** Seconds a row takes to its next tone. Drawn here and not as a CSS
     *  transition: those run at the screen's own speed (240 a second on a fast
     *  one). */
    const FADE = 0.5;
    type Tone = { o: number; b: number };
    type Shown = {
      el: HTMLDivElement;
      keys: HTMLElement[];
      on: number;
      hot: boolean;
      back: number;
      tone: Tone;
      from: Tone;
      /** How far the fade is, 0 to 1. */
      u: number;
      echo: HTMLElement[];
    };
    type View = { x: number; y: number; rx: number; ry: number; rz: number; z: number };
    let raf = 0,
      ready = false,
      fading = false,
      rows: Row[] = [],
      shown = new Map<number, Shown>(),
      view: View | null = null,
      before = 0,
      W = 1,
      H = 1,
      f = 1,
      clockText = "",
      /** Where the typed letters end, in em, and what that was read for. */
      end = 0,
      endOf = "";

    function size() {
      W = Math.max(1, host.offsetWidth);
      H = Math.max(1, host.offsetHeight);
      f = Math.min(H * 0.145, W * 0.054) * scale;
      host.style.setProperty("--f", `${f}px`);
      view = null;
      endOf = "";
    }
    function plan() {
      for (const s of shown.values()) s.el.remove();
      shown.clear();
      view = null;
      fading = false;
      endOf = "";
      rows = lyr.synced ? buildCode(lyr.lyrics.lines.map((_, i) => timeLine(lyr.lyrics.lines, i, np.cleanLyrics))) : [];
    }

    function make(k: number): Shown {
      const row = rows[k],
        el = document.createElement("div"),
        no = document.createElement("i");
      el.className = "row";
      el.style.top = `${k * ROW}em`;
      no.textContent = row.no;
      el.append(no);
      const keys = row.keys.map((q) => {
        const b = document.createElement("b");
        b.textContent = q.ch;
        if (q.ink) b.className = q.ink;
        el.append(b);
        return b;
      });
      const echo: HTMLElement[] = [];
      if (row.again && !reduced.matches)
        for (const off of [-0.62, 0.62]) {
          const e = document.createElement("div");
          e.className = "echo";
          e.style.top = `${off}em`;
          e.textContent = row.keys.map((q) => q.ch).join("");
          el.append(e);
          echo.push(e);
        }
      sheet.insertBefore(el, cur);
      const s: Shown = { el, keys, on: 0, hot: false, back: -1, tone: AGE[0], from: AGE[0], u: 1, echo };
      shown.set(k, s);
      return s;
    }

    function tint(s: Shown, tone: Tone) {
      s.tone = tone;
      s.el.style.opacity = tone.o === 1 ? "" : tone.o.toFixed(3);
      s.el.style.filter = tone.b ? `blur(${tone.b.toFixed(2)}px)` : "";
    }
    /** Takes a row towards the tone of its age. */
    function age(s: Shown, back: number, dt: number) {
      if (s.back !== back) {
        const fresh = s.back < 0;
        s.el.className = back ? "row" : "row now";
        s.back = back;
        s.from = s.tone;
        s.u = fresh || (s.from.o === AGE[back].o && s.from.b === AGE[back].b) ? 1 : 0;
        if (fresh) tint(s, AGE[back]);
      } else if (s.u < 1) {
        s.u = Math.min(1, s.u + dt / FADE);
        const to = AGE[back],
          e = ease(s.u);
        tint(s, s.u < 1 ? { o: s.from.o + (to.o - s.from.o) * e, b: s.from.b + (to.b - s.from.b) * e } : to);
      }
      fading ||= s.u < 1;
    }

    function paint(t: number, dt: number) {
      fading = false;
      const k = rowAt(rows, t);
      for (const [j, s] of shown)
        if (j > k || j <= k - SHOW) {
          s.el.remove();
          shown.delete(j);
        }
      const at = Math.max(0, k),
        R = rows[at],
        first = rows[0].t0;
      // Long before the first word: nothing yet but the card.
      let typed = 0;
      for (let j = Math.max(0, k - SHOW + 1); j <= k; j++) {
        const row = rows[j],
          s = shown.get(j) ?? make(j),
          back = k - j;
        let n = row.keys.length;
        if (!back) {
          n = 0;
          while (n < row.keys.length && row.keys[n].t <= t) n++;
          typed = n;
        }
        age(s, back, dt);
        for (let q = s.on; q < n; q++) s.keys[q].classList.add("on");
        for (let q = n; q < s.on; q++) s.keys[q].classList.remove("on");
        s.on = n;
        // The newest letters are white-hot for a moment.
        if (!back || s.hot) {
          s.hot = false;
          for (let q = Math.max(0, n - 14); q < n; q++) {
            const hot = !back && t - row.keys[q].t < 0.28;
            s.keys[q].classList.toggle("hot", hot);
            s.hot ||= hot;
          }
        }
        // Sung before: the earlier one echoes around it.
        s.echo.forEach((e, q) => {
          const a = back ? 0 : 0.28 * clamp01((t - row.t0) / 0.2) * (1 - clamp01((t - row.t0 - 1.1) / 0.6));
          e.style.opacity = a.toFixed(3);
          e.style.transform = `translateX(${q ? 0.5 : -0.5}em)`;
        });
      }

      // The cursor stands just right of the last letter. Read off the letter
      // itself: some come from another font and aren't as wide as the rest.
      const spot = `${at}:${typed}`;
      if (spot !== endOf) {
        endOf = spot;
        const b = typed ? shown.get(at)?.keys[typed - 1] : undefined;
        end = b ? (b.offsetLeft + b.offsetWidth) / f : 0;
      }
      const cx = end + 0.07,
        cy = at * ROW,
        next = rows[k + 1]?.t0 ?? Infinity,
        idle = k >= 0 && t > R.end + 0.6 && t < next;
      cur.style.transform = `translate(${cx.toFixed(3)}em, ${cy}em)`;
      cur.style.opacity = idle && playing && Math.floor(t * 2.2) % 2 ? "0.15" : "1";

      const r = rng(hash(`${R.i}:${at}`));
      r();
      const still = reduced.matches,
        lean = still
          ? { rx: 0, ry: 0, rz: 0, z: ZOOM }
          : { rx: (r() - 0.5) * 14, ry: (r() < 0.5 ? -1 : 1) * (8 + r() * 13), rz: (r() - 0.5) * 8, z: ZOOM + r() * 0.06 };
      const want: View = { x: cx * f, y: (cy + 0.8) * f, rx: lean.rx, ry: lean.ry, rz: lean.rz, z: lean.z * (idle ? 0.86 : 1) };
      if (!view || still || !playing) view = want;
      else {
        const e = 1 - Math.exp(-dt * 7.5);
        for (const q in want) {
          const key = q as keyof View;
          view[key] += (want[key] - view[key]) * (key === "x" ? e * 0.8 : e);
        }
      }
      const wob = still ? 0 : Math.sin(t * 0.7) * 0.8,
        tx = W * (0.7 + (still ? 0 : 0.1 * Math.sin(at * 2.1)));
      sheet.style.transform =
        `translate(${tx.toFixed(1)}px, ${(H * 0.62).toFixed(1)}px) rotateX(${(view.rx + wob).toFixed(2)}deg) rotateY(${(view.ry + wob * 1.4).toFixed(2)}deg) ` +
        `rotateZ(${view.rz.toFixed(2)}deg) scale(${view.z.toFixed(4)}) translate(${(-view.x).toFixed(1)}px, ${(-view.y).toFixed(1)}px)`;

      // The song card, in the breaks and before the first word.
      const gap = k >= 0 && R.last && next - R.end > 4.5 && t > R.end + 0.4;
      const show = gap ? Math.min(clamp01((t - R.end - 0.4) / 0.35), clamp01((next - t) / 0.3)) : k < 0 ? clamp01((first - t) / 0.3) : 0;
      info.style.opacity = show.toFixed(3);
      if (show) {
        const left = cx * f > W * 0.5 ? 16 : 0;
        info.style.transform = `translate(${((cx + 0.4) / 0.42 - left).toFixed(2)}em, ${((cy + 1.9) / 0.42 + (1 - show) * 1.2).toFixed(2)}em)`;
        const dur = np.track?.durationMs,
          now = `now playing  ${formatTime(np.positionAt())}${dur ? ` / ${formatTime(dur)}` : ""}`;
        if (now !== clockText) clock!.textContent = clockText = now;
      }
    }

    function frame(now: number) {
      raf = 0;
      if (!ready) return;
      const dt = (now - before) / 1000;
      // At most ~60 a second, whatever the screen does.
      if (!(playing || fading) || dt >= 1 / 63) {
        before = now;
        sheet.style.visibility = rows.length ? "" : "hidden";
        if (rows.length) paint((np.positionAt() + lyr.lyrics.offsetMs) / 1000, Math.min(0.1, dt));
      }
      // Paused: the rows finish their fade, then wait (no work while nothing moves).
      if (playing || fading) raf = requestAnimationFrame(frame);
    }
    const wake = () => {
      if (!raf) raf = requestAnimationFrame(frame);
    };
    const ro = new ResizeObserver(() => {
      size();
      wake();
    });
    ro.observe(host);
    loadFont().then(() => {
      ready = true;
      size();
      wake();
    });

    const stop = $effect.root(() => {
      $effect(() => {
        void lyr.lyrics;
        void np.cleanLyrics;
        plan();
        wake();
      });
      $effect(() => {
        void scale;
        size();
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
      ro.disconnect();
    };
  });
</script>

<div class="editor" class:light bind:this={box} style:--cur={css(colors.main)}>
  <div class="room" aria-hidden="true">
    <div class="code" bind:this={code}>
      <div class="cursor" bind:this={cursor}>{#if who}<span>{who}</span>{/if}</div>
      <div class="card" bind:this={card}>
        {#if np.track?.artUrl}<img src={np.track.artUrl} alt="" />{/if}
        <small bind:this={clock}></small>
        <strong>{(np.track?.title ?? "").toLowerCase()}</strong>
        <em>{(np.track?.artist ?? "").toLowerCase()}</em>
      </div>
    </div>
  </div>
  <!-- The line for screen readers (the code is drawn for the eye). -->
  <p class="sr">{lyr.current ? showLyric(lyr.current.text, np.cleanLyrics) : ""}</p>
</div>

<style>
  .editor {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: clamp(240px, 46vh, 580px);
    pointer-events: none;
  }
  /* Long rows and older ones run off past the box and fade out there. */
  .room {
    position: absolute;
    inset: -8% -20% -16%;
    overflow: hidden;
    perspective: 1300px;
    perspective-origin: 50% 60%;
    mask-image: linear-gradient(to right, transparent, #000 13%, #000 87%, transparent), linear-gradient(to bottom, transparent, #000 24%, #000 92%, transparent);
    mask-composite: intersect;
  }
  .code {
    position: absolute;
    /* The box's own corner, inside the bigger room. */
    left: calc(20% / 1.4);
    top: calc(8% / 1.24);
    transform-origin: 0 0;
    font: 700 var(--f, 40px) / 1.62 "Glowtune Code", ui-monospace, Consolas, "Nirmala UI", monospace;
    font-variant-ligatures: none;
    white-space: pre;
    color: #e9ecf5;
    will-change: transform;
  }
  /* Each row is a layer of its own: a typed letter then repaints its row and
     not all of them, blur and shadow included (in the app, text is painted by
     the processor, and that was most of what these lyrics cost). */
  .code :global(.row) {
    position: absolute;
    left: 0;
    will-change: transform;
  }
  .code :global(.row i) {
    position: absolute;
    right: calc(100% + 0.9em);
    font-style: normal;
    color: #6d7489;
  }
  .code :global(.row.now i) {
    color: #fff;
  }
  .code :global(.row b) {
    font-weight: inherit;
    opacity: 0;
  }
  .code :global(.row b.on) {
    opacity: 1;
  }
  .code :global(.row b.hot) {
    color: #fff;
    text-shadow: 0 0 0.35em #ffffff90;
  }
  .code :global(.you) {
    color: #7fa6ff;
  }
  .code :global(.fn),
  .code :global(.echo) {
    color: #9fe0dd;
  }
  .code :global(.go) {
    color: #ffb35c;
  }
  .code :global(.love) {
    color: var(--cur);
  }
  .code :global(.p) {
    color: #8b92a8;
  }
  .code :global(.echo) {
    position: absolute;
    left: 0;
    opacity: 0;
  }
  .cursor {
    position: absolute;
    left: 0;
    top: 0;
    width: 0.11em;
    height: 1.16em;
    border-radius: 0.03em;
    margin-top: 0.23em;
    background: var(--cur);
    box-shadow: 0 0 0.7em color-mix(in srgb, var(--cur) 65%, transparent);
  }
  .cursor span {
    position: absolute;
    left: 0;
    bottom: 100%;
    margin-bottom: 0.18em;
    padding: 0.22em 0.6em;
    font-size: 0.36em;
    line-height: 1.3;
    color: #0b0c14;
    background: var(--cur);
    border-radius: 0.16em;
    transform: rotate(-3deg);
    transform-origin: 0 100%;
  }
  .card {
    position: absolute;
    left: 0;
    top: 0;
    display: grid;
    grid-template-columns: auto 1fr;
    align-items: center;
    gap: 0 1.3em;
    min-width: 24em;
    padding: 1.1em 1.5em;
    font-size: 0.42em;
    line-height: 1.45;
    background: #0b0c14e6;
    border: 1px solid #ffffff3d;
    border-radius: 0.7em;
    opacity: 0;
  }
  .card img {
    grid-row: span 3;
    width: 6em;
    height: 6em;
    object-fit: cover;
    border-radius: 0.4em;
  }
  .card small {
    grid-column: 2;
    font-size: 0.85em;
    color: #a3aabd;
  }
  .card strong {
    grid-column: 2;
    font-size: 1.25em;
    color: #fff;
  }
  .card em {
    grid-column: 2;
    font-style: normal;
    color: #ffb35c;
  }
  /* Over a picture or a bright wallpaper: a dark edge, so it reads. */
  .light .code {
    text-shadow:
      0 0 0.5em #000000d0,
      0 0.04em 0.1em #000;
  }
  .light .code :global(.row i),
  .light .code :global(.p) {
    color: #c3c8d6;
  }
  .light .card,
  .light .cursor span {
    text-shadow: none;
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
