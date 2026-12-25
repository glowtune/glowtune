<script lang="ts">
  // What the scene looks like as your wallpaper, next to moving its lyrics and
  // clock: a picture of every screen (click one to edit it), then the lyrics,
  // background, clock, edge glow and colours, each with its own Shuffle.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { np } from "./nowPlaying.svelte";
  import ColorWheel from "./ColorWheel.svelte";
  import LookPicker from "./LookPicker.svelte";
  import ScreenSketch from "./ScreenSketch.svelte";
  import { GlowShape, GLOWS, GLOW_NOTES, PARTICLES } from "./glowShape.svelte";
  import { LYRICS, CLOCKS, WALLS, NO_WALL } from "./sceneLooks";
  import { NO_SHUFFLE, type ScreenLook, type ShuffleKey, type ShuffleSec, type Shuffles } from "./screens";

  type Look = Omit<ScreenLook, "screen" | "rect" | "off" | "shuffle"> & { shuffle?: Shuffles | null };
  type Monitor = { name: string; primary: boolean; x: number; look: string | null };
  let {
    look,
    looks,
    each,
    screenId,
    beats,
    save,
    onscreen,
    onroll,
    oncopy,
  }: {
    /** What this screen shows now. */
    look: Look;
    /** Every screen's look (each screen its own). */
    looks: ScreenLook[];
    each: boolean;
    screenId: string | null;
    /** The backgrounds that move with the beat. */
    beats: string[];
    save: (patch: Record<string, unknown>) => void;
    /** The wallpaper on or off on a screen; `next`: the one the panel moves to. */
    onscreen: (id: string, on: boolean, next?: string) => void;
    onroll: (k: ShuffleKey) => void;
    /** Take the look the scene has behind your windows. */
    oncopy: () => void;
  } = $props();

  const TABS = [
    { id: "lyrics", name: "Lyrics" },
    { id: "wall", name: "Background" },
    { id: "clock", name: "Clock" },
    { id: "glow", name: "Glow" },
    { id: "colors", name: "Colours" },
  ] as const;
  let tab = $state<(typeof TABS)[number]["id"]>("lyrics");

  let monitors = $state<Monitor[]>([]);
  onMount(() => {
    invoke<Monitor[]>("list_monitors")
      .then((m) => (monitors = m.sort((a, b) => a.x - b.x)))
      .catch(() => {});
    glow.read();
    const off = listen("themes-changed", () => glow.read());
    return () => void off.then((f) => f());
  });
  const idOf = (m: Monitor) => m.look ?? m.name;
  const screens = $derived(
    each
      ? monitors.map((m) => {
          const own = idOf(m) === screenId;
          const l = own ? (look as ScreenLook) : looks.find((l) => l.screen === idOf(m));
          return { m, l: l ?? look, own, on: !l?.off };
        })
      : [],
  );
  const lastOn = $derived(screens.filter((s) => s.on).length < 2);
  /** The switch under each screen. Off on this one: the panel moves to one it's still on. */
  function flip(s: (typeof screens)[number]) {
    if (s.on && lastOn) return;
    const next = s.on && s.own ? screens.find((o) => o.on && !o.own) : undefined;
    onscreen(idOf(s.m), !s.on, next && idOf(next.m));
  }
  const nameOf = (m: Monitor) => (m.primary ? "Main screen" : `Screen ${/(\d+)\s*$/.exec(m.name)?.[1] ?? ""}`.trim());

  const sec = (k: ShuffleKey): ShuffleSec => look.shuffle?.[k] ?? { on: false, picks: [] };
  const setSec = (k: ShuffleKey, v: ShuffleSec) => save({ shuffle: { ...NO_SHUFFLE, ...look.shuffle, [k]: v } });

  const glow = new GlowShape();
  const palette = (l: { artworkColors: boolean; customColors: string[] }) =>
    l.artworkColors || !l.customColors.length ? np.albumPalette : l.customColors;
  const colors = $derived(palette(look));
  const cover = $derived(np.track?.artUrl ?? null);
  const EMPTY = { stageClock: false, stageLyrics: false, stageCard: false, stageDock: false, stageMotion: false };
  /** What the wallpaper shows of a look: no album card, no dock. */
  const shown = (l: Look) => ({ ...l, stageCard: false, stageDock: false, stageMotion: false });

  const MORE = ["#ffb13d", "#3dffa8", "#a63dff"];
  function count(n: number) {
    const c = [...look.customColors];
    while (c.length < n) c.push(MORE[c.length % MORE.length]);
    save({ customColors: c.slice(0, n) });
  }
  function setColor(i: number, hex: string) {
    const c = [...look.customColors];
    c[i] = hex;
    save({ customColors: c });
  }
  const NAMES = ["Primary", "Secondary", "Third"];
</script>

{#snippet toggle(key: "stageLyrics" | "stageEmoji" | "stageClock" | "stageMotion" | "stageBeat", name: string)}
  {@const on = look[key] !== false}
  <button class="toggle" role="switch" aria-checked={on} class:on onclick={() => save({ [key]: !on })}>
    <span>{name}</span><i aria-hidden="true"></i>
  </button>
{/snippet}
{#snippet lyricTile(id: string)}<span class="near words"><ScreenSketch look={{ ...look, ...EMPTY, stageLyrics: true, stageLyricsStyle: id }} {colors} {cover} line="Carry moonlight" /></span>{/snippet}
{#snippet wallTile(id: string)}<ScreenSketch look={{ ...look, ...EMPTY, stageWallpaper: id }} {colors} {cover} />{/snippet}
{#snippet clockTile(id: string)}<span class="near time"><ScreenSketch look={{ ...look, ...EMPTY, stageClock: true, stageClockStyle: id }} {colors} {cover} /></span>{/snippet}

{#if screens.length > 1}
  <div class="screens" role="group" aria-label="Your screens">
    {#each screens as s (s.m.name)}
      {@const name = nameOf(s.m)}
      <div class="screen" class:main={s.m.primary} class:here={s.own} class:off={!s.on}>
        <button
          class="pic"
          aria-pressed={s.own}
          disabled={!s.on}
          title={s.on ? undefined : "Turn it on to change its look"}
          onclick={() => s.own || invoke("stage_arrange", { screen: idOf(s.m) }).catch(() => {})}
        >
          <span class="shot"><ScreenSketch look={shown(s.l)} colors={palette(s.l)} {cover} line={np.track?.title || "Your lyrics"} dim={!s.on} /></span>
          <span class="nm">{name}</span>
        </button>
        <button
          class="sw"
          class:on={s.on}
          role="switch"
          aria-checked={s.on}
          aria-label={`Show the wallpaper on ${name}`}
          title={s.on && lastOn ? "At least one screen keeps the wallpaper" : s.on ? "Turn the wallpaper off on this screen" : "Show the wallpaper on this screen"}
          disabled={s.on && lastOn}
          onclick={() => flip(s)}
        >
          <i aria-hidden="true"></i><span>{s.on ? "On" : "Off"}</span>
        </button>
      </div>
    {/each}
  </div>
{/if}

<div class="tabs" role="tablist" aria-label="What to change">
  {#each TABS as t (t.id)}
    <button role="tab" aria-selected={tab === t.id} class:on={tab === t.id} onclick={() => (tab = t.id)}>{t.name}</button>
  {/each}
</div>

<div class="body">
  {#if tab === "lyrics"}
    <div class="toggles">
      {@render toggle("stageLyrics", "Show lyrics")}
      {#if look.stageLyrics !== false}{@render toggle("stageEmoji", "Emoji in the lyrics")}{/if}
    </div>
    <LookPicker list={LYRICS} cur={look.stageLyricsStyle} sec={sec("lyrics")} what="lyrics look" onpick={(id) => save({ stageLyricsStyle: id })} onsec={(v) => setSec("lyrics", v)} onroll={() => onroll("lyrics")} tile={lyricTile} />
  {:else if tab === "wall"}
    <div class="toggles">
      {#if look.stageWallpaper === "none"}
        <p class="note">Only the lyrics and the clock. Your own Windows wallpaper shows behind them after you press Done.</p>
      {:else}{@render toggle("stageMotion", "Moving background")}{/if}
      {#if beats.includes(look.stageWallpaper)}{@render toggle("stageBeat", "Pulse to the beat")}{/if}
    </div>
    <LookPicker list={[NO_WALL, ...WALLS]} cur={look.stageWallpaper} sec={sec("wallpaper")} what="background" onpick={(id) => save({ stageWallpaper: id })} onsec={(v) => setSec("wallpaper", v)} onroll={() => onroll("wallpaper")} tile={wallTile} />
  {:else if tab === "clock"}
    <div class="toggles">{@render toggle("stageClock", "Show the clock")}</div>
    <LookPicker list={CLOCKS} cur={look.stageClockStyle} sec={sec("clock")} what="clock" onpick={(id) => save({ stageClockStyle: id })} onsec={(v) => setSec("clock", v)} onroll={() => onroll("clock")} tile={clockTile} />
  {:else if tab === "glow"}
    {#if glow.now}
      <LookPicker list={GLOWS} cur={glow.now.effect} sec={sec("light")} what="light shape" onpick={(id) => glow.set("effect", id)} onsec={(v) => setSec("light", v)} onroll={() => onroll("light")} />
      {#if GLOW_NOTES[glow.now.effect]}<p class="note">{GLOW_NOTES[glow.now.effect]}</p>{/if}
      <h3>Particles</h3>
      <div class="chips" role="radiogroup" aria-label="Particles">
        {#each PARTICLES as p (p.id)}
          <button role="radio" aria-checked={glow.now.particles === p.id} class:on={glow.now.particles === p.id} onclick={() => glow.set("particles", p.id)}>{p.name}</button>
        {/each}
      </div>
      <p class="note">The light around your screens is the same on all of them.</p>
    {:else}
      <p class="note">The edge glow's look can't be read right now.</p>
    {/if}
    {#if glow.error}<p class="note">{glow.error}</p>{/if}
  {:else}
    <div class="chips" role="radiogroup" aria-label="Colours">
      <button role="radio" aria-checked={look.artworkColors} class:on={look.artworkColors} onclick={() => save({ artworkColors: true })}>From the album art</button>
      <button role="radio" aria-checked={!look.artworkColors} class:on={!look.artworkColors} onclick={() => save({ artworkColors: false })}>Your colours</button>
    </div>
    {#if !look.artworkColors}
      <div class="chips" role="radiogroup" aria-label="How many colours">
        {#each [1, 2, 3] as n (n)}
          <button role="radio" aria-checked={look.customColors.length === n} class:on={look.customColors.length === n} onclick={() => count(n)}>{n}</button>
        {/each}
      </div>
      <div class="wheels" style:--n={look.customColors.length}>
        {#each look.customColors as c, i (i)}
          <ColorWheel value={c} label={NAMES[i]} onchange={(hex: string) => setColor(i, hex)} />
        {/each}
      </div>
    {/if}
    <p class="note">{each ? "Only this screen uses these colours, in this place." : "These colours are used in all of Glowtune."}</p>
  {/if}
</div>

<div class="foot">
  <p class="note">{each ? "Only the wallpaper on this screen uses this. The scene behind your windows keeps its own." : "Only the wallpaper uses this. The scene behind your windows keeps its own."}</p>
  <button class="copy" onclick={oncopy} title="Takes the looks only. Where things sit and Shuffle stay as they are.">Copy the look from behind your windows</button>
</div>

<style>
  button {
    font: inherit;
    color: inherit;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid #fff;
    outline-offset: 2px;
  }
  .screens {
    display: flex;
    justify-content: center;
    align-items: flex-end;
    gap: 10px;
  }
  .screen {
    display: grid;
    justify-items: center;
    gap: 6px;
    width: 104px;
  }
  .screen.main {
    width: 132px;
  }
  .pic {
    display: grid;
    gap: 5px;
    width: 100%;
    padding: 0;
    border: 0;
    background: none;
    text-align: center;
    font-size: 12px;
    font-weight: 600;
  }
  .pic:disabled {
    cursor: default;
  }
  .sw {
    display: flex;
    align-items: center;
    gap: 5px;
    height: 20px;
    padding: 0 8px 0 5px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.65);
    font-size: 11px;
    font-weight: 600;
  }
  .sw i {
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: currentColor;
  }
  .sw.on {
    flex-direction: row-reverse;
    padding: 0 5px 0 8px;
    border-color: transparent;
    background: linear-gradient(135deg, var(--c1), var(--c2));
    color: #fff;
  }
  .sw:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }
  .screens .nm {
    opacity: 0.65;
  }
  .here .nm {
    opacity: 1;
  }
  .shot {
    display: block;
    aspect-ratio: 16 / 9;
    border-radius: 8px;
    overflow: hidden;
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.14);
  }
  .here .shot {
    box-shadow: 0 0 0 2px color-mix(in oklab, var(--c1) 75%, white);
  }
  /* A closer look at just the words, or just the clock. */
  .near {
    display: block;
    height: 100%;
  }
  .words {
    scale: 2.1;
    transform-origin: 64% 36%;
  }
  .time {
    scale: 2.6;
    transform-origin: 2% 3%;
  }
  .tabs {
    display: flex;
    justify-content: space-between;
    border-bottom: 1px solid rgba(255, 255, 255, 0.12);
  }
  .tabs button {
    padding: 6px 4px 9px;
    margin-bottom: -1px;
    border: 0;
    border-bottom: 2px solid transparent;
    background: none;
    font-size: 13px;
    font-weight: 600;
    opacity: 0.65;
  }
  .tabs button.on {
    opacity: 1;
    border-bottom-color: color-mix(in oklab, var(--c1) 75%, white);
  }
  /* Tabs change what's inside, not how tall the panel is. */
  .body {
    display: grid;
    align-content: start;
    gap: 14px;
    height: min(46vh, 430px);
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: rgba(255, 255, 255, 0.2) transparent;
    margin: -4px -10px -4px -4px;
    padding: 4px 10px 4px 4px;
  }
  h3 {
    margin: 4px 0 -6px;
    font-size: 13px;
    font-weight: 600;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chips button,
  .copy {
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: transparent;
    border-radius: 999px;
    padding: 5px 11px;
    font-size: 12.5px;
    font-weight: 600;
  }
  .chips button.on {
    background: linear-gradient(135deg, var(--c1), var(--c2));
    border-color: transparent;
  }
  .copy {
    justify-self: start;
  }
  .copy:hover {
    background: rgba(255, 255, 255, 0.08);
  }
  .wheels {
    display: grid;
    grid-template-columns: repeat(var(--n), minmax(0, 1fr));
    gap: 12px;
  }
  .toggles {
    display: grid;
  }
  .toggle {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    border: 0;
    background: transparent;
    padding: 6px 0;
    font-size: 13.5px;
    text-align: left;
  }
  .toggle i {
    position: relative;
    flex: none;
    width: 38px;
    height: 22px;
    border-radius: 11px;
    background: rgba(255, 255, 255, 0.16);
    transition: background 180ms ease;
  }
  .toggle i::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    transition: translate 180ms ease;
  }
  .toggle.on i {
    background: linear-gradient(135deg, var(--c1), var(--c2));
  }
  .toggle.on i::after {
    translate: 16px 0;
  }
  .foot {
    display: grid;
    gap: 10px;
  }
  .note {
    margin: 0;
    font-size: 12.5px;
    line-height: 17px;
    color: rgba(255, 255, 255, 0.6);
  }
  @media (prefers-reduced-motion: reduce) {
    .toggle i,
    .toggle i::after {
      transition: none;
    }
  }
</style>
