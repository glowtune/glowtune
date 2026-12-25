<script lang="ts" module>
  // Typed-out cells for the ASCII background's sketch (made once).
  const RAMP = " .,:;-~=+*ixo%#@";
  const ASCII = (() => {
    let s = "";
    for (let y = 0; y < 26; y++) {
      for (let x = 0; x < 70; x++) {
        const v = Math.sin(x * 0.18 + y * 0.31) * Math.cos(y * 0.22 - x * 0.07) * 0.5 + 0.5;
        s += RAMP[Math.floor(v * (RAMP.length - 1))];
      }
      s += "\n";
    }
    return s;
  })();
</script>

<script lang="ts">
  // A small drawing of a desktop scene in a given look, for Settings → Your
  // screens: the background, album card, clock, one lyric line and the dock,
  // each in its style. A sketch in CSS (no wallpapers running), so the
  // Settings window stays light; the screen itself shows the real thing.
  type Look = {
    stageWallpaper: string;
    stageLyricsStyle: string;
    stageClockStyle: string;
    stageArtStyle: string;
    stageDockStyle: string;
    stageClock: boolean;
    stageLyrics: boolean;
    stageCard?: boolean;
    stageDock: boolean;
    stageMotion: boolean;
  };
  let {
    look,
    colors,
    cover = null,
    line = "Your lyrics show here",
    time = "21:47",
    dim = false,
  }: { look: Look; colors: string[]; cover?: string | null; line?: string; time?: string; dim?: boolean } = $props();

  const a = $derived(colors[0] ?? "#ff5d8f");
  const b = $derived(colors[1] ?? colors[0] ?? "#ffb547");
  const c = $derived(colors[2] ?? colors[1] ?? colors[0] ?? "#6b4cff");
  const art = $derived(
    cover
      ? `url("${cover.replace(/"/g, "%22")}") center / cover`
      : `radial-gradient(circle at 68% 32%, ${b} 0 14%, transparent 15%), conic-gradient(from 200deg at 30% 70%, ${c}, ${a}, ${c})`,
  );
  const words = $derived(line.split(/\s+/).filter(Boolean).slice(0, 8));
</script>

<div
  class="scene"
  class:still={!look.stageMotion}
  class:dim
  style:--a={a}
  style:--b={b}
  style:--c={c}
  style:--cover={art}
  aria-hidden="true"
>
  <div class="wall {look.stageWallpaper}">{#if look.stageWallpaper === "ascii"}{ASCII}{/if}</div>
  {#if look.stageCard !== false}
    <div class="acard {look.stageArtStyle}">
      {#if look.stageArtStyle === "vinyl"}<div class="disc"></div>{/if}
      <div class="pic"></div>
    </div>
  {/if}
  {#if look.stageClock}
    <div class="clock {look.stageClockStyle}">
      {#if look.stageClockStyle === "flip"}{#each time.replace(":", "") as d}<b>{d}</b>{/each}
      {:else if look.stageClockStyle === "ring"}<span>{time}</span>
      {:else if look.stageClockStyle !== "dial"}{time}{/if}
    </div>
  {/if}
  {#if look.stageLyrics}
    <div class="lyr {look.stageLyricsStyle}">
      {#each words as w, i}{#if look.stageLyricsStyle === "flow" && i >= 3}<i>{w}</i>{:else}<b>{w}</b>{/if}{" "}{/each}
    </div>
  {/if}
  {#if look.stageDock}<div class="dock {look.stageDockStyle}"><i></i><i></i><i></i></div>{/if}
</div>

<style>
  .scene {
    position: relative;
    display: block;
    width: 100%;
    height: 100%;
    border-radius: 4px;
    overflow: hidden;
    background: #0b0910;
    container-type: inline-size;
    font-family: var(--font-display);
    transition: filter 200ms ease;
  }
  .scene.dim {
    filter: grayscale(1) brightness(0.35);
  }
  .scene > * {
    position: absolute;
  }
  .wall {
    inset: 0;
  }
  /* None: a plain desktop picture, for the user's own. */
  .wall.none {
    background: radial-gradient(120% 60% at 20% 118%, #4f6f63 60%, transparent 61%), radial-gradient(110% 70% at 95% 125%, #6d8a78 60%, transparent 61%),
      linear-gradient(180deg, #5b7fa3, #c3cfd2 75%);
  }
  .wall.art {
    inset: -10%;
    background: radial-gradient(60% 70% at 25% 30%, var(--a), transparent 70%), radial-gradient(60% 70% at 80% 70%, var(--c), transparent 70%),
      radial-gradient(50% 50% at 70% 20%, var(--b), transparent 70%), #120d18;
    filter: blur(6cqw) saturate(1.2);
    opacity: 0.85;
  }
  .wall.video {
    background: linear-gradient(180deg, #000 0 11%, transparent 11% 89%, #000 89%),
      radial-gradient(30% 45% at 58% 55%, color-mix(in oklab, var(--b) 70%, #fff), transparent 70%),
      linear-gradient(120deg, color-mix(in oklab, var(--c) 60%, #000), color-mix(in oklab, var(--a) 40%, #000));
  }
  .wall.cover {
    background: radial-gradient(closest-side, color-mix(in oklab, var(--a) 40%, transparent), transparent), #0e0b12;
  }
  .wall.cover::after {
    content: "";
    position: absolute;
    width: 34%;
    aspect-ratio: 1;
    left: 50%;
    top: 46%;
    translate: -50% -50%;
    border-radius: 2px;
    background: var(--cover);
    box-shadow: 0 2cqw 6cqw rgba(0, 0, 0, 0.6);
  }
  .wall.water {
    background: repeating-radial-gradient(circle at 50% 120%, color-mix(in oklab, var(--c) 50%, transparent) 0 2cqw, transparent 2cqw 4.5cqw),
      linear-gradient(180deg, color-mix(in oklab, var(--c) 40%, #061018), #03070c);
  }
  .wall.frost {
    background: radial-gradient(circle, rgba(255, 255, 255, 0.5) 0.25cqw, transparent 0.35cqw) 0 0 / 3cqw 3cqw,
      radial-gradient(70% 70% at 40% 40%, color-mix(in oklab, var(--b) 45%, #cfe6ff), color-mix(in oklab, var(--c) 40%, #1a2230));
    filter: saturate(0.7);
  }
  .wall.halftone {
    background: radial-gradient(circle, var(--a) 0.9cqw, transparent 1cqw) 0 0 / 2.6cqw 2.6cqw, #17101a;
    mask: radial-gradient(70% 80% at 35% 45%, #000 30%, rgba(0, 0, 0, 0.25));
  }
  .wall.mosaic {
    background: conic-gradient(var(--a) 25%, var(--c) 0 50%, var(--b) 0 75%, color-mix(in oklab, var(--a) 50%, var(--c)) 0) 0 0 / 9cqw 9cqw;
    filter: brightness(0.55) saturate(1.1);
  }
  .wall.silk {
    inset: -6%;
    background: linear-gradient(115deg, transparent 20%, color-mix(in oklab, var(--a) 80%, #fff) 32%, transparent 44%),
      linear-gradient(100deg, var(--c) 0%, color-mix(in oklab, var(--a) 60%, var(--c)) 50%, #140c1c 100%);
    filter: blur(1.5cqw);
  }
  .wall.dots {
    background: radial-gradient(circle, var(--b) 0.5cqw, transparent 0.6cqw) 0 0 / 2.4cqw 2.4cqw,
      linear-gradient(160deg, color-mix(in oklab, var(--c) 45%, #000), #07060a);
  }
  .wall.living {
    inset: -4%;
    background: var(--cover);
    filter: blur(0.6cqw) brightness(0.7);
  }
  .wall.aurora {
    inset: -8%;
    background: radial-gradient(40% 90% at 25% 0%, color-mix(in oklab, var(--b) 70%, #3dffa8), transparent 70%),
      radial-gradient(45% 100% at 70% 0%, var(--c), transparent 70%),
      radial-gradient(60% 60% at 50% 100%, color-mix(in oklab, var(--a) 40%, transparent), transparent 70%), #07060d;
    filter: blur(2cqw);
  }
  .wall.ascii {
    font: 700 2.1cqw/1 ui-monospace, Consolas, monospace;
    letter-spacing: 0.1cqw;
    padding: 1cqw;
    white-space: pre;
    overflow: hidden;
    background: linear-gradient(135deg, var(--a), var(--b) 45%, var(--c));
    background-clip: text;
    color: transparent;
  }
  .still .wall {
    filter: saturate(0.9);
  }

  /* Album card */
  .acard {
    left: 7%;
    top: 30%;
    width: 22%;
    aspect-ratio: 1;
  }
  .acard .pic {
    position: absolute;
    inset: 0;
    z-index: 1;
    border-radius: 0.8cqw;
    background: var(--cover);
  }
  .acard.tilt .pic {
    transform: perspective(30cqw) rotateY(18deg) rotateX(4deg);
    box-shadow: 2cqw 2cqw 4cqw rgba(0, 0, 0, 0.5);
  }
  .acard.print .pic {
    border: 1.1cqw solid #f4efe6;
    border-bottom-width: 4cqw;
    border-radius: 0.3cqw;
    box-shadow: 0 1.5cqw 3cqw rgba(0, 0, 0, 0.5);
    rotate: -3deg;
  }
  .acard.vinyl .disc {
    position: absolute;
    inset: 4% -30% 4% 34%;
    border-radius: 50%;
    background: radial-gradient(circle, var(--a) 0 12%, #111 13% 15%, #1a1a1a 16%, #0a0a0a 17% 30%, #191919 31%, #090909 32% 60%, #161616 61%, #0a0a0a 62%);
    box-shadow: 0 1cqw 3cqw rgba(0, 0, 0, 0.6);
  }
  .acard.glow .pic {
    box-shadow: 0 0 6cqw 1cqw color-mix(in oklab, var(--a) 70%, transparent);
  }

  /* Clock */
  .clock {
    left: 7%;
    top: 8%;
    line-height: 0.9;
    color: #fff;
  }
  .clock.outline {
    font-size: 11cqw;
    font-weight: 800;
    color: transparent;
    -webkit-text-stroke: 0.25cqw rgba(255, 255, 255, 0.9);
  }
  .clock.solid {
    font-size: 11cqw;
    font-weight: 800;
    letter-spacing: -0.04em;
  }
  .clock.minimal {
    font-size: 5cqw;
    font-weight: 300;
    letter-spacing: 0.04em;
    opacity: 0.85;
  }

  .clock.flip {
    display: flex;
    gap: 0.5cqw;
    font-size: 7cqw;
    font-weight: 800;
  }
  .clock.flip b {
    padding: 1.6cqw 0.9cqw;
    border-radius: 1cqw;
    background: linear-gradient(rgba(12, 10, 16, 0.8) 49%, rgba(0, 0, 0, 0.95) 49% 51%, rgba(12, 10, 16, 0.7) 51%);
  }
  .clock.flip b:nth-of-type(2) {
    margin-right: 1.2cqw;
  }
  .clock.dial,
  .clock.ring {
    width: 15cqw;
    height: 15cqw;
    border-radius: 50%;
  }
  /* Ten to two: two hands from the middle. */
  .clock.dial {
    border: 0.5cqw solid rgba(255, 255, 255, 0.75);
    background:
      linear-gradient(#fff, #fff) 50% 22% / 0.7cqw 6cqw no-repeat,
      linear-gradient(var(--a), var(--a)) 82% 50% / 4.6cqw 0.7cqw no-repeat;
  }
  .clock.ring {
    display: grid;
    place-items: center;
    font-size: 4cqw;
    font-weight: 700;
    background: conic-gradient(var(--a) 0 62%, rgba(255, 255, 255, 0.2) 0);
    mask: radial-gradient(circle, #000 5.6cqw, transparent 5.7cqw 6.5cqw, #000 6.6cqw);
  }
  .clock.ring span {
    display: grid;
    place-items: center;
    width: 11.4cqw;
    height: 11.4cqw;
    border-radius: 50%;
    background: rgba(12, 10, 16, 0.75);
  }

  /* One lyric line, in the look's style */
  .lyr {
    left: 36%;
    right: 5%;
    top: 40%;
    color: #fff;
    font-size: 4.2cqw;
    line-height: 1.08;
    text-shadow: 0 0.4cqw 2cqw rgba(0, 0, 0, 0.5);
  }
  .lyr b {
    font-weight: inherit;
  }
  .lyr.flow {
    font-weight: 560;
  }
  .lyr.flow i {
    font-style: normal;
    opacity: 0.45;
  }
  .lyr.bold {
    font-weight: 850;
    text-transform: uppercase;
    font-size: 4.8cqw;
    letter-spacing: -0.02em;
  }
  .lyr.karaoke {
    font-weight: 750;
    background: linear-gradient(90deg, #fff 55%, rgba(255, 255, 255, 0.35) 55%);
    background-clip: text;
    color: transparent;
    text-shadow: none;
  }
  .lyr.outline {
    font-weight: 850;
    font-size: 4.8cqw;
    color: transparent;
    -webkit-text-stroke: 0.18cqw #fff;
  }
  .lyr.sticker {
    right: auto;
    left: 38%;
    max-width: 52%;
    font-weight: 800;
    color: #111;
    background: #fff;
    padding: 0.8cqw 1.4cqw;
    rotate: -4deg;
    border-radius: 0.6cqw;
    box-shadow: 0.6cqw 0.6cqw 0 var(--a);
    text-shadow: none;
  }
  .lyr.stars {
    font-weight: 600;
    text-shadow: 0 0 1.5cqw var(--b), 0 0 4cqw var(--a);
  }
  .lyr.depth {
    font-weight: 850;
    text-shadow: 0.3cqw 0.3cqw 0 var(--c), 0.6cqw 0.6cqw 0 color-mix(in oklab, var(--c) 50%, #000);
  }
  .lyr.rain {
    font-weight: 600;
  }
  .lyr.rain b {
    display: inline-block;
  }
  .lyr.rain b:nth-of-type(odd) {
    translate: 0 -0.8cqw;
    opacity: 0.7;
  }
  .lyr.orbit {
    font-weight: 600;
    font-size: 3.4cqw;
    letter-spacing: 0.3em;
    text-transform: lowercase;
  }
  .lyr.shards {
    font-weight: 850;
    font-style: italic;
    transform: skewX(-12deg);
  }
  .lyr.code {
    font-family: ui-monospace, Consolas, monospace;
    font-size: 3.2cqw;
    color: color-mix(in oklab, var(--b) 60%, #fff);
  }
  .lyr.code::before {
    content: "> ";
    color: var(--a);
  }
  .lyr.melt {
    font-weight: 800;
    filter: blur(0.12cqw);
    text-shadow: 0 1.2cqw 1cqw rgba(255, 255, 255, 0.35);
  }
  .lyr.tags b {
    display: inline-block;
    margin: 0 0.4cqw 0.6cqw 0;
    padding: 0.4cqw 1cqw;
    font-size: 2.8cqw;
    font-weight: 650;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.16);
    border: 0.12cqw solid rgba(255, 255, 255, 0.4);
  }
  .lyr.garden {
    font-weight: 650;
  }
  .lyr.garden::after {
    content: " ✿ ❀";
    color: var(--b);
  }
  .lyr.stack {
    font-weight: 800;
    font-size: 3.8cqw;
    text-transform: uppercase;
  }
  .lyr.stack b {
    display: block;
  }
  .lyr.stack b:nth-of-type(2) {
    opacity: 0.6;
  }
  .lyr.stack b:nth-of-type(n + 3) {
    opacity: 0.3;
  }
  .lyr.lens {
    font-weight: 500;
  }
  .lyr.lens b:nth-of-type(2) {
    display: inline-block;
    font-size: 1.7em;
    font-weight: 850;
  }
  .lyr.focus {
    font-weight: 500;
  }
  .lyr.focus b {
    filter: blur(0.3cqw);
    opacity: 0.5;
  }
  .lyr.focus b:nth-of-type(-n + 2) {
    filter: none;
    opacity: 1;
    font-weight: 800;
  }
  .lyr.poster {
    font-weight: 850;
    font-stretch: 75%;
    font-size: 6.4cqw;
    line-height: 0.92;
    text-transform: uppercase;
  }
  .lyr.poster b:nth-of-type(2) {
    background: var(--a);
    color: #0b0910;
    padding: 0 0.6cqw;
  }
  .lyr.messages {
    left: 44%;
    font-family: var(--font-app);
    font-weight: 560;
    font-size: 3cqw;
    background: color-mix(in oklab, var(--c) 85%, #fff);
    padding: 1cqw 1.8cqw;
    border-radius: 2.4cqw 2.4cqw 0.6cqw 2.4cqw;
    text-shadow: none;
  }
  .lyr.spark {
    font-family: "Glowtune Spark", "Newsreader Variable", Georgia, serif;
    font-style: italic;
    font-weight: 450;
    font-size: 4.6cqw;
  }
  .lyr.spark::before {
    content: "";
    position: absolute;
    left: -10%;
    right: 20%;
    top: 120%;
    height: 0.35cqw;
    border-radius: 99px;
    background: linear-gradient(90deg, transparent, var(--a), #fff);
    box-shadow: 0 0 1.5cqw var(--a);
  }
  .lyr.spark b:nth-of-type(-n + 3) {
    font-weight: 700;
  }
  /* Words at different heights, strung on one line. */
  .lyr.graph {
    font-weight: 820;
    text-transform: uppercase;
    font-size: 3.7cqw;
    line-height: 1.75;
  }
  .lyr.graph b {
    display: inline-block;
    border-bottom: 0.3cqw solid var(--a);
    padding: 0 1.4cqw 0.1cqw 0;
  }
  .lyr.graph b:nth-of-type(even) {
    translate: 0 -1.1cqw;
    border-color: var(--b);
  }
  .lyr.graph b:nth-of-type(2) {
    color: var(--a);
  }
  /* Light and dark bands, like polished metal. */
  .lyr.chrome {
    font-family: Georgia, "Times New Roman", serif;
    font-weight: 700;
    font-size: 5.2cqw;
    background: linear-gradient(#fff 12%, #7c8596 42%, #eef2fa 52%, #5b6373 78%, #dfe5f0);
    background-clip: text;
    color: transparent;
  }
  .lyr.editor {
    font-family: ui-monospace, Consolas, monospace;
    font-weight: 700;
    font-size: 3.2cqw;
    rotate: -3deg;
  }
  .lyr.editor b:nth-of-type(odd) {
    color: #7fa6ff;
  }
  .lyr.editor b:nth-of-type(even) {
    color: #ffb35c;
  }
  .lyr.editor::after {
    content: "";
    display: inline-block;
    width: 1.8cqw;
    height: 3.4cqw;
    margin-left: 0.5cqw;
    vertical-align: -0.6cqw;
    background: var(--a);
  }
  /* Words turning along a curve. */
  .lyr.spiral {
    font-weight: 650;
    font-size: 3.7cqw;
  }
  .lyr.spiral b {
    display: inline-block;
    font-weight: inherit;
  }
  .lyr.spiral b:nth-of-type(3n + 1) {
    rotate: 14deg;
    translate: 0 -1.2cqw;
    opacity: 0.6;
  }
  .lyr.spiral b:nth-of-type(3n) {
    rotate: -14deg;
    translate: 0 -1.2cqw;
    opacity: 0.6;
  }

  /* Dock */
  .dock {
    bottom: 4%;
    height: 7%;
  }
  .dock.bar,
  .dock.pill {
    background: rgba(20, 16, 28, 0.6);
    border: 0.1cqw solid rgba(255, 255, 255, 0.18);
  }
  .dock.bar {
    left: 4%;
    right: 4%;
    border-radius: 1.2cqw;
  }
  .dock.pill {
    left: 30%;
    right: 30%;
    border-radius: 99px;
  }
  .dock.islands {
    left: 18%;
    right: 18%;
    display: flex;
    gap: 2%;
  }
  .dock.islands i {
    flex: 1;
    border-radius: 99px;
    background: rgba(20, 16, 28, 0.65);
    border: 0.1cqw solid rgba(255, 255, 255, 0.18);
  }
  .dock.islands i:nth-child(2) {
    flex: 2;
  }
  .dock.line {
    left: 20%;
    right: 20%;
    bottom: 6%;
    height: 0.4cqw;
    border-radius: 99px;
    background: linear-gradient(90deg, #fff 40%, rgba(255, 255, 255, 0.25) 40%);
  }
  .dock:not(.islands) i {
    display: none;
  }
</style>
