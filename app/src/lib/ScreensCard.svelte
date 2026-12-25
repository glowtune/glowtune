<script lang="ts">
  // Settings → Desktop scene → Your screens: your screens drawn the way
  // Windows has them arranged, each with a small sketch of its scene. Same on
  // every screen (the shared look), or each screen its own (screens.ts):
  // click a screen, pick its background, lyrics, clock, album, dock, colours
  // and what shows. Looks change through their own commands (screens.rs).
  // It shows and edits the place the scene is in (behind your windows, or as
  // your wallpaper); the other place keeps its own looks.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { np } from "$lib/nowPlaying.svelte";
  import ScreenSketch from "$lib/ScreenSketch.svelte";
  import { LYRICS, CLOCKS, WALLS, NO_WALL, ARTS, DOCKS, type Choice } from "$lib/sceneLooks";
  import LookPicker from "$lib/LookPicker.svelte";
  import {
    lookFromSettings, looksIn, NO_SHUFFLE, setScreenLook, setWallLook, splitPatch, wallLook, withLook,
    type ScreenLook, type ShuffleKey, type Shuffles,
  } from "$lib/screens";

  type Monitor = { name: string; primary: boolean; width: number; height: number; x: number; y: number; look: string | null };
  type Settings = Record<string, unknown> & {
    stageEachScreen: boolean;
    screenLooks: ScreenLook[];
    stageMonitor: string;
    stageLayer: string;
    shuffle?: Shuffles;
    glowEnabled: boolean;
  };
  let {
    s,
    disabled = false,
    patch,
    replace,
    glowOn,
    toggleGlow,
  }: {
    s: Settings;
    disabled?: boolean;
    /** Same on every screen: change the shared look (the page saves it). */
    patch: (p: Record<string, unknown>) => void;
    /** A command answered with the new settings. */
    replace: (s: Settings) => void;
    glowOn: (name: string) => boolean;
    toggleGlow: (name: string) => void;
  } = $props();

  let monitors = $state<Monitor[]>([]);
  let selName = $state("");
  let error = $state("");
  let mapW = $state(0);
  const each = $derived(s.stageEachScreen);
  const wall = $derived(s.stageLayer === "wallpaper");

  function loadMonitors() {
    invoke<Monitor[]>("list_monitors")
      .then((m) => {
        monitors = m;
        if (!m.some((x) => x.name === selName)) selName = (m.find((x) => x.primary) ?? m[0])?.name ?? "";
      })
      .catch(() => {});
  }
  onMount(loadMonitors);
  // Each place has its own looks, so a screen's look can have another id there.
  let place: string | undefined;
  $effect(() => {
    if (place !== undefined && place !== s.stageLayer) loadMonitors();
    place = s.stageLayer;
  });

  const sel = $derived(monitors.find((m) => m.name === selName) ?? monitors[0]);
  /** Windows' own number for the screen (\\.\DISPLAY2 → 2). */
  function numberOf(m: Monitor, i: number): number {
    const n = Number(/(\d+)\s*$/.exec(m.name)?.[1]);
    return Number.isFinite(n) && n > 0 ? n : i + 1;
  }
  function nameOf(m: Monitor, i: number): string {
    return m.primary ? "Main screen" : `Screen ${numberOf(m, i)}`;
  }
  /** The look this screen shows: its own (each screen its own), else the shared one. */
  function lookOf(m: Monitor | undefined): ScreenLook {
    const shared = wall ? { ...wallLook(s), screen: m?.name ?? "" } : lookFromSettings(s, m?.name ?? "");
    if (!each || !m) return shared;
    return looksIn(s, wall).find((l) => l.screen === (m.look ?? m.name)) ?? shared;
  }
  /** Same on every screen: whether the scene is on this screen at all. */
  function showsScene(m: Monitor): boolean {
    if (each) return !lookOf(m).off;
    return s.stageMonitor === "*" || s.stageMonitor === m.name || (!s.stageMonitor && m.primary);
  }
  /** The On/Off switch under each screen in the map. */
  function toggleScene(m: Monitor) {
    const on = showsScene(m);
    if (each) {
      void change({ off: on }, m);
      return;
    }
    // Same on every screen: the setting names one screen, or all of them.
    const shown = monitors.filter(showsScene);
    if (on && shown.length <= 1) return; // one screen always shows it
    const next = on ? shown.filter((x) => x !== m) : [...shown, m];
    patch({ stageMonitor: next.length === monitors.length ? "*" : next.length === 1 ? next[0].name : m.name });
  }
  /** Whether turning this screen off is allowed (same on every screen keeps at least one on). */
  function lastOn(m: Monitor): boolean {
    return !each && showsScene(m) && monitors.filter(showsScene).length <= 1;
  }
  function colorsOf(l: ScreenLook): string[] {
    return l.artworkColors || !l.customColors.length ? np.albumPalette : l.customColors;
  }
  const look = $derived(lookOf(sel));

  // The map: every screen scaled into the box, the way Windows arranges them
  // (a little apart, like real screens).
  const GAP = 4;
  const box = $derived.by(() => {
    if (!monitors.length) return null;
    const x0 = Math.min(...monitors.map((m) => m.x));
    const y0 = Math.min(...monitors.map((m) => m.y));
    const x1 = Math.max(...monitors.map((m) => m.x + m.width));
    const y1 = Math.max(...monitors.map((m) => m.y + m.height));
    const k = Math.min((Math.max(mapW, 200) - 48) / (x1 - x0), 170 / (y1 - y0));
    const pad = (Math.max(mapW, 200) - (x1 - x0) * k) / 2;
    return { x0, y0, k, pad, h: (y1 - y0) * k + 52 };
  });

  async function run<T>(p: Promise<T>): Promise<T | undefined> {
    try {
      const v = await p;
      error = "";
      return v;
    } catch (e) {
      error = String(e);
    }
  }

  /** A pick for the selected screen (or, same on every screen, the place's one look). */
  async function change(p: Partial<ScreenLook>, target: Monitor | undefined = sel) {
    if (!each) {
      if (!wall) {
        patch(p);
        return;
      }
      // The colours are the app's; the rest is the wallpaper's own.
      const { artworkColors, customColors, ...own } = p;
      if (artworkColors !== undefined) patch({ artworkColors });
      if (customColors !== undefined) patch({ customColors });
      if (!Object.keys(own).length) return;
      const next = { ...wallLook(s), ...own };
      replace({ ...s, wallLook: next });
      const v = await run(setWallLook<Settings>(next));
      if (v) replace(v);
      return;
    }
    const m = target;
    if (!m) return;
    const base = lookOf(m);
    const next: ScreenLook = { ...base, ...p, screen: m.look ?? m.name, rect: base.rect ?? [m.x, m.y, m.width, m.height] };
    // Show it at once; the answer confirms it.
    const list = [...looksIn(s, wall).filter((l) => l.screen !== next.screen), next];
    replace(wall ? { ...s, wallLooks: list } : { ...s, screenLooks: list });
    const v = await run(setScreenLook<Settings>(next, wall));
    if (v) replace(v);
    if (!m.look) loadMonitors();
  }

  // Shuffle: every screen's own, in each place. (The light's is shared; the
  // scene's menu has it.)
  const shuffles = $derived({ ...NO_SHUFFLE, ...withLook(s, look).shuffle } as Shuffles);
  function setSec(k: ShuffleKey, v: Shuffles[ShuffleKey]) {
    const all = { ...shuffles, [k]: v };
    change(each || wall ? splitPatch({ shuffle: all }, s.shuffle)[0] : { shuffle: all });
  }
  const roll = (k: ShuffleKey) =>
    run(invoke("shuffle_roll", { section: k, wallpaper: wall, screen: each ? (sel?.look ?? sel?.name ?? null) : null }));

  async function setEach(on: boolean) {
    if (on === each) return;
    const v = await run(invoke<Settings>("set_each_screen", { on, from: on ? null : (sel?.look ?? null) }));
    if (v) replace(v);
    loadMonitors();
  }
  async function everywhere() {
    if (!sel) return;
    if (!sel.look) await change({});
    const v = await run(invoke<Settings>("screen_look_everywhere", { screen: sel.look ?? sel.name, wallpaper: wall }));
    if (v) replace(v);
  }
  function moveThings() {
    run(invoke("stage_arrange", { screen: each ? (sel?.look ?? sel?.name ?? null) : null }));
  }

  // Your own colours: 1 to 3.
  const MORE = ["#ffb13d", "#3dffa8", "#a63dff"];
  function setColor(i: number, hex: string) {
    const c = [...look.customColors];
    c[i] = hex;
    change({ customColors: c });
  }
  function colorCount(n: number) {
    const c = [...look.customColors];
    while (c.length < n) c.push(MORE[c.length % MORE.length]);
    change({ customColors: c.slice(0, n) });
  }

  type StyleKey = "stageWallpaper" | "stageLyricsStyle" | "stageClockStyle" | "stageArtStyle" | "stageDockStyle";
  const ALL_GROUPS: { key: StyleKey; shuffle: ShuffleKey; name: string; list: Choice[] }[] = [
    { key: "stageWallpaper", shuffle: "wallpaper", name: "Background", list: WALLS },
    { key: "stageLyricsStyle", shuffle: "lyrics", name: "Lyrics", list: LYRICS },
    { key: "stageClockStyle", shuffle: "clock", name: "Clock", list: CLOCKS },
    { key: "stageArtStyle", shuffle: "art", name: "Album", list: ARTS },
    { key: "stageDockStyle", shuffle: "dock", name: "Dock", list: DOCKS },
  ];
  // The wallpaper has no album card or dock, and can do without a background.
  const GROUPS = $derived(
    wall ? ALL_GROUPS.slice(0, 3).map((g) => (g.key === "stageWallpaper" ? { ...g, list: [NO_WALL, ...WALLS] } : g)) : ALL_GROUPS,
  );
  /** Backgrounds that move with the kick (their "Pulse to the beat"). */
  const BEAT_WALLS = ["water", "frost", "mosaic", "halftone", "dots", "living", "aurora", "ascii"];
  type ShowKey = "stageClock" | "stageLyrics" | "stageCard" | "stageDock" | "stageMotion" | "stageEmoji" | "stageBeat";
  // (Same on every screen, the Show card below has the emoji and the beat.)
  const SHOWS = $derived(
    (
      [
        { key: "stageClock", name: "Clock" },
        { key: "stageLyrics", name: "Lyrics" },
        { key: "stageEmoji", name: "Emoji in lyrics", only: true },
        { key: "stageCard", name: "Album", only: true },
        { key: "stageDock", name: "Dock" },
        { key: "stageMotion", name: "Moving background" },
        { key: "stageBeat", name: "Pulse to the beat", only: true },
      ] as { key: ShowKey; name: string; only?: boolean }[]
    ).filter(
      (o) =>
        (each || wall || !o.only) &&
        !(wall && (o.key === "stageCard" || o.key === "stageDock")) &&
        !(wall && o.key === "stageMotion" && look.stageWallpaper === "none") &&
        (o.key !== "stageEmoji" || look.stageLyrics) &&
        (o.key !== "stageBeat" || BEAT_WALLS.includes(look.stageWallpaper)),
    ),
  );
  const drawn = (l: ScreenLook): ScreenLook => (wall ? { ...l, stageCard: false, stageDock: false } : l);
  const cover = $derived(np.track?.artUrl ?? null);
  const line = $derived(np.track?.title || "Your lyrics show here");
  const selIndex = $derived(sel ? monitors.indexOf(sel) : 0);
</script>

<fieldset class="card" {disabled}>
  <div class="row top">
    <div>
      <h3>Your screens</h3>
      <p class="hint">
        {wall ? "As your wallpaper." : "Behind your windows."}
        {each
          ? "Each screen has its own scene. Click one to change it; it keeps its look until you change it again."
          : "Every screen shows the same look. Pick Each screen its own to give each one a different scene."}
        {wall ? "The scene behind your windows keeps its own looks and shuffle." : "The wallpaper keeps its own looks and shuffle."}
      </p>
    </div>
    <div class="seg" role="radiogroup" aria-label="Look on your screens">
      <button role="radio" aria-checked={!each} class:on={!each} onclick={() => setEach(false)}>Same on every screen</button>
      <button role="radio" aria-checked={each} class:on={each} onclick={() => setEach(true)}>Each screen its own</button>
    </div>
  </div>

  {#if box}
    <div class="map" bind:clientWidth={mapW} style:height={`${box.h}px`}>
      {#each monitors as m, i (m.name)}
        {@const l = drawn(lookOf(m))}
        {@const c = colorsOf(l)}
        <button
          class="mon"
          class:sel={each && m === sel}
          class:glow={s.glowEnabled && glowOn(m.name)}
          style:left={`${box.pad + (m.x - box.x0) * box.k + GAP}px`}
          style:top={`${16 + (m.y - box.y0) * box.k + GAP}px`}
          style:width={`${m.width * box.k - 2 * GAP}px`}
          style:height={`${m.height * box.k - 2 * GAP}px`}
          style:--ga={c[0]}
          style:--gb={c[1] ?? c[0]}
          aria-pressed={m === sel}
          aria-label={`${nameOf(m, i)}, ${m.width}×${m.height}`}
          onclick={() => (selName = m.name)}
        >
          <span class="edge"></span>
          <span class="bezel"><ScreenSketch look={l} colors={c} {cover} {line} dim={!showsScene(m)} /></span>
          <span class="num">{numberOf(m, i)}</span>
          <span class="tag">{nameOf(m, i)}</span>
        </button>
        <button
          class="sw"
          class:on={showsScene(m)}
          role="switch"
          aria-checked={showsScene(m)}
          aria-label={`Show the scene on ${nameOf(m, i)}`}
          title={lastOn(m) ? "At least one screen shows the scene" : showsScene(m) ? "Turn the scene off on this screen" : "Show the scene on this screen"}
          disabled={lastOn(m)}
          style:left={`${box.pad + (m.x - box.x0) * box.k + m.width * box.k - GAP - 50}px`}
          style:top={`${16 + (m.y - box.y0) * box.k + m.height * box.k - GAP + 3}px`}
          onclick={() => toggleScene(m)}
        >
          <i></i><span>{showsScene(m) ? "On" : "Off"}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if sel}
    <div class="panel">
      <div class="picks">
        {#if each}
          <div class="row who-row">
            <div class="who">
              <h4>{numberOf(sel, selIndex)} · {nameOf(sel, selIndex)}</h4>
              <span class="hint small">{sel.width}×{sel.height}</span>
            </div>
            <label class="check">
              <input type="checkbox" checked={!look.off} onchange={(e) => change({ off: !e.currentTarget.checked })} />
              <span>Show the scene on this screen</span>
            </label>
          </div>
        {/if}
        {#each GROUPS as g (g.key)}
          <div class="pick">
            <span class="label">{g.name}</span>
            <LookPicker list={g.list} cur={look[g.key]} sec={shuffles[g.shuffle]} what={g.name.toLowerCase()} onpick={(id) => change({ [g.key]: id })} onsec={(v) => setSec(g.shuffle, v)} onroll={() => roll(g.shuffle)} />
          </div>
        {/each}
        <div class="pick">
          <span class="label">Colours</span>
          <div class="chips colors" role="radiogroup" aria-label="Colours">
            <button role="radio" aria-checked={look.artworkColors} class:on={look.artworkColors} onclick={() => change({ artworkColors: true })}>From the album art</button>
            <button role="radio" aria-checked={!look.artworkColors} class:on={!look.artworkColors} onclick={() => change({ artworkColors: false })}>Your colours</button>
            {#if !look.artworkColors}
              {#each look.customColors as c, i (i)}
                <input type="color" value={c} aria-label={`Colour ${i + 1}`} onchange={(e) => setColor(i, e.currentTarget.value)} />
              {/each}
              {#if look.customColors.length < 3}
                <button class="small" aria-label="Add a colour" onclick={() => colorCount(look.customColors.length + 1)}>+</button>
              {/if}
              {#if look.customColors.length > 1}
                <button class="small" aria-label="Remove a colour" onclick={() => colorCount(look.customColors.length - 1)}>−</button>
              {/if}
            {/if}
          </div>
        </div>
        <div class="pick">
          <span class="label">Show</span>
          <div class="toggles">
            {#each SHOWS as o (o.key)}
              <label class="check">
                <input type="checkbox" checked={look[o.key] !== false} onchange={(e) => change({ [o.key]: e.currentTarget.checked })} />
                <span>{o.name}</span>
              </label>
            {/each}
          </div>
        </div>
        <div class="pick">
          <span class="label">Edge glow</span>
          <label class="check">
            <input type="checkbox" checked={glowOn(sel.name)} disabled={!s.glowEnabled} onchange={() => toggleGlow(sel.name)} />
            <span>{each ? "Glow around this screen, in its colours" : "Glow around this screen"}</span>
          </label>
        </div>
      </div>

      <div class="big">
        <div class="frame">
          <ScreenSketch look={drawn(look)} colors={colorsOf(look)} {cover} {line} dim={!showsScene(sel)} />
        </div>
        <p class="hint small">{each ? nameOf(sel, selIndex) : "Every screen"}{showsScene(sel) ? "" : " (scene off here)"}</p>
        <div class="actions">
          <button class="open" onclick={moveThings} disabled={!showsScene(sel)}>{each ? "Move things on this screen" : "Move things"}</button>
          {#if each}<button class="open" onclick={everywhere}>Use this look on every screen</button>{/if}
        </div>
      </div>
    </div>
  {/if}
  {#if each}
    <p class="hint small">Your saved looks (Ctrl+Alt+1 to 9) keep every screen's look, so one key changes them all at once. A sketch: the screen itself shows the real thing.</p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</fieldset>

<style>
  /* The settings page's card, row and text styles (they're scoped to it). */
  .card {
    margin: 0;
    padding: 16px 18px;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    background: rgba(255, 255, 255, 0.04);
    display: grid;
    gap: 12px;
    min-width: 0;
    transition: opacity 200ms ease;
  }
  .card:disabled {
    opacity: 0.4;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
  }
  .top {
    align-items: flex-start;
  }
  h3 {
    margin: 0;
    font-size: 14.5px;
    font-weight: 620;
  }
  h4 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 17px;
    font-weight: 700;
    font-stretch: 92%;
  }
  .hint {
    margin: 3px 0 0;
    font-size: 13px;
    line-height: 18px;
    color: var(--ink-soft);
  }
  .hint.small {
    margin: 0;
    font-size: 12px;
  }
  .error {
    margin: 0;
    font-size: 13px;
    color: #ff9a9a;
  }
  button {
    font: inherit;
    color: inherit;
  }
  button:focus-visible,
  input:focus-visible {
    outline: 2px solid color-mix(in oklab, var(--c1) 80%, #fff);
    outline-offset: 2px;
  }
  .open {
    flex: none;
    height: 30px;
    padding: 0 14px;
    border: 1px solid var(--hairline);
    border-radius: calc(var(--radius) * 0.65);
    background: rgba(255, 255, 255, 0.06);
    font-size: 13px;
    cursor: pointer;
  }
  .open:hover:not(:disabled) {
    background: color-mix(in oklab, var(--c1) 25%, rgba(255, 255, 255, 0.06));
  }
  .open:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    cursor: pointer;
  }
  .check input {
    width: 15px;
    height: 15px;
    margin: 0;
    accent-color: var(--c1);
  }

  /* Same / each */
  .seg {
    flex: none;
    display: inline-flex;
    padding: 3px;
    border-radius: 10px;
    background: rgba(0, 0, 0, 0.28);
    border: 1px solid var(--hairline);
  }
  .seg button {
    height: 28px;
    padding: 0 12px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    white-space: nowrap;
    font-size: 12.5px;
    color: var(--ink-soft);
    cursor: pointer;
  }
  .seg button.on {
    background: color-mix(in oklab, var(--c1) 30%, rgba(255, 255, 255, 0.08));
    color: var(--ink);
  }

  /* The map */
  .map {
    position: relative;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.3);
    border: 1px solid var(--hairline);
    overflow: hidden;
  }
  .mon {
    position: absolute;
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
    transition: transform 180ms ease;
  }
  .mon:hover {
    transform: translateY(-2px);
  }
  .bezel {
    position: absolute;
    inset: 0;
    display: block;
    padding: 3px;
    border-radius: 6px;
    background: #050407;
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.12);
    transition: box-shadow 160ms ease;
  }
  .mon.sel .bezel {
    box-shadow: 0 0 0 2px var(--c1), 0 0 24px color-mix(in oklab, var(--c1) 45%, transparent);
  }
  /* The On/Off switch under a screen: turn the scene on or off without picking the screen first. */
  .sw {
    position: absolute;
    z-index: 3;
    width: 50px;
    height: 19px;
    padding: 0 7px 0 4px;
    display: flex;
    align-items: center;
    gap: 5px;
    border-radius: 999px;
    border: 1px solid var(--hairline);
    background: rgba(255, 255, 255, 0.08);
    color: var(--ink-faint);
    font-size: 10.5px;
    font-weight: 650;
    cursor: pointer;
    transition: background 160ms ease, color 160ms ease;
  }
  .sw i {
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: currentColor;
    transition: translate 160ms ease;
  }
  .sw.on {
    background: color-mix(in oklab, var(--accent, #6f93d4) 55%, transparent);
    color: #fff;
  }
  .sw.on i {
    translate: 0 0;
    order: 2;
  }
  .sw.on span {
    order: 1;
    margin-left: 2px;
  }
  .sw:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }
  .tag {
    position: absolute;
    left: 50%;
    bottom: -21px;
    translate: -50% 0;
    white-space: nowrap;
    font-size: 11.5px;
    color: var(--ink-faint);
  }
  .mon.sel .tag {
    color: var(--ink);
  }
  .num {
    position: absolute;
    top: 7px;
    right: 7px;
    z-index: 2;
    width: 20px;
    height: 20px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    font-size: 11px;
    font-weight: 650;
    background: rgba(0, 0, 0, 0.55);
    color: #fff;
  }
  .mon.sel .num {
    background: var(--c1);
  }
  /* The edge glow around a screen, in its colours. */
  .edge {
    position: absolute;
    inset: -5px;
    border-radius: 9px;
    pointer-events: none;
    opacity: 0;
    box-shadow: 0 0 10px 2px var(--ga), inset 0 0 0 1px var(--gb);
    transition: opacity 200ms ease;
  }
  .mon.glow .edge {
    opacity: 0.9;
  }

  /* The selected screen's look */
  .panel {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(220px, 320px);
    gap: 18px;
    align-items: start;
    padding-top: 8px;
  }
  .picks {
    display: grid;
    gap: 12px;
    min-width: 0;
  }
  .who {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .pick {
    display: grid;
    grid-template-columns: 86px minmax(0, 1fr);
    gap: 10px;
    align-items: start;
  }
  .label {
    padding-top: 6px;
    font-size: 13px;
    color: var(--ink-soft);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chips button {
    border: 1px solid var(--hairline);
    background: transparent;
    border-radius: 999px;
    padding: 6px 13px;
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .chips button.on {
    background: linear-gradient(135deg, var(--c1), var(--c2));
    border-color: transparent;
  }
  .chips button.small {
    width: 30px;
    padding: 6px 0;
  }
  .colors {
    align-items: center;
  }
  .colors input[type="color"] {
    width: 30px;
    height: 30px;
    padding: 0;
    border: 1px solid var(--hairline);
    border-radius: 50%;
    background: none;
    cursor: pointer;
  }
  .colors input[type="color"]::-webkit-color-swatch-wrapper {
    padding: 2px;
  }
  .colors input[type="color"]::-webkit-color-swatch {
    border: 0;
    border-radius: 50%;
  }
  .toggles {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 16px;
    padding-top: 5px;
  }
  .big {
    position: sticky;
    top: 0;
    display: grid;
    gap: 8px;
  }
  .frame {
    aspect-ratio: 16 / 9;
    padding: 4px;
    border-radius: 10px;
    background: #050407;
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.12), 0 14px 40px rgba(0, 0, 0, 0.45);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  @media (max-width: 860px) {
    .panel {
      grid-template-columns: minmax(0, 1fr);
    }
    .big {
      position: static;
      order: -1;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .mon,
    .edge,
    .bezel {
      transition: none;
    }
  }
</style>
