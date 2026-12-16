<script lang="ts">
  // The notch's quick menu: the tray menu's choices plus the notch's own.
  // Opened by right-clicking the notch or Glow, or with the ⋯ button.
  // Every choice runs in Rust (notch_action → the same code as the tray).
  import { invoke } from "@tauri-apps/api/core";

  type S = { lyricsOnDesktop: boolean; stageEnabled: boolean; stageLayer: string; notchShape: string; deskGlow: boolean };
  type Sleep = { endsAtMs: number | null; endOfSong: boolean };

  let {
    x,
    y,
    flip = false,
    onclose,
    el = $bindable(),
  }: { x: number; y: number; flip?: boolean; onclose: () => void; el?: HTMLDivElement } = $props();

  let s = $state<S | null>(null);
  let sleep = $state<Sleep | null>(null);
  let game = $state(false);

  $effect(() => {
    invoke<S>("get_settings").then((v) => (s = v)).catch(() => {});
    invoke<Sleep>("get_sleep_timer").then((v) => (sleep = v)).catch(() => {});
    invoke<boolean>("game_mode").then((v) => (game = v)).catch(() => {});
  });

  const scene = $derived(!s?.stageEnabled ? "off" : s.stageLayer === "wallpaper" ? "wallpaper" : "window");
  const sleepNote = $derived.by(() => {
    if (!sleep) return "";
    if (sleep.endOfSong) return "after this song";
    if (sleep.endsAtMs) return `${Math.max(1, Math.round((sleep.endsAtMs - Date.now()) / 60000))} min left`;
    return "";
  });

  function run(id: string) {
    onclose();
    invoke("notch_action", { id }).catch(() => {});
  }

  function keys(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
  }
</script>

<svelte:window onkeydown={keys} />

<div class="qmenu" class:flip role="menu" tabindex="-1" bind:this={el} style:left="{x}px" style:top="{y}px">
  <div class="head">
    <i class="orb"></i><b>Glowtune</b>
    <button class="gear" aria-label="Settings" title="Settings" onclick={() => run("settings")}>
      <svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></svg>
    </button>
  </div>

  <div class="tiles">
    <button class="tile" class:on={s?.lyricsOnDesktop} role="menuitemcheckbox" aria-checked={!!s?.lyricsOnDesktop} onclick={() => run("lyrics")}>
      <svg viewBox="0 0 24 24"><path d="M4 7h16M4 12h10M4 17h13" /></svg>Lyrics
    </button>
    <button class="tile" class:on={game} role="menuitemcheckbox" aria-checked={game} onclick={() => run("game-mode")}>
      <svg viewBox="0 0 24 24"><rect x="2.5" y="7" width="19" height="11" rx="4" /><path d="M7 12.5h4M9 10.5v4M15.5 11.5h.01M17.5 13.5h.01" /></svg>Game mode
    </button>
    <button class="tile" class:on={s?.deskGlow} role="menuitemcheckbox" aria-checked={!!s?.deskGlow} onclick={() => run("desk-glow")}>
      <svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="6" /><path d="M10 11v1M14 11v1M10.5 14.5c.9.7 2.1.7 3 0" /></svg>Glow out
    </button>
    <button class="tile" role="menuitem" onclick={() => run("notch-hide")}>
      <svg viewBox="0 0 24 24"><path d="M4 4h16v5a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3zM9 16h6M7 20h10" /></svg>Hide notch
    </button>
  </div>

  <div class="list">
    <button class="item" role="menuitem" onclick={() => run("show")}>
      <svg viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="14" rx="3" /><path d="M10 9.5v5l4.5-2.5z" /></svg>Show player
    </button>
    <div class="has-sub">
      <button class="item" role="menuitem" aria-haspopup="menu">
        <svg viewBox="0 0 24 24"><path d="M9 18V6l10-2v12" /><circle cx="6.5" cy="18" r="2.5" /><circle cx="16.5" cy="16" r="2.5" /></svg>Open service<span class="arr">›</span>
      </button>
      <div class="sub" role="menu">
        <button class="item" role="menuitem" onclick={() => run("service:spotify")}>Spotify</button>
        <button class="item" role="menuitem" onclick={() => run("service:apple-music")}>Apple Music</button>
        <button class="item" role="menuitem" onclick={() => run("service:youtube-music")}>YouTube Music</button>
        <button class="item" role="menuitem" onclick={() => run("service:soundcloud")}>SoundCloud</button>
      </div>
    </div>
    <div class="has-sub">
      <button class="item" role="menuitem" aria-haspopup="menu">
        <svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="12" rx="2" /><path d="M8 20h8M12 16v4" /></svg>Desktop scene<span class="arr">›</span>
      </button>
      <div class="sub" role="menu">
        {#each [["off", "Off"], ["window", "Behind your windows"], ["wallpaper", "As your wallpaper"]] as [id, name]}
          <button class="item" role="menuitemradio" aria-checked={scene === id} class:on={scene === id} onclick={() => run(`scene:${id}`)}>{name}</button>
        {/each}
      </div>
    </div>
    <button class="item" role="menuitem" onclick={() => run("move-lyrics")}>
      <svg viewBox="0 0 24 24"><path d="M5 9V5h4M19 15v4h-4M5 5l5 5M19 19l-5-5" /></svg>Move desktop lyrics
    </button>
    <div class="has-sub">
      <button class="item" role="menuitem" aria-haspopup="menu">
        <svg viewBox="0 0 24 24"><path d="M20 14A8 8 0 1 1 10 4a6.5 6.5 0 0 0 10 10z" /></svg>Sleep timer {#if sleepNote}<small>· {sleepNote}</small>{/if}<span class="arr">›</span>
      </button>
      <div class="sub" role="menu">
        {#each [["off", "Off"], ["15", "15 minutes"], ["30", "30 minutes"], ["45", "45 minutes"], ["60", "1 hour"], ["0", "After this song"]] as [id, name]}
          <button class="item" role="menuitem" class:on={id === "off" && sleep !== null && !sleepNote} onclick={() => run(`sleep:${id}`)}>{name}</button>
        {/each}
      </div>
    </div>
    <div class="has-sub">
      <button class="item" role="menuitem" aria-haspopup="menu">
        <svg viewBox="0 0 24 24"><path d="M3 5h18v3a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3z" /></svg>Notch shape<span class="arr">›</span>
      </button>
      <div class="sub" role="menu">
        {#each [["notch", "Notch"], ["island", "Island"]] as [id, name]}
          <button class="item" role="menuitemradio" aria-checked={s?.notchShape === id} class:on={s?.notchShape === id} onclick={() => run(`notch-shape:${id}`)}>{name}</button>
        {/each}
      </div>
    </div>
    <button class="item" role="menuitem" onclick={() => run("notch-hide")}>
      <svg viewBox="0 0 24 24"><path d="M3 12s3.5-6 9-6 9 6 9 6-3.5 6-9 6-9-6-9-6z" /><path d="M4 4l16 16" /></svg>Hide the notch<kbd>Ctrl+Alt+I</kbd>
    </button>
  </div>

  <div class="foot">
    <button class="item" role="menuitem" onclick={() => run("settings")}>
      <svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3" /><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1" /></svg>Settings
    </button>
    <button class="item quit" role="menuitem" onclick={() => run("quit")}>
      <svg viewBox="0 0 24 24"><path d="M12 3v8M6.3 6.8a8 8 0 1 0 11.4 0" /></svg>Quit
    </button>
  </div>
</div>

<style>
  .qmenu {
    position: absolute;
    z-index: 20;
    width: 252px;
    padding: 8px;
    border-radius: 18px;
    background: linear-gradient(180deg, rgba(34, 30, 46, 0.99), rgba(20, 18, 28, 0.99));
    box-shadow:
      0 24px 60px rgba(0, 0, 0, 0.55),
      0 0 0 1px rgba(255, 255, 255, 0.09),
      inset 0 1px 0 rgba(255, 255, 255, 0.07);
    font-size: 13px;
    outline: none;
  }
  /* A soft glow of the song's colours from the top left. */
  .qmenu::before {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: inherit;
    pointer-events: none;
    background: radial-gradient(90% 60% at 20% 0%, color-mix(in oklab, var(--c1) 22%, transparent), transparent 70%);
  }
  .qmenu > * {
    position: relative;
  }
  button {
    all: unset;
    box-sizing: border-box;
    cursor: default;
  }
  button:focus-visible {
    outline: 2px solid color-mix(in oklab, var(--c1) 70%, white);
    outline-offset: -2px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 4px 4px 9px 6px;
  }
  .orb {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: radial-gradient(circle at 35% 30%, var(--c3), var(--c1) 58%, var(--c2));
    box-shadow: 0 0 14px color-mix(in oklab, var(--c1) 70%, transparent);
  }
  .head b {
    font: 600 14px "Segoe UI Variable Display", "Segoe UI", sans-serif;
  }
  .gear {
    margin-left: auto;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    display: grid;
    place-items: center;
    color: var(--mute);
  }
  .gear:hover {
    background: rgba(255, 255, 255, 0.09);
    color: var(--ink);
  }
  .gear svg {
    width: 17px;
    height: 17px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 6px;
  }
  .tile {
    height: 58px;
    border-radius: 12px;
    display: grid;
    place-items: center;
    align-content: center;
    gap: 4px;
    background: rgba(255, 255, 255, 0.06);
    color: var(--mute);
    font-size: 10.5px;
    text-align: center;
    padding: 0 2px;
    transition:
      background 0.15s,
      color 0.15s,
      transform 0.1s;
  }
  .tile svg {
    width: 19px;
    height: 19px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .tile:hover {
    background: rgba(255, 255, 255, 0.11);
    color: var(--ink);
  }
  .tile:active {
    transform: scale(0.96);
  }
  .tile.on {
    color: #15101c;
    background: linear-gradient(135deg, var(--c3), var(--c1));
    box-shadow: 0 6px 16px color-mix(in oklab, var(--c1) 35%, transparent);
  }
  .list {
    margin-top: 8px;
    display: grid;
    gap: 1px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 32px;
    padding: 0 10px 0 8px;
    border-radius: 9px;
    position: relative;
    white-space: nowrap;
    color: var(--ink);
  }
  .item svg {
    width: 16px;
    height: 16px;
    flex: none;
    fill: none;
    stroke: var(--mute);
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .item:hover,
  .has-sub:hover > .item {
    background: rgba(255, 255, 255, 0.09);
  }
  .item:hover svg,
  .has-sub:hover > .item svg {
    stroke: var(--ink);
  }
  .arr {
    margin-left: auto;
    color: var(--mute);
    font-size: 15px;
    line-height: 1;
  }
  small {
    color: var(--mute);
    font-size: 11.5px;
  }
  kbd {
    margin-left: auto;
    font: 10.5px "Segoe UI", sans-serif;
    color: var(--mute);
    padding: 2px 6px;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.08);
  }
  .has-sub {
    position: relative;
  }
  .sub {
    display: none;
    position: absolute;
    left: calc(100% + 4px);
    top: -8px;
    width: 200px;
    padding: 6px;
    border-radius: 14px;
    background: linear-gradient(180deg, rgba(34, 30, 46, 0.99), rgba(20, 18, 28, 0.99));
    box-shadow:
      0 18px 50px rgba(0, 0, 0, 0.55),
      0 0 0 1px rgba(255, 255, 255, 0.09);
  }
  .has-sub:hover > .sub,
  .has-sub:focus-within > .sub {
    display: block;
  }
  .flip .sub {
    left: auto;
    right: calc(100% + 4px);
  }
  .sub .item {
    padding-left: 12px;
  }
  .sub .item.on::after {
    content: "";
    margin-left: auto;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: linear-gradient(135deg, var(--c3), var(--c1));
    box-shadow: 0 0 8px var(--c1);
  }
  .foot {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
  }
  .foot .item {
    justify-content: center;
    height: 34px;
    background: rgba(255, 255, 255, 0.06);
  }
  .foot .item:hover {
    background: rgba(255, 255, 255, 0.12);
  }
  .foot .quit:hover {
    background: rgba(255, 90, 100, 0.2);
    color: #ffb3b8;
  }
  .foot .quit:hover svg {
    stroke: #ffb3b8;
  }
  @media (prefers-reduced-motion: reduce) {
    .tile {
      transition-duration: 0.01s;
    }
  }
</style>
