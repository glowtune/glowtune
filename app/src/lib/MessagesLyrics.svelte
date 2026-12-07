<script lang="ts">
  // "Messages" lyrics: the song texts you. Each line arrives as a chat
  // bubble: it starts as typing dots a moment before it's sung, springs open
  // to the whole line, and its words pop in one by one as they are sung, each
  // giving the bubble a small bump. Lines take turns
  // between the two sides of the chat (left: the song, in dark bubbles;
  // right: you, in the song's colour). The first line after a break comes as
  // a shared place instead: a little night map (chatMap.ts) whose route draws
  // itself while the line is sung, "arriving" when the song ends. Older
  // messages scroll up and fade out at the top. Our own design.
  //
  // Plain DOM; per frame only class changes on the words being sung, and the
  // one map being sung redrawn (a small 2D canvas). The pops are CSS and
  // Web Animations (compositor), started once per word.
  import { onMount } from "svelte";
  import type { LyricsFollower } from "./lyrics.svelte";
  import { np } from "./nowPlaying.svelte";
  import { showLyric } from "./clean";
  import { css, lyricColors, mix, timeLine, type Rgb, type TimedLine } from "./lyricKit";
  import { chatMap, type MapInk } from "./chatMap";

  let {
    lyr,
    playing = true,
    light = false,
    scale = 1,
  }: { lyr: LyricsFollower; playing?: boolean; light?: boolean; scale?: number } = $props();

  let chat: HTMLDivElement | undefined = $state();
  const colors = $derived(lyricColors(np.palette));
  // Your bubbles: the song's lively colour, deep enough for white text.
  const mine = $derived(mix(colors.main, colors.deep, 0.28));
  const ink = $derived<MapInk>({
    land: mix([28, 29, 33], colors.deep, 0.15),
    park: mix([38, 66, 50], colors.second, 0.12),
    water: mix([30, 52, 78], colors.main, 0.1),
    route: colors.main,
  });

  /** The typing dots show this long (s) before a line. */
  const AHEAD = 0.55;
  /** At most this many messages in the chat (older ones have faded out). */
  const KEEP = 12;

  type Rec = {
    L: TimedLine;
    el: HTMLDivElement;
    words: HTMLSpanElement[];
    opened: boolean;
    done: boolean;
    /** Put on screen by a rebuild: words already sung show without popping. */
    quiet: boolean;
    map?: ReturnType<typeof chatMap>;
    eta?: HTMLSpanElement;
  };

  onMount(() => {
    const host = chat!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    let raf = 0,
      lastPos = 0,
      upto = -1;
    let made = new Map<number, Rec>();
    // Per song: which side each line is on, and which lines come as places.
    let side = new Map<number, "me" | "them">();
    let places = new Set<number>();

    function plan() {
      side = new Map();
      places = new Set();
      const lines = lyr.lyrics.lines;
      let k = 0,
        lastPlace = -1e9;
      lines.forEach((line, i) => {
        if (!showLyric(line.text, np.cleanLyrics).trim()) return;
        side.set(i, k % 2 ? "me" : "them");
        const prev = lines[i - 1];
        const afterBreak = prev && (!prev.text.trim() || line.timeMs - prev.timeMs > 9000);
        if (k > 0 && afterBreak && line.timeMs - lastPlace >= 20000) {
          places.add(i);
          lastPlace = line.timeMs;
        }
        k++;
      });
    }

    function clear() {
      host.textContent = "";
      made = new Map();
      upto = -1;
      const tr = np.track;
      if (!tr) return;
      const s = document.createElement("div");
      s.className = "stamp";
      const name = document.createElement("b");
      name.textContent = tr.title;
      s.append(name, ` · ${tr.artist} · ${new Date().toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}`);
      host.append(s);
    }

    const left = (t: number) => {
      const d = np.track?.durationMs;
      if (!d) return "";
      const s = Math.max(0, d / 1000 - t);
      return `Arriving in ${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
    };
    const wordSpans = (L: TimedLine, into: HTMLElement) =>
      L.words.map((w, k) => {
        if (k) into.append(" ");
        const s = document.createElement("span");
        s.className = "w";
        s.textContent = w.text;
        into.append(s);
        return s;
      });

    function add(i: number, t: number, instant: boolean) {
      const who = side.get(i);
      if (!who) return;
      const L = timeLine(lyr.lyrics.lines, i, np.cleanLyrics);
      if (!L.words.length) return;
      const msgs = host.querySelectorAll<HTMLDivElement>(".msg");
      const prev = msgs[msgs.length - 1];
      const el = document.createElement("div");
      el.className = `msg ${who} tail`;
      if (prev?.classList.contains(who)) prev.classList.remove("tail");
      else if (prev) el.classList.add("turn");
      if (instant || reduced.matches) el.style.animation = "none";
      const rec: Rec = { L, el, words: [], opened: false, done: false, quiet: instant };
      if (places.has(i)) {
        el.classList.add("place");
        const card = document.createElement("div");
        card.className = "card";
        const cv = document.createElement("canvas");
        const info = document.createElement("div");
        info.className = "info";
        const line = document.createElement("div");
        line.className = "line";
        rec.words = wordSpans(L, line);
        const sub = document.createElement("div");
        sub.className = "sub";
        const where = document.createElement("span");
        where.textContent = `${np.track?.title ?? ""} · ${np.track?.artist ?? ""}`;
        rec.eta = document.createElement("span");
        rec.eta.className = "eta";
        sub.append(where, rec.eta);
        info.append(line, sub);
        card.append(cv, info);
        el.append(card);
        append(el, instant);
        rec.map = chatMap(cv, i + 1 + (np.track?.title.length ?? 0) * 7, np.track?.title ?? "");
        rec.opened = true;
      } else {
        const b = document.createElement("div");
        b.className = "bubble";
        b.innerHTML = '<span class="dots"><i></i><i></i><i></i></span>';
        el.append(b);
        append(el, instant);
        if (instant && t >= L.start) open(rec, false);
      }
      made.set(i, rec);
      // Keep the chat short: older messages have already faded out at the top.
      const all = host.querySelectorAll(".msg");
      for (let k = 0; k < all.length - KEEP; k++) all[k].remove();
      for (const [k, r] of made) if (!r.el.isConnected) made.delete(k);
    }

    // The older messages glide up to make room (instead of jumping).
    function append(el: HTMLDivElement, instant: boolean) {
      const glide = !instant && !reduced.matches;
      const before = glide ? [...host.children].map((c) => [c, c.getBoundingClientRect().top] as const) : [];
      host.append(el);
      for (const [c, top] of before) {
        const dy = top - c.getBoundingClientRect().top;
        if (dy) c.animate([{ translate: `0 ${dy}px` }, { translate: "0 0" }], { duration: 420, easing: "cubic-bezier(0.25, 1.15, 0.4, 1)" });
      }
    }
    // Each sung word gives its bubble a small bump and a flash on the rim.
    function thump(b: HTMLElement | null) {
      b?.animate(
        [
          { transform: "scale(1)", boxShadow: "0 0 0 0 rgba(255,255,255,0)" },
          { transform: "scale(1.035)", boxShadow: "0 0 0 1.5px rgba(255,255,255,.55), 0 0 22px -4px rgba(255,255,255,.45)", offset: 0.3 },
          { transform: "scale(1)", boxShadow: "0 0 0 0 rgba(255,255,255,0)" },
        ],
        { duration: 300, easing: "ease-out" },
      );
    }

    function open(rec: Rec, animate: boolean) {
      rec.opened = true;
      const b = rec.el.querySelector<HTMLDivElement>(".bubble")!;
      const from = b.getBoundingClientRect();
      b.textContent = "";
      rec.words = wordSpans(rec.L, b);
      b.classList.add("open");
      if (!animate || reduced.matches) return;
      // The dots bubble grows into the line.
      const to = b.getBoundingClientRect();
      b.style.width = `${from.width}px`;
      b.style.height = `${from.height}px`;
      requestAnimationFrame(() => {
        b.style.width = `${to.width}px`;
        b.style.height = `${to.height}px`;
      });
      setTimeout(() => {
        b.style.width = "";
        b.style.height = "";
      }, 380);
      // A quick smear as it stretches open, as if thrown across.
      b.animate(
        [
          { filter: "blur(6px)", transform: "scaleY(0.82)" },
          { filter: "blur(0)", transform: "scaleY(1.06)", offset: 0.55 },
          { transform: "none" },
        ],
        { duration: 340, easing: "ease-out" },
      );
    }

    function update(rec: Rec, t: number, now: number) {
      const L = rec.L;
      if (!rec.opened && t >= L.start) open(rec, true);
      const pop = !rec.quiet && !reduced.matches;
      rec.words.forEach((w, k) => {
        const on = t >= L.words[k].t0;
        if (on && !w.classList.contains("on")) {
          w.classList.toggle("quiet", !pop);
          w.classList.add("on");
          if (pop) thump(rec.el.querySelector<HTMLElement>(".bubble, .card"));
        } else if (!on && w.classList.contains("on")) w.classList.remove("on", "quiet");
      });
      rec.quiet = false;
      const sungTo = L.words[L.words.length - 1].t1;
      if (rec.map) {
        const k = (t - L.start) / Math.max(0.5, sungTo - L.start + 0.3);
        rec.map.draw(k, ink, reduced.matches ? 0.5 : 0.5 + 0.5 * Math.sin(now / 380));
        rec.eta!.textContent = left(t);
      }
      if (rec.opened && t > sungTo + 0.6) {
        rec.done = true;
        rec.map?.draw(1, ink, 0.5);
      }
    }

    function rebuild(t: number) {
      clear();
      if (!lyr.synced) return;
      const next = lyr.lineAt((t + AHEAD) * 1000);
      for (let i = Math.max(0, next - 8); i <= next; i++) add(i, t, true);
      upto = next;
    }

    function frame(now: number) {
      raf = 0;
      const t = (np.positionAt() + lyr.lyrics.offsetMs) / 1000;
      if (Math.abs(t - lastPos) > 2.5 || t < lastPos - 0.3) rebuild(t);
      lastPos = t;
      if (lyr.synced) {
        const next = lyr.lineAt((t + AHEAD) * 1000);
        for (let i = upto + 1; i <= next; i++) add(i, t, false);
        upto = Math.max(upto, next);
        for (const rec of made.values()) if (!rec.done) update(rec, t, now);
      }
      // Paused: one frame, then wait (no work while nothing moves).
      if (playing) raf = requestAnimationFrame(frame);
    }
    const wake = () => {
      if (!raf) raf = requestAnimationFrame(frame);
    };

    const stop = $effect.root(() => {
      $effect(() => {
        void lyr.lyrics;
        void np.cleanLyrics;
        void scale;
        plan();
        rebuild((np.positionAt() + lyr.lyrics.offsetMs) / 1000);
        lastPos = (np.positionAt() + lyr.lyrics.offsetMs) / 1000;
        wake();
      });
      $effect(() => {
        void playing;
        void lyr.plan;
        wake();
      });
      // A new palette: the maps already on screen take the new colours too.
      $effect(() => {
        const k = ink;
        for (const rec of made.values()) if (rec.map && rec.done) rec.map.draw(1, k, 0.5);
      });
    });

    return () => {
      stop();
      cancelAnimationFrame(raf);
      host.textContent = "";
    };
  });
</script>

<div class="messages" class:light style:--me={css(mine as Rgb)} style:--k={scale}>
  <div class="chat" bind:this={chat} aria-hidden="true"></div>
  <!-- The line for screen readers (the chat is drawn for the eye). -->
  <p class="sr">{lyr.current ? showLyric(lyr.current.text, np.cleanLyrics) : ""}</p>
</div>

<style>
  .messages {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: clamp(320px, 54vh, 680px);
    pointer-events: none;
    font-family: "Instrument Sans Variable", system-ui, sans-serif;
  }
  /* The chat: a column in the middle; old messages fade out at the top. */
  .chat {
    position: absolute;
    left: 50%;
    top: 0;
    bottom: 0;
    transform: translateX(-50%);
    width: min(calc(620px * var(--k)), 100%);
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    overflow: hidden;
    -webkit-mask-image: linear-gradient(to bottom, transparent, #000 min(18%, 110px));
    mask-image: linear-gradient(to bottom, transparent, #000 min(18%, 110px));
  }
  .chat :global(.stamp) {
    align-self: center;
    font-size: calc(12.5px * var(--k));
    color: rgba(245, 244, 248, 0.6);
    margin: 10px 0 12px;
    text-shadow: 0 1px 8px rgba(0, 0, 0, 0.5);
  }
  .chat :global(.stamp b) {
    font-weight: 600;
    color: rgba(245, 244, 248, 0.85);
  }
  .chat :global(.msg) {
    max-width: 74%;
    margin-top: 4px;
    font-size: calc(clamp(17px, 1.5vw, 23px) * var(--k));
    line-height: 1.32;
    font-weight: 520;
    transform-origin: left bottom;
    animation: pop 0.42s cubic-bezier(0.2, 1.3, 0.4, 1) both;
  }
  .chat :global(.msg.me) {
    align-self: flex-end;
    transform-origin: right bottom;
  }
  .chat :global(.msg.them) {
    align-self: flex-start;
  }
  .chat :global(.msg.turn) {
    margin-top: 16px;
  }
  /* A new message springs up from its corner. */
  @keyframes pop {
    0% {
      opacity: 0;
      transform: translateY(12px) scale(0.35);
    }
    55% {
      opacity: 1;
      transform: translateY(-2px) scale(1.08);
    }
    80% {
      transform: scale(0.98);
    }
    100% {
      transform: none;
    }
  }
  .chat :global(.bubble) {
    padding: 0.45em 0.72em 0.5em;
    border-radius: 22px;
    overflow: hidden;
    white-space: nowrap;
    box-sizing: border-box;
    transition:
      width 0.32s cubic-bezier(0.3, 1.2, 0.4, 1),
      height 0.32s;
  }
  .chat :global(.bubble.open) {
    white-space: normal;
  }
  .chat :global(.them .bubble) {
    background: rgba(44, 43, 50, 0.94);
    color: #f3f1f7;
    transform-origin: left bottom;
  }
  .chat :global(.me .bubble) {
    background: var(--me);
    color: #fff;
    transform-origin: right bottom;
  }
  .light .chat :global(.bubble),
  .light .chat :global(.card) {
    box-shadow: 0 6px 24px -10px rgba(0, 0, 0, 0.7);
  }
  /* The last bubble of a run squares its corner on its own side. */
  .chat :global(.them.tail .bubble) {
    border-bottom-left-radius: 7px;
  }
  .chat :global(.me.tail .bubble) {
    border-bottom-right-radius: 7px;
  }
  /* Words pop in as they are sung: small and soft, a little too big, then
     settled. The bubble is already as wide as the whole line. */
  .chat :global(.w) {
    display: inline-block;
    opacity: 0;
    transform-origin: 50% 70%;
  }
  .chat :global(.w.on) {
    opacity: 1;
    animation: word 0.42s cubic-bezier(0.2, 1.4, 0.4, 1) both;
  }
  .chat :global(.w.on.quiet) {
    animation: none;
  }
  @keyframes word {
    0% {
      opacity: 0;
      transform: translateY(5px) scale(0.45);
      filter: blur(5px);
    }
    45% {
      opacity: 1;
      transform: translateY(-1px) scale(1.16);
      filter: blur(0);
    }
    100% {
      transform: none;
    }
  }
  .chat :global(.dots) {
    display: inline-flex;
    gap: 5px;
    padding: 3px 1px;
    vertical-align: middle;
  }
  .chat :global(.dots i) {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: currentColor;
    opacity: 0.35;
    animation: dot 1.1s infinite;
  }
  .chat :global(.dots i:nth-child(2)) {
    animation-delay: 0.15s;
  }
  .chat :global(.dots i:nth-child(3)) {
    animation-delay: 0.3s;
  }
  @keyframes dot {
    30% {
      opacity: 1;
      transform: translateY(-3px);
    }
    60% {
      opacity: 0.35;
      transform: none;
    }
  }
  /* A shared place. */
  .chat :global(.msg.place) {
    max-width: 82%;
  }
  .chat :global(.card) {
    width: min(calc(400px * var(--k)), 64vw);
    border-radius: 18px;
    overflow: hidden;
    background: rgba(36, 35, 41, 0.96);
    box-shadow: 0 10px 34px -16px rgba(0, 0, 0, 0.85);
  }
  .chat :global(.card canvas) {
    display: block;
    width: 100%;
    height: calc(170px * var(--k));
  }
  .chat :global(.card .info) {
    padding: 10px 14px 12px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
  }
  .chat :global(.card .line) {
    font-weight: 600;
    line-height: 1.28;
    color: #f5f4f8;
  }
  .chat :global(.card .sub) {
    margin-top: 5px;
    font-size: calc(12.5px * var(--k));
    color: rgba(245, 244, 248, 0.6);
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .chat :global(.card .eta) {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
    color: rgba(245, 244, 248, 0.85);
    font-weight: 600;
    white-space: nowrap;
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
    .chat :global(.msg),
    .chat :global(.w.on) {
      animation: none;
    }
    .chat :global(.bubble) {
      transition: none;
    }
    .chat :global(.dots i) {
      animation: none;
      opacity: 0.7;
    }
  }
</style>
