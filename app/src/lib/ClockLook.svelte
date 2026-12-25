<script module lang="ts">
  export type ClockKind = "flip" | "dial" | "ring";
  /** How wide and tall a clock is, its date and AM/PM included, in its own
   *  units (`--u`). A box you drag for it has this shape. */
  export function clockBox(kind: ClockKind, suffix: boolean): [number, number] {
    if (kind === "flip") return [52, suffix ? 23.4 : 20.8];
    return kind === "dial" ? [28, 31] : [27, 27];
  }
</script>

<script lang="ts">
  // The newer clock looks for the desktop scene.
  //
  //   flip   split-flap cards that turn over when the minute changes
  //   dial   a round analogue face with a thin sweeping second hand
  //   ring   the time inside a ring that fills as the song plays
  //
  // All plain markup and CSS; the Flip's turn is a CSS animation, the Dial
  // redraws once a second (only while the scene is showing), the Ring just
  // follows the song's progress. Nothing here runs per frame.
  import { untrack } from "svelte";

  let {
    kind,
    time,
    suffix,
    date,
    progress,
    title,
    active,
    sized = false,
  }: {
    kind: ClockKind;
    /** The time as the clock formats it, e.g. "9:41" or "21:05". */
    time: string;
    /** AM / PM (empty on a 24-hour clock). */
    suffix: string;
    /** The long date line. */
    date: string;
    /** How far through the song, 0..1. */
    progress: number;
    title: string;
    /** False while the scene is covered: nothing ticks. */
    active: boolean;
    /** It has a box of your own size (a size container): fill that. */
    sized?: boolean;
  } = $props();
  const box = $derived(clockBox(kind, Boolean(suffix)));

  // ── Flip ──
  const digits = $derived.by(() => {
    const [h = "", m = ""] = time.split(":");
    const hh = h.padStart(2, "0").slice(-2);
    return [hh[0], hh[1], m[0] ?? "0", m[1] ?? "0"];
  });
  type Card = { cur: string; prev: string; go: boolean };
  let cards = $state<Card[]>(untrack(() => digits).map((d) => ({ cur: d, prev: d, go: false })));
  $effect(() => {
    const want = digits;
    untrack(() => {
      want.forEach((ch, i) => {
        const c = cards[i];
        if (!c || c.cur === ch) return;
        c.prev = c.cur;
        c.cur = ch;
        c.go = false;
        requestAnimationFrame(() => (c.go = true));
        setTimeout(() => {
          c.prev = c.cur;
          c.go = false;
        }, 620);
      });
    });
  });

  // ── Dial ──
  let now = $state(new Date());
  $effect(() => {
    if (kind !== "dial" || !active) return;
    now = new Date();
    const id = setInterval(() => (now = new Date()), 1000);
    return () => clearInterval(id);
  });
  const sec = $derived(now.getSeconds() * 6);
  const min = $derived(now.getMinutes() * 6 + now.getSeconds() * 0.1);
  const hour = $derived((now.getHours() % 12) * 30 + now.getMinutes() * 0.5);
  const ticks = Array.from({ length: 60 }, (_, i) => {
    const big = i % 5 === 0;
    const a = (i * 6 * Math.PI) / 180;
    const r1 = big ? 86 : 90;
    return { big, x1: 100 + r1 * Math.sin(a), y1: 100 - r1 * Math.cos(a), x2: 100 + 96 * Math.sin(a), y2: 100 - 96 * Math.cos(a) };
  });
  // The ring's short date ("Sun, Dec 20") from the long one the page already made.
  const shortDate = $derived(date.replace(/^(\w{3})\w*,\s*(\w{3})\w*/, "$1, $2"));
</script>

<div class="cl k-{kind}" class:sized style:--bw={box[0]} style:--bh={box[1]}>
  {#if kind === "flip"}
    <p class="date">{date}</p>
    <div class="flip" role="img" aria-label={`${time} ${suffix}`}>
      <div class="pair">
        {#each [0, 1] as i}
          {@render card(cards[i])}
        {/each}
      </div>
      <div class="colon"><i></i><i></i></div>
      <div class="pair">
        {#each [2, 3] as i}
          {@render card(cards[i])}
        {/each}
      </div>
    </div>
    {#if suffix}<p class="suffix">{suffix}</p>{/if}
  {:else if kind === "dial"}
    <svg class="dial" viewBox="0 0 200 200" role="img" aria-label={`${time} ${suffix}`}>
      <defs>
        <!-- In the face's own units: a gradient fitted to a straight hand (no width) isn't drawn at all. -->
        <linearGradient id="dl-ink" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="200" y2="200">
          <stop offset="0" style="stop-color: color-mix(in oklab, var(--c1) 70%, white)" />
          <stop offset="1" style="stop-color: color-mix(in oklab, var(--c2) 70%, white)" />
        </linearGradient>
      </defs>
      <circle class="rim" cx="100" cy="100" r="98" />
      {#each ticks as t}
        <line class="tk" class:big={t.big} x1={t.x1} y1={t.y1} x2={t.x2} y2={t.y2} />
      {/each}
      <line class="hh" x1="100" y1="100" x2="100" y2="58" transform={`rotate(${hour} 100 100)`} />
      <line class="mh" x1="100" y1="100" x2="100" y2="34" transform={`rotate(${min} 100 100)`} />
      <line class="sh" x1="100" y1="112" x2="100" y2="26" transform={`rotate(${sec} 100 100)`} />
      <circle class="pin" cx="100" cy="100" r="3.6" />
    </svg>
    <p class="date dial-date">{date}</p>
  {:else}
    <div class="ringclock" style:--pn={(progress * 100).toFixed(2)}>
      <svg viewBox="0 0 100 100" aria-hidden="true">
        <defs>
          <linearGradient id="rg-ink" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" style="stop-color: color-mix(in oklab, var(--c1) 80%, white)" />
            <stop offset="1" style="stop-color: color-mix(in oklab, var(--c2) 80%, white)" />
          </linearGradient>
        </defs>
        <circle class="trk" cx="50" cy="50" r="47" fill="none" />
        <circle class="arc" cx="50" cy="50" r="47" fill="none" pathLength="100" stroke-linecap="round" />
      </svg>
      <div class="mid" role="img" aria-label={`${time} ${suffix}`}>
        <div class="t">{time}</div>
        <div class="s">{suffix ? `${suffix} · ` : ""}{shortDate}</div>
        {#if title}<div class="song">{title}</div>{/if}
      </div>
    </div>
  {/if}
</div>

{#snippet card(c: Card)}
  <div class="fc" class:go={c.go}>
    <div class="half top"><span>{c.cur}</span></div>
    <div class="half bot"><span>{c.prev}</span></div>
    <div class="half top flap ftop"><span>{c.prev}</span></div>
    <div class="half bot flap fbot"><span>{c.cur}</span></div>
  </div>
{/snippet}

<style>
  /* One unit = about 1% of the screen's height, like the clock's own size. */
  .cl {
    --u: clamp(6px, 0.95vh, 14px);
    display: grid;
    justify-items: center;
    text-align: center;
  }
  .date {
    margin: 0 0 calc(1.4 * var(--u));
    font-size: clamp(14px, 1.15vw, 22px);
    font-weight: 560;
    letter-spacing: 0.01em;
    color: rgba(255, 255, 255, 0.72);
  }
  .suffix {
    margin: calc(1.2 * var(--u)) 0 0;
    line-height: 1;
    font-size: clamp(12px, 0.95vw, 18px);
    font-weight: 600;
    color: rgba(255, 255, 255, 0.55);
  }

  /* Flip */
  .flip {
    display: flex;
    align-items: center;
    gap: calc(1.1 * var(--u));
    filter: drop-shadow(0 0 calc(1.6 * var(--u)) color-mix(in oklab, var(--c1) 40%, transparent));
  }
  .pair {
    display: flex;
    gap: calc(0.8 * var(--u));
  }
  .fc {
    position: relative;
    width: calc(11.5 * var(--u));
    height: calc(17 * var(--u));
    perspective: calc(60 * var(--u));
    font-family: var(--font-display);
    font-weight: 600;
    font-size: calc(14.5 * var(--u));
    line-height: calc(17 * var(--u));
    text-align: center;
  }
  .half {
    position: absolute;
    left: 0;
    right: 0;
    height: 50%;
    overflow: hidden;
    background: linear-gradient(180deg, color-mix(in oklab, var(--c1) 22%, #1c1825), color-mix(in oklab, var(--c2) 10%, #14111b));
  }
  .half span {
    position: absolute;
    left: 0;
    right: 0;
    height: calc(17 * var(--u));
    background: linear-gradient(180deg, color-mix(in oklab, var(--c1) 60%, white), color-mix(in oklab, var(--c2) 60%, white));
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }
  .top {
    top: 0;
    border-radius: calc(1.3 * var(--u)) calc(1.3 * var(--u)) 0 0;
    border-bottom: calc(0.12 * var(--u)) solid rgba(0, 0, 0, 0.6);
    box-shadow: inset 0 calc(0.1 * var(--u)) 0 rgba(255, 255, 255, 0.08);
  }
  .top span {
    top: 0;
  }
  .bot {
    bottom: 0;
    border-radius: 0 0 calc(1.3 * var(--u)) calc(1.3 * var(--u));
    background: linear-gradient(180deg, color-mix(in oklab, var(--c1) 14%, #17141f), color-mix(in oklab, var(--c2) 8%, #110e17));
  }
  .bot span {
    bottom: 0;
  }
  .flap {
    backface-visibility: hidden;
    z-index: 3;
  }
  .ftop {
    top: 0;
    transform-origin: 50% 100%;
  }
  .fbot {
    bottom: 0;
    transform-origin: 50% 0;
    transform: rotateX(90deg);
  }
  .fc.go .ftop {
    animation: flapA 0.28s ease-in forwards;
  }
  .fc.go .fbot {
    animation: flapB 0.28s 0.28s ease-out forwards;
  }
  @keyframes flapA {
    to {
      transform: rotateX(-90deg);
    }
  }
  @keyframes flapB {
    from {
      transform: rotateX(90deg);
    }
    to {
      transform: rotateX(0);
    }
  }
  .colon {
    display: grid;
    gap: calc(2.4 * var(--u));
  }
  .colon i {
    width: calc(1.1 * var(--u));
    height: calc(1.1 * var(--u));
    border-radius: 50%;
    background: color-mix(in oklab, var(--c1) 55%, white);
    box-shadow: 0 0 calc(1.4 * var(--u)) var(--c1);
  }

  /* Dial */
  .dial {
    width: calc(27 * var(--u));
    height: calc(27 * var(--u));
    overflow: visible;
    filter: drop-shadow(0 0 calc(1.8 * var(--u)) color-mix(in oklab, var(--c1) 45%, transparent));
  }
  .dial .rim {
    fill: rgba(20, 17, 27, 0.55);
    stroke: url(#dl-ink);
    stroke-width: 1.4;
  }
  .dial .tk {
    stroke: rgba(255, 255, 255, 0.35);
    stroke-width: 1.2;
  }
  .dial .tk.big {
    stroke: rgba(255, 255, 255, 0.85);
    stroke-width: 2.4;
  }
  .dial .hh,
  .dial .mh {
    stroke: url(#dl-ink);
    stroke-width: 4.2;
    stroke-linecap: round;
  }
  .dial .mh {
    stroke-width: 3;
  }
  .dial .sh {
    stroke: var(--c1);
    stroke-width: 1.4;
    filter: drop-shadow(0 0 2px var(--c1));
    transition: transform 0.25s ease-out;
  }
  .dial .pin {
    fill: #fff;
  }
  .dial-date {
    margin: calc(1.4 * var(--u)) 0 0;
  }

  /* Ring */
  .ringclock {
    position: relative;
    width: calc(26 * var(--u));
    height: calc(26 * var(--u));
    display: grid;
    place-items: center;
  }
  .ringclock svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    transform: rotate(-90deg);
    overflow: visible;
    filter: drop-shadow(0 0 calc(1.6 * var(--u)) color-mix(in oklab, var(--c1) 50%, transparent));
  }
  .trk {
    stroke: rgba(255, 255, 255, 0.12);
    stroke-width: 2.4;
  }
  .arc {
    stroke: url(#rg-ink);
    stroke-width: 2.8;
    stroke-dasharray: var(--pn) 100;
    transition: stroke-dasharray 0.6s linear;
  }
  .mid {
    z-index: 1;
    max-width: 80%;
  }
  .t {
    font-family: var(--font-display);
    font-weight: 300;
    font-stretch: 75%;
    font-size: calc(8 * var(--u));
    letter-spacing: -0.03em;
    line-height: 1;
  }
  .s {
    margin-top: calc(0.8 * var(--u));
    font-size: clamp(11px, 0.9vw, 16px);
    color: rgba(255, 255, 255, 0.62);
  }
  .song {
    margin-top: calc(0.4 * var(--u));
    font-size: clamp(11px, 0.95vw, 17px);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Your own size: the unit comes from the box, and the small text goes along. */
  .sized {
    --u: min(100cqw / var(--bw), 100cqh / var(--bh));
  }
  .sized .date {
    font-size: calc(1.7 * var(--u));
    line-height: 1.3;
  }
  .sized .suffix {
    font-size: calc(1.4 * var(--u));
  }
  .sized .s {
    font-size: calc(1.3 * var(--u));
  }
  .sized .song {
    font-size: calc(1.35 * var(--u));
  }
  /* Too small to read: just the time. */
  @container (max-height: 130px) {
    .sized .date,
    .sized .suffix,
    .sized .s,
    .sized .song {
      display: none;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .fc.go .ftop,
    .fc.go .fbot {
      animation-duration: 0s;
    }
    .dial .sh,
    .arc {
      transition: none;
    }
  }
</style>
