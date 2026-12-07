<script lang="ts">
  // "Stack" lyrics (the "Depth stack" mockup): one word at a time, coming
  // towards you. The next few words wait small in the distance above,
  // zigzagging left and right; each comes forward to the front, big and
  // sharp with a glow in the album colour, as it's sung, the view swinging
  // over to it, then drops away with a motion smear when the next one comes.
  // Thin streaks of light fly out from the middle, faster on the kick.
  //
  //   song position ──► which word is sung, how far it has come forward
  //   kick (beat thread, while this style is on) ──► streaks speed up, the
  //                                                  front word swells
  //
  // Smooth because nothing is drawn as text per frame: each word is drawn
  // once into small pictures (white, album tint, soft, glowing) that are then
  // only moved and scaled. Our own take on the "word stack" idea seen in
  // lyric apps; nothing taken from them.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { LyricsFollower } from "./lyrics.svelte";
  import { np } from "./nowPlaying.svelte";
  import { showLyric } from "./clean";
  import { clamp01, css, easeInOut, kickEnvelope, lyricColors, mix, rng, timeLine, WHITE } from "./lyricKit";

  let {
    lyr,
    playing = true,
    light = false,
    scale = 1,
  }: { lyr: LyricsFollower; playing?: boolean; light?: boolean; scale?: number } = $props();

  let box: HTMLDivElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  const colors = $derived(lyricColors(np.palette));

  type Word = { text: string; t0: number; line: number; fallAt: number; x: number; w: number };

  /** How far ahead the waiting words go (in words), and how soon (s). */
  const AHEAD = 3.6;
  const SHOW_AHEAD = 3;
  /** Seconds for the last word of a line to drop away. */
  const FALL = 0.45;
  const FONT = 'Georgia, "Times New Roman", serif';
  const scaleAt = (d: number) => (d >= 0 ? 1 / (1 + 1.1 * d) : 1 - d * 0.35);

  onMount(() => {
    const cv = canvas!;
    const host = box!;
    const g = cv.getContext("2d")!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    let W = 0,
      H = 0,
      DPR = 1,
      size = 100;
    // The lyrics box inside the bigger canvas (the stack rises above it).
    let area = { x: 0, y: 0, w: 0, h: 0 };
    let words: Word[] = [];
    let raf = 0;
    let last = performance.now();
    let kickAt = -10,
      kickPow = 0;

    function size_() {
      DPR = Math.min(1.5, devicePixelRatio || 1);
      W = cv.offsetWidth;
      H = cv.offsetHeight;
      cv.width = Math.max(1, Math.round(W * DPR));
      cv.height = Math.max(1, Math.round(H * DPR));
      area = { x: -cv.offsetLeft, y: -cv.offsetTop, w: host.offsetWidth, h: host.offsetHeight };
      size = Math.max(40, Math.min(area.w * 0.085, area.h * 0.3, 150)) * scale;
      sprites.clear();
      relay();
    }

    // ── the words, their times and their places ─────────────────────────────
    // Each word sits left or right of the one before it ("world" units; the
    // perspective squeezes them together in the distance). Mostly alternates
    // sides, sometimes steps the same way twice: a zigzag without a pattern.
    function relay() {
      const lines = lyr.lyrics.lines;
      words = [];
      if (!lyr.synced || !W) return;
      g.font = `700 ${size}px ${FONT}`;
      const rand = rng(7);
      let side = 1,
        x = 0;
      lines.forEach((_, i) => {
        const L = timeLine(lines, i, np.cleanLyrics);
        if (!L.words.length) return;
        const lastT0 = L.words[L.words.length - 1].t0;
        // The line drops just before the next one, once its last word has had its moment.
        const fallAt = Math.min(L.end, Math.max(lastT0 + 0.3, L.end - 0.35));
        for (const w of L.words) {
          const ww = g.measureText(w.text).width;
          const prev = words[words.length - 1];
          if (prev) {
            side = rand() < 0.72 ? -side : side;
            x += side * (0.35 + rand() * 0.55) * (prev.w / 2 + ww / 2) * 1.5;
          }
          words.push({ text: w.text, t0: w.t0, line: i, fallAt, x, w: ww });
        }
      });
    }

    // ── pictures of the words ─────────────────────────────────────────────
    type Sprite = HTMLCanvasElement & { cw: number; ch: number };
    const sprites = new Map<string, Sprite>();
    function sprite(text: string, kind: "white" | "tint" | "soft" | "glow"): Sprite {
      const id = kind + "|" + text;
      let c = sprites.get(id);
      if (c) return c;
      const f = `700 ${size}px ${FONT}`;
      g.font = f;
      const w = g.measureText(text).width;
      const pad = size * 0.6;
      const k = DPR * 1.25; // a little extra, for the front word's swell
      c = document.createElement("canvas") as Sprite;
      c.width = Math.ceil((w + pad * 2) * k);
      c.height = Math.ceil(size * 2.2 * k);
      const x = c.getContext("2d")!;
      x.scale(k, k);
      x.font = f;
      x.textAlign = "center";
      x.textBaseline = "middle";
      if (kind === "glow") {
        x.shadowColor = css(colors.main, 0.9);
        x.shadowBlur = size * 0.4 * k;
      } else if (light && kind !== "soft") {
        // Busy walls (cover, video): a soft dark edge keeps the word clear.
        x.shadowColor = "rgba(0,0,0,0.55)";
        x.shadowBlur = size * 0.12 * k;
      }
      if (kind === "soft") x.filter = `blur(${(size * 0.07 * k).toFixed(1)}px)`;
      x.fillStyle = kind === "tint" ? css(colors.soft) : "#fff";
      x.fillText(text, w / 2 + pad, size * 1.1);
      c.cw = w + pad * 2;
      c.ch = size * 2.2;
      sprites.set(id, c);
      if (sprites.size > 160) sprites.delete(sprites.keys().next().value!);
      return c;
    }
    function blit(c: Sprite, x: number, y: number, s: number, alpha: number) {
      if (alpha <= 0.004) return;
      g.globalAlpha = Math.min(1, alpha);
      g.drawImage(c, x - (c.cw * s) / 2, y - (c.ch * s) / 2, c.cw * s, c.ch * s);
    }

    // Height of each depth above the front: each word sits just above the one in front.
    function yAt(d: number) {
      if (d <= 0) return 0;
      let y = 0,
        k = 0;
      for (; k + 1 <= d; k++) y -= size * 0.5 * (scaleAt(k) + scaleAt(k + 1)) * 0.9;
      const f = d - k;
      if (f > 0) y -= f * size * 0.5 * (scaleAt(k) + scaleAt(k + 1)) * 0.9;
      return y;
    }
    // How far word k has come forward (0..1): mostly a smooth glide as it
    // starts, the rest a slow creep until the next word, so the stack never
    // stops dead.
    function stepAt(k: number, t: number) {
      const cur = words[k];
      const next = words[k + 1];
      const until = next && next.line === cur.line ? next.t0 : cur.fallAt;
      const span = Math.max(0.05, until - cur.t0);
      const glide = Math.min(0.42, span * 0.75);
      return 0.85 * easeInOut((t - cur.t0) / glide) + 0.15 * clamp01((t - cur.t0) / span);
    }

    function drawStack(t: number, pulse: number) {
      let k = -1;
      while (k + 1 < words.length && words[k + 1].t0 <= t) k++;
      // Nothing near: before the first word by more than the look-ahead, or
      // long after the last line dropped.
      const cur = words[k];
      if (!cur && (!words[0] || words[0].t0 - t > SHOW_AHEAD)) return;
      const cx = area.x + area.w / 2;
      const mid = area.y + area.h * 0.62;
      const arrive = !cur || reduced.matches ? 1 : stepAt(k, t);
      const lastOfLine = cur && (!words[k + 1] || words[k + 1].line !== cur.line);
      const fall = lastOfLine && t >= cur.fallAt ? (t - cur.fallAt) / FALL : 0;
      // The view swings from the last word to the new one as it comes forward.
      const camX = !cur ? words[0].x : k > 0 && words[k - 1].line === cur.line ? words[k - 1].x + (cur.x - words[k - 1].x) * arrive : cur.x;
      for (let j = Math.min(words.length - 1, k + Math.ceil(AHEAD) + 1); j >= Math.max(0, k - 1); j--) {
        const w = words[j];
        let d = j - k + 1 - arrive;
        if (j === k - 1 && w.line !== cur.line) continue; // it already dropped away
        if (j === k && fall > 0) d = -fall;
        else if (j > k && fall > 0) d = j - k; // the queue waits while the line drops
        if (d > AHEAD || d < -1 / 1.6) continue;
        const s = scaleAt(d) * (1 + 0.035 * pulse * clamp01(1 - Math.abs(d)));
        const soon = clamp01((SHOW_AHEAD - (w.t0 - t)) / 0.8);
        const back = d > AHEAD - 1 ? clamp01(AHEAD - d) : 1;
        const alpha = d < 0 ? clamp01(1 + d * 1.6) : Math.max(0, 1 - 0.16 * d) * soon * back;
        if (alpha <= 0.004) continue;
        const drop = d < 0 ? d * d * area.h * 0.9 : 0; // falls like a weight: slow, then fast
        const x = cx + (w.x - camX) * s;
        const y = mid + yAt(Math.max(0, d)) + drop;
        // The words to come are in the album's soft colour; the sung word
        // turns white with a glow in the album colour; a falling word goes soft.
        const near = d < 0 ? 1 : clamp01(1 - d);
        const glow = clamp01(1 - Math.abs(d) * 1.6);
        const soft = d < 0 ? clamp01(-d * 2.5) : 0;
        if (drop > 1) for (let i = 5; i >= 1; i--) blit(sprite(w.text, "soft"), x, y - (drop * 0.35 * i) / 5, s, alpha * 0.16 * (1 - i / 6));
        if (near < 1) blit(sprite(w.text, "tint"), x, y, s, alpha * (1 - soft));
        if (near > 0) blit(sprite(w.text, "white"), x, y, s, alpha * near * (1 - soft) * (1 - glow));
        if (glow > 0) blit(sprite(w.text, "glow"), x, y, s, alpha * glow * (1 - soft));
        if (soft > 0) blit(sprite(w.text, "soft"), x, y, s, alpha * soft);
      }
      g.globalAlpha = 1;
    }

    // ── light streaks ───────────────────────────────────────────────────────
    // Thin lines flying out from the front word; faster and brighter on the
    // kick. They run out to an oval inside the canvas and fade before its edge.
    type Streak = { a: number; r: number; v: number; w: number };
    const newStreak = (anywhere: boolean): Streak => ({
      a: Math.random() * Math.PI * 2,
      r: anywhere ? 0.15 + Math.random() * 0.8 : 0.15 + Math.random() * 0.1,
      v: 0.18 + Math.random() * 0.35,
      w: 0.6 + Math.random() * 1.1,
    });
    const streaks = Array.from({ length: 48 }, () => newStreak(true));
    function drawStreaks(dt: number, pulse: number) {
      const ox = area.x + area.w / 2,
        oy = area.y + area.h * 0.55;
      const rx = Math.min(ox, W - ox),
        ry = Math.min(oy, H - oy);
      const tail = css(colors.main),
        head = css(mix(WHITE, colors.main, 0.3));
      const speed = 1 + 4 * pulse;
      g.lineCap = "round";
      for (const s of streaks) {
        s.r += s.v * s.r * speed * dt;
        if (s.r > 1) Object.assign(s, newStreak(false));
        const r1 = s.r,
          r0 = r1 * (1 - 0.12 * (1 + 1.2 * pulse)),
          rm = (r0 + r1) / 2;
        const cx = Math.cos(s.a) * rx,
          cy = Math.sin(s.a) * ry;
        const alpha = clamp01((s.r - 0.15) * 1.8) * clamp01((1 - s.r) * 5) * (0.2 + 0.32 * pulse);
        g.lineWidth = s.w;
        g.globalAlpha = alpha * 0.35;
        g.strokeStyle = tail;
        g.beginPath();
        g.moveTo(ox + cx * r0, oy + cy * r0);
        g.lineTo(ox + cx * rm, oy + cy * rm);
        g.stroke();
        g.globalAlpha = alpha;
        g.strokeStyle = head;
        g.beginPath();
        g.moveTo(ox + cx * rm, oy + cy * rm);
        g.lineTo(ox + cx * r1, oy + cy * r1);
        g.stroke();
      }
      g.globalAlpha = 1;
    }

    // ── the clock ─────────────────────────────────────────────────────────
    function frame(now: number) {
      raf = 0;
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const t = (np.positionAt() + lyr.lyrics.offsetMs) / 1000;
      const pulse = reduced.matches ? 0 : kickEnvelope((now - kickAt) / 1000, kickPow);
      g.setTransform(DPR, 0, 0, DPR, 0, 0);
      g.clearRect(0, 0, W, H);
      if (words.length) {
        if (!reduced.matches) drawStreaks(playing ? dt : 0, pulse);
        drawStack(t, pulse);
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
      size_();
      wake();
    });
    ro.observe(host);
    size_();
    document.fonts.ready.then(() => {
      sprites.clear();
      relay();
      wake();
    });

    const kicks = getCurrentWindow().listen<number>("kick", (e) => {
      kickAt = performance.now();
      kickPow = Math.max(0.35, Math.min(1, e.payload));
    });
    const stop = $effect.root(() => {
      // New lyrics, clean words or size: lay the words out again.
      $effect(() => {
        void lyr.lyrics;
        void np.cleanLyrics;
        void scale;
        size_();
        wake();
      });
      // New colours or wall: draw the pictures again.
      $effect(() => {
        void colors;
        void light;
        sprites.clear();
        wake();
      });
      $effect(() => {
        void playing;
        void lyr.plan;
        wake();
      });
      $effect(() => {
        invoke("want_kicks", { on: playing && !reduced.matches, who: "stack" }).catch(() => {});
      });
    });

    return () => {
      stop();
      invoke("want_kicks", { on: false, who: "stack" }).catch(() => {});
      kicks.then((f) => f());
      cancelAnimationFrame(raf);
      ro.disconnect();
      sprites.clear();
    };
  });
</script>

<div class="stack" bind:this={box} style:--ls={scale}>
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  <!-- The line for screen readers (the canvas draws it). -->
  <p class="sr">{lyr.current ? showLyric(lyr.current.text, np.cleanLyrics) : ""}</p>
</div>

<style>
  .stack {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: clamp(260px, 46vh, 580px);
    pointer-events: none;
  }
  /* Bigger than the lyrics box: the waiting words rise above it, the
     falling ones drop below, and the streaks reach out past it. */
  canvas {
    position: absolute;
    left: -12%;
    top: -55%;
    width: 124%;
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
