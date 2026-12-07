<script lang="ts">
  // "Poster" lyrics: each line is set as a poster. Heavy condensed capitals,
  // every row stretched to the same width, so short rows come out huge and
  // long ones small. Little words ("into", "with", "the") sit tiny, in
  // italics, between the big ones. One word a line is knocked out of a block
  // of the album colour, sometimes another is in the album's soft colour,
  // and on longer lines the last word stands on its end down the side. The
  // poster builds up word by word as it's sung (big words slam in with a
  // spring), then clears upwards for the next line. Our own design.
  //
  // Plain DOM moved with transforms only (the compositor does the work).
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { LyricsFollower } from "./lyrics.svelte";
  import { np } from "./nowPlaying.svelte";
  import { showLyric } from "./clean";
  import { clamp01, css, ease, hash, kickEnvelope, lyricColors, mix, rng, timeLine, type TimedLine, type TimedWord } from "./lyricKit";
  // The width axis of the font (the app's normal copy has only the weights).
  // Loaded under its own name, only while this style is on.
  import latinWdth from "@fontsource-variable/bricolage-grotesque/files/bricolage-grotesque-latin-wdth-normal.woff2?url";
  import latinExtWdth from "@fontsource-variable/bricolage-grotesque/files/bricolage-grotesque-latin-ext-wdth-normal.woff2?url";

  let {
    lyr,
    playing = true,
    light = false,
    scale = 1,
  }: { lyr: LyricsFollower; playing?: boolean; light?: boolean; scale?: number } = $props();

  let box: HTMLDivElement | undefined = $state();
  let stage: HTMLDivElement | undefined = $state();
  const colors = $derived(lyricColors(np.palette));

  const SMALL = new Set(["a", "an", "the", "of", "to", "in", "on", "into", "with", "and", "for", "at", "by", "from", "as", "or", "but", "so"]);
  /** A springy settle: overshoots a little, then lands (words slamming in). */
  function spring(t: number, f = 2.8, z = 0.55) {
    if (t <= 0) return 0;
    const w = 2 * Math.PI * f,
      wd = w * Math.sqrt(1 - z * z);
    return 1 - Math.exp(-z * w * t) * (Math.cos(wd * t) + ((z * w) / wd) * Math.sin(wd * t));
  }

  type Tok = TimedWord & { small: boolean; kind?: "box" | "out" | "side" };
  type Item = { t: Tok; span: HTMLSpanElement; box: HTMLDivElement | null; big: boolean; side?: boolean; rot: string };
  type Poster = { L: TimedLine & { clearAt: number }; el: HTMLDivElement | null; items: Item[] };

  // Loaded once per app run, shared by every Poster.
  let fontReady: Promise<unknown> | null = null;
  function loadFont() {
    if (!fontReady) {
      const faces = [
        new FontFace("Glowtune Poster", `url(${latinWdth}) format("woff2")`, { weight: "200 800", stretch: "75% 100%" }),
        new FontFace("Glowtune Poster", `url(${latinExtWdth}) format("woff2")`, {
          weight: "200 800",
          stretch: "75% 100%",
          unicodeRange: "U+0100-02BA,U+02BD-02C5,U+02C7-02CC,U+02CE-02D7,U+02DD-02FF,U+1E00-1E9F,U+A720-A7FF",
        }),
      ];
      faces.forEach((f) => document.fonts.add(f));
      fontReady = Promise.all(faces.map((f) => f.load())).catch(() => {});
    }
    return fontReady;
  }

  onMount(() => {
    const host = box!;
    const root = stage!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    let raf = 0;
    let current: Poster | null = null,
      leaving: Poster | null = null,
      lineIdx = -2,
      lastPos = 0,
      ready = false;
    let kickAt = -1e9,
      kickPow = 0;

    // Measured at a big size in layout pixels (offsetWidth ignores the CSS
    // scale the scene may put on the lyrics box).
    const meas = document.createElement("span");
    meas.style.cssText = "position:absolute;visibility:hidden;font-size:400px;white-space:nowrap;left:0;top:0";
    root.append(meas);
    const measure = (text: string, cls: string) => {
      meas.className = cls;
      meas.textContent = text;
      return meas.offsetWidth / 4;
    };

    function reset() {
      current?.el?.remove();
      leaving?.el?.remove();
      current = leaving = null;
      lineIdx = -2;
    }

    // ── setting a line as a poster ─────────────────────────────────────────
    function setLine(T: TimedLine): Poster {
      const lastT0 = T.words.length ? T.words[T.words.length - 1].t0 : T.start;
      const L = { ...T, clearAt: Math.min(T.end, Math.max(lastT0 + 0.35, T.end - 0.32)) };
      if (!T.words.length) return { L, el: null, items: [] };
      const BW0 = host.offsetWidth,
        BH0 = host.offsetHeight;
      const rand = rng(hash(T.text) ^ Math.imul(T.i, 977));
      const el = document.createElement("div");
      el.className = "block";
      // Tokens: big words, and small ones that ride along before the next big one.
      const toks: Tok[] = T.words.map((w, k) => ({ ...w, small: SMALL.has(w.text.toLowerCase().replace(/[^a-z]/g, "")) && k > 0 && k < T.words.length - 1 }));
      const bigs = toks.filter((t) => !t.small);
      // On longer lines the last big word stands on its end down the side.
      const side = bigs.length >= 5 && rand() < 0.75 ? bigs[bigs.length - 1] : null;
      // One word knocked out of a colour block; sometimes another in the soft colour.
      const pickable = bigs.filter((t) => t !== side && t.text.length >= 3);
      const boxed = side ? null : (pickable[Math.floor(rand() * pickable.length)] ?? null);
      const rest = pickable.filter((t) => t !== boxed);
      const outlined = rest.length >= 3 && rand() < 0.6 ? rest[Math.floor(rand() * rest.length)] : null;
      if (boxed) boxed.kind = "box";
      if (outlined) outlined.kind = "out";
      if (side) side.kind = "side";

      // Rows: 1-3 big words each, by length, with their small words in between.
      const rows: Tok[][] = [];
      let row: Tok[] = [],
        letters = 0;
      for (const t of toks.filter((t) => t !== side)) {
        if (!t.small && row.some((x) => !x.small) && (letters + t.text.length > 11 || row.filter((x) => !x.small).length >= 3)) {
          // Small words just before this one move down with it.
          const carry: Tok[] = [];
          while (row.length && row[row.length - 1].small) carry.unshift(row.pop()!);
          rows.push(row);
          row = carry;
          letters = 0;
        }
        row.push(t);
        if (!t.small) letters += t.text.length;
      }
      if (row.length) rows.push(row);
      // A row of only small words joins the row before.
      for (let r = rows.length - 1; r > 0; r--)
        if (rows[r].every((t) => t.small)) {
          rows[r - 1].push(...rows[r]);
          rows.splice(r, 1);
        }

      // Each row is stretched to the same width: short rows come out huge.
      const BW = Math.min(BW0 * 0.82, BH0 * 1.9, 1100) * scale;
      const GAP = 0.2,
        SMALL_K = 0.3;
      const laid = rows.map((r) => {
        let x = 0;
        const items = r.map((t, k) => {
          const big = !t.small;
          const w = big ? measure(t.text, "w") : measure(t.text, "s") * SMALL_K;
          if (k > 0) x += big ? 100 * (r[k - 1].small ? 0.08 : GAP) : 100 * 0.07;
          const it = { t, x, w, big };
          x += w;
          return it;
        });
        return { items, w: x };
      });
      let k = laid.map((r) => BW / Math.max(1, r.w));
      const cap = (BW * 0.42) / 100; // a single short word can't grow past this
      k = k.map((v) => Math.min(v, cap));
      // Rows stack tightly (caps have no descenders).
      const LEAD = 0.84;
      let height = k.reduce((n, v) => n + v * 100 * LEAD, 0);
      const maxH = Math.max(160, BH0 * 1.15) * scale;
      const fit = height > maxH ? maxH / height : 1;
      k = k.map((v) => v * fit);
      height *= fit;
      const width = Math.max(...laid.map((r, i) => r.w * k[i]));
      const sideW = side ? height * 0.26 : 0;
      el.style.width = width + (side ? sideW + height * 0.04 : 0) + "px";
      el.style.height = height + "px";

      const items: Item[] = [];
      let y = 0;
      laid.forEach((r, ri) => {
        const s = k[ri] * 100; // font size of this row
        const rx = (width - r.w * k[ri]) / 2;
        for (const it of r.items) {
          const span = document.createElement("span");
          span.textContent = it.t.text;
          if (it.big) {
            span.className = "w" + (it.t.kind === "out" ? " out" : it.t.kind === "box" ? " inbox" : "");
            span.style.fontSize = s + "px";
            span.style.left = rx + it.x * k[ri] + "px";
            span.style.top = y - s * 0.1 + "px";
          } else {
            span.className = "s";
            span.style.fontSize = s * SMALL_K + "px";
            span.style.left = rx + it.x * k[ri] + "px";
            span.style.top = y + s * 0.3 + "px";
          }
          let bx: HTMLDivElement | null = null;
          if (it.t.kind === "box") {
            bx = document.createElement("div");
            bx.className = "box";
            const pad = s * 0.05;
            Object.assign(bx.style, { left: rx + it.x * k[ri] - pad + "px", top: y + s * 0.02 + "px", width: it.w * k[ri] + pad * 2 + "px", height: s * 0.78 + "px" });
            el.append(bx);
          }
          el.append(span);
          items.push({ t: it.t, span, box: bx, big: it.big, rot: "" });
        }
        y += s * LEAD;
      });
      if (side) {
        // The colour bar is there from the start, waiting; the word drops into it.
        const bx = document.createElement("div");
        bx.className = "box";
        Object.assign(bx.style, { left: width + height * 0.04 + "px", top: "0px", width: sideW + "px", height: height + "px" });
        const span = document.createElement("span");
        span.className = "w inbox side";
        span.textContent = side.text;
        const mw = measure(side.text, "w");
        const fs = Math.min(sideW * 0.95, (height * 0.92 * 100) / mw);
        span.style.fontSize = fs + "px";
        // A quarter turn: reads bottom to top, centred in the bar.
        const tw = (mw * fs) / 100;
        span.style.left = width + height * 0.04 + sideW / 2 - fs * 0.5 + "px";
        span.style.top = height - (height - tw) / 2 + "px";
        el.append(bx, span);
        items.push({ t: side, span, box: bx, big: true, side: true, rot: "rotate(-90deg) " });
      }
      root.append(el);
      return { L, el, items };
    }

    // ── motion ────────────────────────────────────────────────────────────
    function place(P: Poster, t: number, pulse: number, out: boolean) {
      const L = P.L;
      if (!P.el) return;
      // The poster comes in from a touch below and leaves upwards, going soft.
      const inK = reduced.matches ? 1 : ease((t - L.start + 0.05) / 0.35);
      const outK = out ? clamp01((t - L.clearAt) / 0.32) : 0;
      const y = (1 - inK) * 24 - ease(outK) * 46;
      P.el.style.transform = `translate(-50%, -50%) translateY(${y.toFixed(2)}px) scale(${(1 + 0.008 * pulse).toFixed(4)})`;
      P.el.style.opacity = String(Math.min(inK, 1 - outK));
      P.el.style.filter = outK > 0.02 ? `blur(${(outK * 10).toFixed(1)}px)` : "";
      for (const it of P.items) {
        const a = t - it.t.t0; // seconds since this word was sung
        if (reduced.matches) {
          it.span.style.opacity = a >= 0 ? "1" : "0";
          it.span.style.transform = it.rot;
          if (it.box) it.box.style.opacity = "1";
          continue;
        }
        if (it.box) {
          // The box fills and snaps wide as its word comes, and swells on the
          // kick; the side bar waits as a faint slot from the line's start.
          const wipe = it.side ? ease((t - L.start) / 0.4) : ease((a + 0.12) / 0.16);
          const full = ease((a + 0.05) / 0.12);
          const kick = 1 + 0.035 * pulse * full;
          it.box.style.transform = it.side ? `scaleY(${wipe * kick}) scaleX(${kick})` : `scaleX(${wipe}) scaleY(${kick})`;
          it.box.style.transformOrigin = it.side ? "50% 100%" : "0 50%";
          it.box.style.opacity = String(it.side ? 0.45 + 0.55 * full : wipe);
        }
        if (it.big) {
          // Big words slam in: from a little larger, then a springy settle.
          const sc = 1 + 0.22 * (1 - spring(a));
          it.span.style.opacity = String(clamp01(a / 0.06));
          it.span.style.transform = `${it.rot}scale(${sc.toFixed(4)})`;
        } else {
          // Small words drift up into place.
          const p = ease(a / 0.25);
          it.span.style.opacity = String(p);
          it.span.style.transform = `translateY(${((1 - p) * 10).toFixed(2)}px)`;
        }
      }
    }

    function frame(now: number) {
      raf = 0;
      if (!ready) return;
      const t = (np.positionAt() + lyr.lyrics.offsetMs) / 1000;
      if (Math.abs(t - lastPos) > 2.5 || t < lastPos - 0.3) reset();
      lastPos = t;
      const pulse = reduced.matches ? 0 : kickEnvelope((now - kickAt) / 1000, kickPow);
      const i = lyr.synced ? lyr.lineAt(t * 1000) : -1;
      if (i !== lineIdx) {
        leaving?.el?.remove();
        leaving = current;
        current = i >= 0 ? setLine(timeLine(lyr.lyrics.lines, i, np.cleanLyrics)) : null;
        lineIdx = i;
      }
      if (leaving?.el) {
        place(leaving, t, 0, true);
        if (t - leaving.L.clearAt > 0.4 || reduced.matches) {
          leaving.el.remove();
          leaving = null;
        }
      }
      if (current?.el) place(current, t, pulse, t >= current.L.clearAt);
      // Paused: one frame, then wait (no work while nothing moves).
      if (playing) raf = requestAnimationFrame(frame);
    }
    const wake = () => {
      if (!raf) raf = requestAnimationFrame(frame);
    };

    const ro = new ResizeObserver(() => {
      reset();
      wake();
    });
    ro.observe(host);
    // Measure only with the real letter widths (the condensed axis).
    loadFont().then(() => {
      ready = true;
      reset();
      wake();
    });

    const kicks = getCurrentWindow().listen<number>("kick", (e) => {
      kickAt = performance.now();
      kickPow = Math.max(0.35, Math.min(1, e.payload));
    });
    const stop = $effect.root(() => {
      $effect(() => {
        void lyr.lyrics;
        void np.cleanLyrics;
        void scale;
        reset();
        wake();
      });
      $effect(() => {
        void playing;
        void lyr.plan;
        wake();
      });
      $effect(() => {
        invoke("want_kicks", { on: playing && !reduced.matches, who: "poster" }).catch(() => {});
      });
    });

    return () => {
      stop();
      invoke("want_kicks", { on: false, who: "poster" }).catch(() => {});
      kicks.then((f) => f());
      cancelAnimationFrame(raf);
      ro.disconnect();
      reset();
      meas.remove();
    };
  });
</script>

<div
  class="poster"
  class:light
  bind:this={box}
  style:--main={css(colors.main)}
  style:--soft={css(colors.soft)}
  style:--ink={css(mix(colors.deep, [0, 0, 0], 0.55))}
>
  <div class="stage" bind:this={stage} aria-hidden="true"></div>
  <!-- The line for screen readers (the posters are drawn for the eye). -->
  <p class="sr">{lyr.current ? showLyric(lyr.current.text, np.cleanLyrics) : ""}</p>
</div>

<style>
  .poster {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: clamp(240px, 40vh, 520px);
    pointer-events: none;
  }
  .stage {
    position: absolute;
    inset: 0;
  }
  .stage :global(.block) {
    position: absolute;
    left: 50%;
    top: 50%;
    will-change: transform, opacity;
  }
  .stage :global(.w),
  .stage :global(.s) {
    position: absolute;
    top: 0;
    white-space: nowrap;
    line-height: 1;
    will-change: transform, opacity;
    transform-origin: 50% 60%;
  }
  .stage :global(.w) {
    font-family: "Glowtune Poster", "Bricolage Grotesque Variable", system-ui, sans-serif;
    font-weight: 800;
    font-stretch: 78%;
    text-transform: uppercase;
    letter-spacing: -0.01em;
    color: #fbf8ff;
    text-shadow: 0 0.04em 0.18em rgba(0, 0, 0, 0.35);
  }
  .light .stage :global(.w) {
    text-shadow: 0 0.04em 0.22em rgba(0, 0, 0, 0.6);
  }
  /* Small connecting words: italic serif, tucked in between the big ones. */
  .stage :global(.s) {
    font-family: Georgia, "Times New Roman", serif;
    font-style: italic;
    color: var(--soft);
  }
  /* (An outline was tried: the variable font's overlapping letter shapes
     show through a stroke, so the second accent is the soft colour.) */
  .stage :global(.w.out) {
    color: var(--soft);
  }
  .stage :global(.box) {
    position: absolute;
    background: var(--main);
    transform-origin: 0 50%;
    will-change: transform, opacity;
  }
  .stage :global(.w.inbox) {
    color: var(--ink);
    text-shadow: none;
  }
  .stage :global(.side) {
    transform-origin: 0 0;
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
