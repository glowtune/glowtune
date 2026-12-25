<script lang="ts">
  // Desktop scene: a live wallpaper behind every window, lit by the song.
  //
  //   wall   album art washed across the screen + two drifting color fields
  //   clock  huge outlined time in the album's colors
  //   now    tilted art card + big lyrics (or the title when there are none)
  //   recent recently played (click = find it again in a service)
  //   dock   now playing, controls, search everywhere, quick settings
  //
  // Cost control: everything that moves is a compositor transform stepped at
  // ~12 fps, and all animation freezes while paused or buried under windows.
  import { flushSync, onMount, untrack } from "svelte";
  import { fade, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { np, formatTime } from "$lib/nowPlaying.svelte";
  import { LyricsFollower } from "$lib/lyrics.svelte";
  import StageLyrics from "$lib/StageLyrics.svelte";
  import SilkWall, { type Hole } from "$lib/SilkWall.svelte";
  import ArtWall, { type Look } from "$lib/ArtWall.svelte";
  import DotWall from "$lib/DotWall.svelte";
  import LivingWall from "$lib/LivingWall.svelte";
  import AuroraWall from "$lib/AuroraWall.svelte";
  import LightWall from "$lib/LightWall.svelte";
  import AsciiWall from "$lib/AsciiWall.svelte";
  import ClockLook, { clockBox } from "$lib/ClockLook.svelte";
  import ArtLook from "$lib/ArtLook.svelte";
  import FittedCover from "$lib/FittedCover.svelte";
  import SceneMenu, { type SceneSettings } from "$lib/SceneMenu.svelte";
  import PlayerControls from "$lib/PlayerControls.svelte";
  import MusicBrowser from "$lib/MusicBrowser.svelte";
  import UpNext from "$lib/UpNext.svelte";
  import { saveLyricCard } from "$lib/lyricCard";
  import { movable } from "$lib/movable";
  import WallpaperPanel from "$lib/WallpaperPanel.svelte";
  import {
    LOOK_FIELDS, lookFromSettings, looksIn, setScreenLook, setWallLook, splitPatch, wallLook, withLook,
    type ScreenLook, type ShuffleKey, type Shuffles,
  } from "$lib/screens";

  type LyricsStyle = "flow" | "bold" | "karaoke" | "outline" | "sticker" | "stars" | "depth" | "rain" | "orbit";
  type Settings = SceneSettings & { stageEnabled: boolean; stageLyricsStyle: LyricsStyle };
  type HistoryItem = { title: string; artist: string; source: string; artUrl: string | null };
  type ServiceId = "spotify" | "apple-music" | "youtube-music" | "soundcloud";

  const SERVICES: { id: ServiceId; name: string }[] = [
    { id: "spotify", name: "Spotify" },
    { id: "apple-music", name: "Apple Music" },
    { id: "youtube-music", name: "YouTube Music" },
    { id: "soundcloud", name: "SoundCloud" },
  ];

  const primary = new URLSearchParams(location.search).get("primary") !== "0";
  // As your wallpaper (stage.rs): under the desktop icons, nothing clickable.
  // Only the background, clock and lyrics show; the rest is hidden in place
  // (not removed), so the lyrics and clock start from their usual spots. The
  // wallpaper keeps its own layout (LAYOUT_KEY), apart from the app's.
  // "Move lyrics and clock" in Settings lifts the scene out with the layout
  // editor on; Done puts it back.
  const asWallpaper = new URLSearchParams(location.search).get("wallpaper") === "1";
  // Each screen its own (stage.rs `?screen=`): this screen's look (screens.ts)
  // on top of the settings, its own layout, and the dock, menu and layout
  // editor on every screen, not only the main one.
  const screenId = new URLSearchParams(location.search).get("screen");
  const each = screenId !== null;
  const main = primary || each;
  let arranging = $state(false);
  // Where the layout is kept: the app and the wallpaper each have their own.
  const LAYOUT_BASE = asWallpaper ? "glowtune.layout.wallpaper" : "glowtune.layout";
  const LAYOUT_KEY = each ? `${LAYOUT_BASE}@${screenId}` : LAYOUT_BASE;
  // The lyrics view's own blocks, per screen like the scene's.
  // (v2: also the shift from resizing by a left or top edge; v1 held drags.)
  const CINE_KEY = each ? `glowtune.cinemaBlocks2@${screenId}` : "glowtune.cinemaBlocks2";
  // The lyrics view on/off and its side and size, per screen like its blocks.
  const CINEMA_KEY = each ? `glowtune.cinema@${screenId}` : "glowtune.cinema";
  const CINE_SIDE_KEY = each ? `glowtune.cinemaLayout@${screenId}` : "glowtune.cinemaLayout";
  // Where the scene menu was dragged to, per screen (screens differ in size).
  const MENU_NAME = each ? `scene@${screenId}` : "scene";
  const lyr = new LyricsFollower();
  let settings = $state<Settings | null>(null);
  // Whose look this page draws: this screen's (each screen its own) or the
  // wallpaper's one look, both kept in the settings (screens.rs); else the
  // settings themselves. The wallpaper never shares one with the scene behind
  // your windows.
  const screenLook = $derived(
    each && settings ? (looksIn(settings, asWallpaper).find((l) => l.screen === screenId) ?? null) : null,
  );
  const ownLook = $derived.by(() => {
    if (!settings) return null;
    return screenLook ?? (asWallpaper ? wallLook(settings) : null);
  });
  /** The styles this page draws with: the settings, with its own look on top. */
  const styles = $derived(settings && ownLook ? withLook(settings, ownLook) : settings);
  type ShowKey = "stageLyrics" | "stageEmoji" | "stageClock" | "stageMotion" | "stageBeat";
  const shows = (key: ShowKey) => (styles?.[key] as boolean | undefined) ?? true;
  /** Older versions kept the wallpaper's look in this page's own storage. */
  function oldWallLook(): Record<string, string | boolean> | null {
    try {
      const v = JSON.parse(localStorage.getItem("glowtune.look.wallpaper") ?? "null");
      if (!v || typeof v !== "object") return null;
      const seed: Record<string, string | boolean> = {};
      for (const k of ["stageLyricsStyle", "stageClockStyle", "stageWallpaper"]) if (typeof v[k] === "string") seed[k] = v[k];
      for (const k of ["stageLyrics", "stageEmoji", "stageClock", "stageMotion", "stageBeat"]) if (typeof v[k] === "boolean") seed[k] = v[k];
      return seed;
    } catch {
      return null;
    }
  }
  /** A new look now: one section, or every one that shuffles (this screen, this place). */
  function roll(k?: ShuffleKey) {
    invoke("shuffle_roll", { section: k ?? null, wallpaper: asWallpaper, screen: screenId }).catch(() => {});
  }
  /** The wallpaper takes the look the scene has behind your windows, once. */
  function copyFromWindow() {
    if (!settings) return;
    const from = (each && looksIn(settings, false).find((l) => l.screen === screenId)) || lookFromSettings(settings, "");
    const fields = each ? LOOK_FIELDS : LOOK_FIELDS.filter((k) => k !== "artworkColors" && k !== "customColors");
    void saveHere(Object.fromEntries(fields.map((k) => [k, from[k]])));
  }
  let covered = $state(false);
  let full = $state(false);
  // Lyrics view: lyrics on the left, video/art on the right, info in the corner.
  // Independent of full screen (that one only lifts the scene over everything).
  // (The lyrics view has its own layout and controls: not as the wallpaper.)
  let cinema = $state(!asWallpaper && loadCinema());
  // The lyrics view's own layout (separate from the scene's blocks): which side
  // the lyrics sit on and how big they are.
  type CineSide = "left" | "center" | "right";
  type CineSize = "compact" | "normal" | "large";
  const cineSaved = (() => {
    try {
      return JSON.parse(localStorage.getItem(CINE_SIDE_KEY) ?? localStorage.getItem("glowtune.cinemaLayout") ?? "{}");
    } catch {
      return {};
    }
  })();
  let cineSide = $state<CineSide>(["left", "center", "right"].includes(cineSaved.side) ? cineSaved.side : "left");
  let cineSize = $state<CineSize>(["compact", "normal", "large"].includes(cineSaved.size) ? cineSaved.size : "normal");
  function saveCine() {
    try {
      localStorage.setItem(CINE_SIDE_KEY, JSON.stringify({ side: cineSide, size: cineSize }));
      localStorage.setItem(CINE_KEY, JSON.stringify($state.snapshot(cineLayout)));
    } catch {}
  }
  // In the lyrics view the lyrics sit on a side (left, middle, right) and can
  // only be resized, not dragged. Picking a size drops your own size.
  function setCineSide(s: CineSide) {
    cineSide = s;
    sizesOnly(cineLayout);
    saveCine();
  }
  function setCineSize(z: CineSize) {
    cineSize = z;
    cineLayout = {};
    saveCine();
  }
  const SIDES: { id: CineSide; label: string; icon: string }[] = [
    { id: "left", label: "Lyrics on the left", icon: "M4 6h10M4 10h8M4 14h10M4 18h7" },
    { id: "center", label: "Lyrics in the middle", icon: "M7 6h10M8 10h8M7 14h10M9 18h6" },
    { id: "right", label: "Lyrics on the right", icon: "M10 6h10M12 10h8M10 14h10M13 18h7" },
  ];
  const SIZES: { id: CineSize; label: string }[] = [
    { id: "compact", label: "Compact" },
    { id: "normal", label: "Normal" },
    { id: "large", label: "Large" },
  ];
  function loadCinema(): boolean {
    try {
      return localStorage.getItem(CINEMA_KEY) === "1";
    } catch {
      return false;
    }
  }
  // Arranging the wallpaper ended (Done, Esc or E): back into the desktop.
  $effect(() => {
    if (arranging && !editing) {
      arranging = false;
      invoke("stage_arranged").catch(() => {});
    }
  });
  // ── Your layout ───────────────────────────────────────────────────────
  // Every block (clock, album card, lyrics, recently played, dock) can be
  // dragged anywhere and resized while "Edit layout" is on. Stored as an offset
  // from its default spot (in % of the screen) + a scale, so it survives
  // resolution changes. Kept per screen setup in this browser profile.
  type Block = "clock" | "card" | "lyrics" | "recent" | "upcoming" | "dock";
  // x/y: offset (vw/vh); s: scale; w/h: your own width (vw) / height (vh).
  type Pos = { x: number; y: number; s: number; w?: number; h?: number };
  const BLOCK_NAMES: Record<Block, string> = {
    clock: "Clock",
    card: "Album",
    lyrics: "Lyrics",
    recent: "Recently played",
    upcoming: "Up next",
    dock: "Dock",
  };
  let layout = $state<Partial<Record<Block, Pos>>>(loadLayout());
  // The lyrics view keeps its own blocks: moving or sizing the lyrics there
  // never touches the scene's layout, and the other way round.
  let cineLayout = $state<Partial<Record<Block, Pos>>>(loadCineBlocks());
  function loadCineBlocks(): Partial<Record<Block, Pos>> {
    try {
      // A screen's own starts from the shared one, as the scene's layout does.
      const raw = localStorage.getItem(CINE_KEY) ?? (each ? localStorage.getItem("glowtune.cinemaBlocks2") : null);
      if (raw !== null) return cleanBlocks(JSON.parse(raw));
      const old = localStorage.getItem(each ? `glowtune.cinemaBlocks@${screenId}` : "glowtune.cinemaBlocks") ?? (each ? localStorage.getItem("glowtune.cinemaBlocks") : null);
      return sizesOnly(cleanBlocks(JSON.parse(old ?? "{}")));
    } catch {
      return {};
    }
  }
  /** The layout being shown (and edited) right now. */
  function cur(): Partial<Record<Block, Pos>> {
    return cinema ? cineLayout : layout;
  }
  function setPos(id: Block, p: Pos) {
    if (cinema) cineLayout[id] = p;
    else layout[id] = p;
  }
  function saveCurrent() {
    if (cinema) saveCine();
    else saveLayout();
  }
  /** The lyrics view keeps sizes only (it has no dragging): positions back to 0. */
  function sizesOnly(b: Partial<Record<Block, Pos>>): Partial<Record<Block, Pos>> {
    for (const p of Object.values(b)) if (p) p.x = p.y = 0;
    return b;
  }
  function cleanBlocks(from: unknown): Partial<Record<Block, Pos>> {
    if (!from || typeof from !== "object") return {};
    return Object.fromEntries(
      Object.entries(from as Record<string, Pos>).filter(
        ([id, p]) => id in BLOCK_NAMES && p && typeof p.x === "number" && typeof p.y === "number",
      ),
    );
  }
  let editing = $state(false);
  // A block is being dragged or resized: the menus step aside (see .moving).
  let moving = $state(false);
  // The block you last grabbed sits above the others (its handles stay reachable
  // even where blocks overlap).
  let selected = $state<Block | null>(null);
  let drag: { id: Block; x: number; y: number; from: Pos; el: HTMLElement | null } | null = null;

  function loadLayout(): Partial<Record<Block, Pos>> {
    try {
      // The wallpaper keeps its own layout; its first one starts from the app's.
      // A screen's own layout starts from the shared one.
      const raw =
        localStorage.getItem(LAYOUT_KEY) ??
        (each ? localStorage.getItem(LAYOUT_BASE) : null) ??
        (asWallpaper ? localStorage.getItem("glowtune.layout") : null);
      // From here on the wallpaper's is its own.
      if (asWallpaper && raw && localStorage.getItem(LAYOUT_KEY) === null) localStorage.setItem(LAYOUT_KEY, raw);
      const saved: Partial<Record<Block, Pos>> = JSON.parse(raw ?? "{}");
      // Older saves could hold only a width or only a height: drop those half
      // sizes (positions stay) so blocks never get stuck half-sized.
      for (const p of Object.values(saved)) {
        if (p && !(p.w && p.h)) {
          delete p.w;
          delete p.h;
        }
      }
      return saved;
    } catch {
      return {};
    }
  }
  function saveLayout() {
    try {
      localStorage.setItem(LAYOUT_KEY, JSON.stringify(layout));
    } catch {}
  }
  function pos(id: Block): Pos {
    return cur()[id] ?? { x: 0, y: 0, s: 1 };
  }
  /** CSS `translate` / `scale` for a block (separate from its own transforms). */
  function moveOf(id: Block): string | undefined {
    const p = cur()[id];
    return p && (p.x || p.y) ? `${p.x}vw ${p.y}vh` : undefined;
  }
  function scaleOf(id: Block): string | undefined {
    const p = cur()[id];
    return p && p.s !== 1 ? String(p.s) : undefined;
  }
  function widthOf(id: Block): string | undefined {
    const w = cur()[id]?.w;
    return w ? `${w}vw` : undefined;
  }
  function heightOf(id: Block): string | undefined {
    const h = cur()[id]?.h;
    return h ? `${h}vh` : undefined;
  }
  // Free resizing from any edge or corner; the opposite edge stays where it
  // was. Sizes are the block's own (before scale), stored relative to the screen.
  const MIN: Record<Block, [number, number]> = {
    clock: [180, 70],
    card: [130, 150],
    lyrics: [200, 110],
    recent: [160, 120],
    upcoming: [160, 120],
    dock: [320, 56],
  };
  type Edge = "n" | "s" | "e" | "w" | "ne" | "nw" | "se" | "sw";
  const EDGES: [Edge, string][] = [
    ["n", "Resize height"],
    ["s", "Resize height"],
    ["e", "Resize width"],
    ["w", "Resize width"],
    ["nw", "Resize"],
    ["ne", "Resize"],
    ["sw", "Resize"],
    ["se", "Resize"],
  ];
  let sizing: {
    id: Block;
    edge: Edge;
    x: number;
    y: number;
    w: number;
    h: number;
    s: number;
    el: HTMLElement;
    /** The edges that stay put: left or right, top or bottom. */
    keepX: number;
    keepY: number;
  } | null = null;
  function startResize(id: Block, edge: Edge, e: PointerEvent) {
    e.stopPropagation();
    selected = id;
    const handle = e.currentTarget as HTMLElement;
    const block = handle.closest(".grip")?.parentElement;
    if (!block) return;
    handle.setPointerCapture(e.pointerId);
    const r = block.getBoundingClientRect();
    const s = pos(id).s || 1;
    sizing = {
      id,
      edge,
      x: e.clientX,
      y: e.clientY,
      w: r.width / s,
      h: r.height / s,
      s,
      el: block,
      keepX: edge.includes("w") ? r.right : r.left,
      keepY: edge.includes("n") ? r.bottom : r.top,
    };
    moving = true;
  }
  function resizeMove(e: PointerEvent) {
    if (!sizing) return;
    const { id, edge, s } = sizing;
    const orb = id === "dock" && dockStyle === "orb";
    const [minW, minH] = orb ? [44, 44] : MIN[id];
    const p = { ...pos(id) };
    // Both sizes are always stored, so content can adapt to width and height.
    const mx = (e.clientX - sizing.x) / s;
    const my = (e.clientY - sizing.y) / s;
    const dx = edge.includes("e") ? mx : edge.includes("w") ? -mx : 0;
    const dy = edge.includes("s") ? my : edge.includes("n") ? -my : 0;
    if (orb) {
      // The Orb is a circle: any edge or corner sets one size, the orb itself.
      const d = dx && dy ? (dx + dy) / 2 : dx || dy;
      const size = Math.max(minW, sizing.h + d);
      p.w = (size / innerWidth) * 100;
      p.h = (size / innerHeight) * 100;
    } else if (id === "clock" && newClock) {
      // Flip, Dial and Ring keep their shape: any edge or corner makes the
      // whole clock smaller or bigger.
      const [bw, bh] = clockBox(newClock, Boolean(timeParts.suffix));
      const byW = (sizing.w + dx) / bw;
      const byH = (sizing.h + dy) / bh;
      const want = edge.length === 2 ? (byW + byH) / 2 : edge === "e" || edge === "w" ? byW : byH;
      const u = Math.min(Math.max(minH / bh, want), innerWidth / bw, innerHeight / bh);
      p.w = ((u * bw) / innerWidth) * 100;
      p.h = ((u * bh) / innerHeight) * 100;
    } else {
      p.w = (Math.max(minW, sizing.w + dx) / innerWidth) * 100;
      p.h = (Math.max(minH, sizing.h + dy) / innerHeight) * 100;
    }
    setPos(id, p);
    // Where the layout put the new size, then shift it so the edge you
    // didn't grab stays where it was.
    flushSync();
    const r = sizing.el.getBoundingClientRect();
    const sx = sizing.keepX - (edge.includes("w") ? r.right : r.left);
    const sy = sizing.keepY - (edge.includes("n") ? r.bottom : r.top);
    if (Math.abs(sx) > 0.5 || Math.abs(sy) > 0.5) {
      setPos(id, { ...p, x: p.x + (sx / innerWidth) * 100, y: p.y + (sy / innerHeight) * 100 });
    }
  }
  function resizeEnd() {
    if (sizing) {
      keepOnScreen(sizing.id, sizing.el);
      saveCurrent();
    }
    sizing = null;
    moving = false;
  }

  function grab(id: Block, e: PointerEvent) {
    selected = id;
    if (cinema) return; // the lyrics view: resize only, the side buttons place it
    const grip = e.currentTarget as HTMLElement;
    grip.setPointerCapture(e.pointerId);
    drag = { id, x: e.clientX, y: e.clientY, from: pos(id), el: grip.parentElement };
    moving = true;
  }
  function dragMove(e: PointerEvent) {
    if (!drag) return;
    const { id, from } = drag;
    setPos(id, {
      ...from,
      x: from.x + ((e.clientX - drag.x) / innerWidth) * 100,
      y: from.y + ((e.clientY - drag.y) / innerHeight) * 100,
    });
  }
  function drop() {
    if (drag) {
      keepOnScreen(drag.id, drag.el);
      saveCurrent();
    }
    drag = null;
    moving = false;
  }
  /** A block that ends up past a screen edge comes back fully onto the screen,
   *  so it can't get lost (one bigger than the screen lines up with its start). */
  function keepOnScreen(id: Block, el: HTMLElement | null) {
    if (!el) return;
    const r = el.getBoundingClientRect();
    const fit = (start: number, size: number, max: number) => {
      // a little over the edge (a tilted card, a glow) is fine
      if (start < -24 || (size >= max && start > 24)) return -start;
      if (size < max && start + size > max + 24) return max - size - start;
      return 0;
    };
    const dx = fit(r.left, r.width, innerWidth);
    const dy = fit(r.top, r.height, innerHeight);
    if (!dx && !dy) return;
    const p = pos(id);
    setPos(id, { ...p, x: p.x + (dx / innerWidth) * 100, y: p.y + (dy / innerHeight) * 100 });
  }
  function resize(id: Block, e: WheelEvent) {
    e.preventDefault();
    const p = pos(id);
    setPos(id, { ...p, s: Math.round(Math.min(1.8, Math.max(0.5, p.s - Math.sign(e.deltaY) * 0.05)) * 100) / 100 });
    saveCurrent();
  }
  /** Reset: the layout you're looking at (the lyrics view's, or this scene's) back to default. */
  function resetLayout() {
    if (cinema) {
      cineLayout = {};
      saveCine();
    } else {
      layout = {};
      saveLayout();
    }
  }
  // ── Presets ── a saved look carries this page's layout along with the
  // settings; applying one puts every block back (on every screen).
  // (Each screen its own: every screen's layout, by its look's id.)
  type Blocks = Partial<Record<Block, Pos>>;
  type SavedLayout = {
    blocks?: Blocks;
    cinema?: boolean;
    cineSide?: CineSide;
    cineSize?: CineSize;
    cineBlocks?: Blocks;
    screens?: Record<string, Blocks>;
  };
  function layoutNow(): SavedLayout {
    const v: SavedLayout = {
      blocks: $state.snapshot(layout),
      cinema,
      cineSide,
      cineSize,
      cineBlocks: $state.snapshot(cineLayout),
    };
    if (each) v.screens = screenLayouts();
    return v;
  }
  /** Every screen's own layout kept in this browser profile (all scene windows share it). */
  function screenLayouts(): Record<string, Blocks> {
    const out: Record<string, Blocks> = {};
    const prefix = `${LAYOUT_BASE}@`;
    try {
      for (let i = 0; i < localStorage.length; i++) {
        const k = localStorage.key(i);
        if (k?.startsWith(prefix)) out[k.slice(prefix.length)] = JSON.parse(localStorage.getItem(k) ?? "{}");
      }
    } catch {}
    if (screenId) out[screenId] = $state.snapshot(layout);
    return out;
  }
  function restoreLayout(v: SavedLayout | null) {
    if (!v || typeof v !== "object") return;
    const mine = each && screenId && v.screens && typeof v.screens === "object" ? v.screens[screenId] : undefined;
    const from = mine ?? v.blocks;
    const blocks = from && typeof from === "object" ? from : {};
    layout = cleanBlocks(blocks);
    saveLayout();
    cinema = v.cinema === true;
    try {
      localStorage.setItem(CINEMA_KEY, cinema ? "1" : "0");
    } catch {}
    if (v.cineSide && SIDES.some((s) => s.id === v.cineSide)) cineSide = v.cineSide;
    if (v.cineSize && SIZES.some((s) => s.id === v.cineSize)) cineSize = v.cineSize;
    // Presets saved before the lyrics view had its own blocks keep it at its default.
    cineLayout = cleanBlocks(v.cineBlocks);
    saveCine();
    editing = false;
  }

  function toggleCinema() {
    cinema = !cinema;
    panelOpen = false;
    try {
      localStorage.setItem(CINEMA_KEY, cinema ? "1" : "0");
    } catch {}
  }
  let history = $state<HistoryItem[]>([]);
  let clock = $state(new Date());
  let now = $state(Date.now());

  let searchOpen = $state(false);
  // The Orb opens when you point at it and closes a moment AFTER you leave,
  // so being a little off its edge does not shut it in your face.
  let orbOpen = $state(false);
  let orbTimer: ReturnType<typeof setTimeout> | undefined;
  const ORB_GRACE_MS = 1400;
  function orbEnter() {
    clearTimeout(orbTimer);
    orbOpen = true;
  }
  function orbLeave() {
    clearTimeout(orbTimer);
    orbTimer = setTimeout(() => (orbOpen = false), ORB_GRACE_MS);
  }
  let searchBtn: HTMLButtonElement | undefined = $state();
  let panelOpen = $state(false);
  let target = $state<ServiceId>(loadTarget());
  $effect(() => {
    try { localStorage.setItem("glowtune.searchTarget", target); } catch {}
  });

  const track = $derived(np.track);
  // Between two songs the player can report "nothing playing" for a moment
  // (skipping by hand does). Keep the album card on the last song through
  // that, so it is not torn down and rebuilt without its song-change animation.
  let heldTrack = $state<typeof track>(null);
  $effect(() => {
    if (track) {
      heldTrack = track;
      return;
    }
    const t = setTimeout(() => (heldTrack = null), 4000);
    return () => clearTimeout(t);
  });
  const cardTrack = $derived(track ?? heldTrack);
  // A screen with its own look: its own colours, or the album's (never the shared custom ones).
  // (Set on `np` for this window, so every part of the scene, lyric styles
  // included, takes them.)
  $effect(() => {
    np.pagePalette = screenLook
      ? screenLook.artworkColors || !screenLook.customColors.length
        ? np.albumPalette
        : screenLook.customColors
      : null;
  });
  const palette = $derived(np.palette);
  const live = $derived(np.playing && !covered);
  const motion = $derived(shows("stageMotion") && live);
  const duration = $derived(track?.durationMs ?? null);
  let scrubbing = $state<number | null>(null); // ms while dragging the seek bar
  const position = $derived(scrubbing ?? np.positionAt(now));
  const progress = $derived(duration ? Math.min(1, position / duration) : 0);
  const showLyrics = $derived(shows("stageLyrics") && lyr.synced);
  const lyricsStyle = $derived((styles?.stageLyricsStyle ?? "bold") as LyricsStyle);

  const timeParts = $derived(splitTime(clock));
  const dateText = $derived(
    clock.toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric" }),
  );

  function splitTime(d: Date): { time: string; suffix: string } {
    const parts = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" }).formatToParts(d);
    const time = parts
      .filter((p) => p.type === "hour" || p.type === "minute" || (p.type === "literal" && p.value.trim() === ":"))
      .map((p) => p.value)
      .join("");
    const suffix = parts.find((p) => p.type === "dayPeriod")?.value ?? "";
    return { time, suffix };
  }

  function loadTarget(): ServiceId {
    try {
      const v = localStorage.getItem("glowtune.searchTarget");
      if (v && SERVICES.some((s) => s.id === v)) return v as ServiceId;
    } catch {}
    return "spotify";
  }

  // Lyrics: re-plan on every playback report or new lyrics.
  $effect(() => {
    void np.playback;
    void lyr.lyrics;
    lyr.schedule();
  });

  // Progress ticks only while it can be seen.
  $effect(() => {
    if (!live) return;
    const id = setInterval(() => (now = Date.now()), 500);
    return () => clearInterval(id);
  });

  // Ctrl+Alt+C (or the menu): a lyric card of the line being sung.
  async function makeCard() {
    try {
      await saveLyricCard(lyr, bigArt);
    } catch (e) {
      invoke("toast", { icon: "card", text: e instanceof Error ? e.message : String(e) }).catch(() => {});
    }
  }

  // A layout saved off the screen (older builds could move the scene's lyrics
  // from the lyrics view, out of sight) comes back where it can be seen.
  const BLOCK_SEL: Partial<Record<Block, string>> = {
    clock: ".scene > .clock",
    card: ".card",
    lyrics: ".words",
    recent: ".recent:not(.upcoming)",
    upcoming: ".upcoming",
  };
  function rescueBlocks() {
    if (cinema) return;
    const before = JSON.stringify(layout);
    for (const [id, sel] of Object.entries(BLOCK_SEL) as [Block, string][]) {
      if (!layout[id]) continue;
      const el = document.querySelector<HTMLElement>(sel);
      const r = el?.getBoundingClientRect();
      if (el && r && r.width > 0 && r.height > 0) keepOnScreen(id, el);
    }
    if (JSON.stringify(layout) !== before) saveLayout();
  }

  onMount(() => {
    np.start();
    setTimeout(rescueBlocks, 1500);
    const stopLyrics = lyr.start();
    const offs = [
      getCurrentWindow().listen<boolean>("stage-covered", (e) => (covered = e.payload)),
      getCurrentWindow().listen<boolean>("stage-fullscreen", (e) => (full = e.payload)),
      // true: Settings or Ctrl+Alt+E brought it out; false: Ctrl+Alt+E again = Done.
      getCurrentWindow().listen<boolean>("stage-arrange", (e) => {
        if (!e.payload) {
          editing = false;
          return;
        }
        arranging = true;
        cinema = false;
        editing = true;
      }),
      listen<HistoryItem[]>("np-history", (e) => (history = e.payload)),
      listen<Settings>("settings", (e) => (settings = e.payload)),
      listen<{ layout: SavedLayout | null }>("scene-preset", (e) => restoreLayout(e.payload.layout)),
      listen<string>("make-lyric-card", (e) => {
        if (e.payload === getCurrentWindow().label) makeCard();
      }),
    ];
    Promise.all(offs.slice(0, 2))
      .then(() => invoke<[boolean, boolean]>("get_stage_state"))
      .then(([hidden, fullscreen]) => {
        covered = hidden;
        full = fullscreen;
      })
      .catch(() => {});
    invoke<Settings>("get_settings").then(async (s) => {
      settings = s;
      // The wallpaper's first time here: a look of its own from now on.
      if (asWallpaper && !s.wallLook) settings = await invoke<Settings>("start_wall_look", { seed: oldWallLook() });
    }).catch(() => {});
    const lookChanged = (e: StorageEvent) => {
      // All screens with one look: what you move on the main screen moves on
      // the others too (they share the layout); each screen its own has its own key.
      if (e.key === LAYOUT_KEY) layout = loadLayout();
      if (e.key === CINE_KEY) cineLayout = loadCineBlocks();
    };
    addEventListener("storage", lookChanged);
    invoke<HistoryItem[]>("get_history").then((h) => (history = h));

    // The clock wakes once a minute, on the minute.
    let tick: ReturnType<typeof setTimeout>;
    const minute = () => {
      clock = new Date();
      tick = setTimeout(minute, 60_000 - (Date.now() % 60_000) + 50);
    };
    minute();

    return () => {
      stopLyrics();
      clearTimeout(tick);
      removeEventListener("storage", lookChanged);
      offs.forEach((p) => p.then((f) => f()));
    };
  });

  // ── Music video wallpaper ─────────────────────────────────────────────
  // The song's video plays muted behind everything, following the song:
  // paused with it, hidden-and-paused when the scene is covered, and nudged
  // back in sync only when it drifts (seeking a video is not free).
  /** Background "None": nothing behind the lyrics and the clock, so the user's
   *  own wallpaper shows. Only as the wallpaper (else it's the album art). */
  const bare = $derived(asWallpaper && styles?.stageWallpaper === "none");
  // (Told once per change, not at every change of the settings.)
  const seeThrough = $derived(settings ? bare : null);
  $effect(() => {
    if (seeThrough !== null) invoke("stage_clear", { on: seeThrough }).catch(() => {});
  });
  const wantVideo = $derived(styles?.stageWallpaper === "video");
  const wantSilk = $derived(styles?.stageWallpaper === "silk");
  const wantDots = $derived(styles?.stageWallpaper === "dots");
  const SHADER_WALLS = ["water", "frost", "mosaic", "halftone"];
  const wantCover = $derived(styles?.stageWallpaper === "cover");
  const wantLiving = $derived(styles?.stageWallpaper === "living");
  const wantAurora = $derived(styles?.stageWallpaper === "aurora");
  const wantAscii = $derived(styles?.stageWallpaper === "ascii");
  const wantCaustics = $derived(styles?.stageWallpaper === "caustics");
  const wantLightWall = $derived(wantCaustics);
  /** Backgrounds that move with the kick (their "Pulse to the beat" switch). */
  const BEAT_WALLS = [...SHADER_WALLS, "dots", "living", "aurora", "ascii", "caustics"];
  const wantWater = $derived(SHADER_WALLS.includes(styles?.stageWallpaper ?? ""));
  // A big copy of the cover (Windows only gives a 150 px thumbnail): the
  // album card and the Water wallpaper show it; the small one until then.
  let bigArt = $state<string | null>(null);
  $effect(() => {
    const key = songKey;
    bigArt = null;
    if (!key) return;
    const t = untrack(() => track);
    let stale = false;
    invoke<string | null>("hires_art", { title: t?.title ?? "", artist: t?.artist ?? "" })
      .then((u) => {
        if (!stale) bigArt = u;
      })
      .catch(() => {});
    return () => {
      stale = true;
    };
  });
  const artSrc = $derived(bigArt ?? track?.artUrl ?? null);
  // The album look keeps the last cover through a moment of "no track" (see cardTrack).
  let heldArt = $state<string | null>(null);
  $effect(() => {
    if (artSrc) heldArt = artSrc;
  });
  const lookSrc = $derived(artSrc ?? (track ? null : heldArt));
  /** A cover that won't load: the big one falls back to the small one; the
   *  small one hides, and the card shows the song's colours instead. */
  function artFailed(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    if (bigArt && img.src === bigArt) bigArt = null;
    else img.style.visibility = "hidden";
  }
  const artStyle = $derived(styles?.stageArtStyle ?? "tilt");
  const dockStyle = $derived(styles?.stageDockStyle ?? "bar");
  const clockStyle = $derived(styles?.stageClockStyle ?? "outline");
  const NEW_CLOCKS = ["flip", "dial", "ring"] as const;
  const NEW_ARTS = ["cassette", "cd", "polaroid", "stack"] as const;
  const newClock = $derived(NEW_CLOCKS.find((k) => k === clockStyle) ?? null);
  const newArt = $derived(NEW_ARTS.find((k) => k === artStyle) ?? null);
  /** The Wave dock's bars: a fixed shape per song title (nothing is stored). */
  const waveBars = $derived.by(() => {
    let h = 7;
    for (const ch of track?.title ?? "") h = (h * 31 + ch.charCodeAt(0)) % 9973;
    const p = (h % 100) / 25;
    return Array.from({ length: 72 }, (_, i) => Math.round(Math.min(1, 0.3 + 0.7 * Math.abs(Math.sin(i * 0.37 + p) * Math.sin(i * 0.11 + 1.3 + p) + 0.25 * Math.sin(i * 0.9 + p)))* 100));
  });
  /** The album card (a screen's own look can hide it). */
  const showCard = $derived((styles as Record<string, unknown> | null)?.stageCard !== false);
  /** Silk's hole goes around whatever is on screen, wherever it was moved. */
  function silkHoles(): Hole[] {
    const W = innerWidth || 1;
    const H = innerHeight || 1;
    return [".words", ".card", ".clock"].flatMap((sel) => {
      const el = document.querySelector(sel);
      if (!el) return [];
      const r = el.getBoundingClientRect();
      return [{ x: r.left / W, y: r.top / H, w: r.width / W, h: r.height / H }];
    });
  }
  const songKey = $derived(track ? `${track.title}\u001f${track.artist}` : "");
  let videoId = $state<string | null>(null);
  let videoStart = $state(0);
  let videoReady = $state(false);
  let videoFrame: HTMLIFrameElement | undefined = $state();
  let synced: { pos: number; at: number } | null = null;
  // Videos YouTube refused to play here (uploader switched embedding off):
  // never tried again this session. A refusal bumps videoRetry for the next one.
  const videoRefusedIds: string[] = [];
  let videoRetry = $state(0);
  let videoLoad = 0;

  $effect(() => {
    const key = songKey;
    void videoRetry;
    if (!wantVideo || !key) {
      videoId = null;
      return;
    }
    const t = untrack(() => track);
    let stale = false;
    invoke<string | null>("music_video", {
      title: t?.title ?? "",
      artist: t?.artist ?? "",
      durationMs: t?.durationMs ?? null,
      skip: [...videoRefusedIds],
    })
      .then((id) => {
        if (stale) return;
        videoStart = Math.floor(np.positionAt() / 1000);
        videoReady = false;
        synced = null;
        videoId = id;
      })
      .catch(() => {
        if (!stale) videoId = null;
      });
    return () => {
      stale = true;
    };
  });

  // Covered: the frame is dropped (no decoding); it reloads and re-syncs after.
  $effect(() => {
    if (covered) {
      videoReady = false;
      synced = null;
    }
  });

  function videoCmd(func: string, args: unknown[] = []) {
    videoFrame?.contentWindow?.postMessage(JSON.stringify({ event: "command", func, args }), "*");
  }
  function videoLoaded() {
    // Give the player a moment to wire up its message handler, then subscribe
    // to its events (state + current time) so we can loop and stay in sync.
    // The frame stays hidden until the player says the video plays, so its
    // "Video unavailable" page never shows; a player that stays silent is
    // shown after a few seconds anyway.
    const load = ++videoLoad;
    setTimeout(() => {
      if (load !== videoLoad) return;
      videoFrame?.contentWindow?.postMessage(JSON.stringify({ event: "listening", id: "glowtune", channel: "widget" }), "*");
      videoCmd("mute");
      noCaptions();
    }, 600);
    setTimeout(() => {
      if (load === videoLoad) showVideo();
    }, 3000);
  }
  function showVideo() {
    if (videoReady || !videoId) return;
    videoReady = true;
    syncVideo(true);
  }
  /** The player can't play this video here: drop it and look for the next. */
  function videoRefused() {
    if (!videoId) return;
    if (!videoRefusedIds.includes(videoId)) videoRefusedIds.push(videoId);
    videoLoad++;
    videoReady = false;
    synced = null;
    videoId = null;
    videoRetry++;
  }
  /** Our lyrics are the words on screen: switch YouTube's captions off even when
   * the viewer's YouTube settings force them on. */
  function noCaptions() {
    videoCmd("unloadModule", ["captions"]);
    videoCmd("unloadModule", ["cc"]);
    videoCmd("setOption", ["captions", "track", {}]);
  }
  /** Where the song is, mapped onto the video (wraps if the song is longer). */
  function songPosForVideo(): number {
    const pos = np.positionAt() / 1000;
    return videoDuration > 5 ? pos % videoDuration : pos;
  }
  function syncVideo(force = false) {
    if (!videoReady) return;
    const pos = songPosForVideo();
    const expected = synced ? synced.pos + (live ? (Date.now() - synced.at) / 1000 : 0) : -999;
    if (force || Math.abs(expected - pos) > 1.5) {
      videoCmd("seekTo", [pos, true]);
      synced = { pos, at: Date.now() };
    }
    videoCmd(live ? "playVideo" : "pauseVideo");
    if (live) noCaptions();
    if (!live && synced) synced = { pos, at: Date.now() };
  }
  // Events from the YouTube player: the video's real time (correct drift at
  // most every 3 s) and "ended" (loop it ourselves: a one-song playlist would
  // show YouTube's previous/next buttons over the scene).
  let videoDuration = 0;
  let lastFix = 0;
  function videoEvent(e: MessageEvent) {
    if (!videoFrame || e.source !== videoFrame.contentWindow || typeof e.data !== "string") return;
    let msg: {
      event?: string;
      info?: { currentTime?: number; duration?: number; playerState?: number; videoData?: { isPlayable?: boolean; errorCode?: unknown } } | number;
    };
    try {
      msg = JSON.parse(e.data);
    } catch {
      return;
    }
    const info = msg.info;
    if (msg.event === "onError") {
      videoRefused();
      return;
    }
    if (msg.event === "onStateChange" && info === 0) {
      videoCmd("seekTo", [0, true]);
      videoCmd("playVideo");
      return;
    }
    if ((msg.event !== "infoDelivery" && msg.event !== "initialDelivery") || typeof info !== "object" || !info) return;
    const data = info.videoData;
    if (data && (data.isPlayable === false || data.errorCode)) {
      videoRefused();
      return;
    }
    if (info.duration) videoDuration = info.duration;
    if (!videoReady) {
      // Playing (1) or buffering (3), or a real time: the video works here.
      if (info.playerState === 1 || info.playerState === 3 || (info.currentTime ?? 0) > 0) showVideo();
      return;
    }
    if (info.playerState === 0) {
      videoCmd("seekTo", [0, true]);
      if (live) videoCmd("playVideo");
    }
    if (typeof info.currentTime === "number" && live && Date.now() - lastFix > 3000) {
      const pos = songPosForVideo();
      if (Math.abs(info.currentTime - pos) > 1.5) {
        lastFix = Date.now();
        videoCmd("seekTo", [pos, true]);
        synced = { pos, at: Date.now() };
      }
    }
  }
  onMount(() => {
    window.addEventListener("message", videoEvent);
    return () => window.removeEventListener("message", videoEvent);
  });
  $effect(() => {
    void np.playback;
    void live;
    untrack(() => syncVideo());
  });

  /** The wallpaper on or off on one screen (its side panel's switches). Off on
   *  this one: `next`, a screen it's still on, gets the panel first. */
  async function wallOn(id: string, on: boolean, next?: string) {
    if (!settings) return;
    if (next !== undefined) {
      try {
        await invoke("stage_arrange", { screen: next });
      } catch {
        return; // the panel would be gone with its screen
      }
    }
    const list = looksIn(settings, true);
    const look: ScreenLook = { ...(list.find((l) => l.screen === id) ?? wallLook(settings)), screen: id, off: !on };
    settings = { ...settings, wallLooks: [...list.filter((l) => l.screen !== id), look] };
    try {
      settings = await setScreenLook<Settings>(look, true);
    } catch {}
  }

  /** A change from this screen's menus: what belongs to its own look goes there
   *  (its own command), the rest is shared. */
  async function saveHere(patch: Partial<SceneSettings> & Record<string, unknown>) {
    if (!ownLook && !each) return save(patch);
    if (!settings) return;
    const [mine, rest] = splitPatch(patch, settings.shuffle as Shuffles | undefined);
    if (!each)
      for (const k of ["artworkColors", "customColors"] as const)
        if (k in mine) {
          rest[k] = mine[k];
          delete mine[k];
        }
    if (Object.keys(mine).length) {
      const base = ownLook ?? lookFromSettings(settings, screenId ?? "");
      const look = { ...base, ...mine } as ScreenLook;
      if (each) {
        look.screen = screenId ?? "";
        const list = [...looksIn(settings, asWallpaper).filter((l) => l.screen !== look.screen), look];
        settings = asWallpaper ? { ...settings, wallLooks: list } : { ...settings, screenLooks: list };
      } else {
        settings = { ...settings, wallLook: look };
      }
      try {
        settings = await (each ? setScreenLook<Settings>(look, asWallpaper) : setWallLook<Settings>(look));
      } catch {}
    }
    if (Object.keys(rest).length) await save(rest);
  }

  async function save(patch: Partial<SceneSettings> & Record<string, unknown>) {
    if (!settings) return;
    const next = { ...settings, ...patch } as Settings;
    settings = next;
    try {
      settings = await invoke<Settings>("set_settings", { new: next });
    } catch {}
  }

  /** Plays the top match in the service (clicking a result). */
  function play(q: string, service: ServiceId = target) {
    if (!q.trim()) return;
    invoke("play_on", { service, query: q.trim() }).catch(() => {});
    searchOpen = false;
  }

  // Three lines of lyrics, the middle one the line being sung: the lyrics view.
  // Off, the three are even; on, the outer two dim and the middle one is bold.

  function toggleFull() {
    invoke("stage_fullscreen", { on: !full }).catch(() => {});
  }

  function serviceFor(source: string): ServiceId {
    const s = source.toLowerCase();
    if (s.includes("apple")) return "apple-music";
    if (s.includes("soundcloud")) return "soundcloud";
    if (s.includes("youtube")) return "youtube-music";
    return "spotify";
  }

  function keys(e: KeyboardEvent) {
    if (searchOpen) return;
    // Playback keys, matching the media keys printed on most keyboards:
    // F7 previous, Space / F8 play-pause, F9 next. Space while typing stays a
    // space; on a focused button it means play/pause too.
    const typing =
      document.activeElement instanceof HTMLInputElement || document.activeElement instanceof HTMLTextAreaElement;
    if (e.key === " " && !typing && !e.repeat) {
      e.preventDefault();
      np.control("playPause");
      return;
    }
    if (e.key === "F7" || e.key === "F8" || e.key === "F9") {
      e.preventDefault();
      np.control(e.key === "F7" ? "previous" : e.key === "F9" ? "next" : "playPause");
      return;
    }
    if (e.key === "Escape") {
      if (!searchOpen && !panelOpen) {
        if (editing) editing = false;
        else if (cinema) toggleCinema();
        else if (full) toggleFull();
      }
      searchOpen = false;
      panelOpen = false;
    }
    if (e.key.toLowerCase() === "l" && !e.ctrlKey && !(document.activeElement instanceof HTMLInputElement)) toggleCinema();
    if (main && e.key.toLowerCase() === "e" && !e.ctrlKey && !(document.activeElement instanceof HTMLInputElement)) editing = !editing;
    if (e.key === "F11") {
      e.preventDefault();
      toggleFull();
    }
    if ((e.ctrlKey && e.key.toLowerCase() === "k") || (e.key === "/" && !(document.activeElement instanceof HTMLInputElement))) {
      e.preventDefault();
      searchOpen = true;
      panelOpen = false;
    }
  }

  // Seek bar: grab and drag. The bar follows the pointer while held, and the
  // player seeks once, on release (seeking on every move made it stutter).
  function msAt(e: PointerEvent): number | null {
    if (!duration) return null;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    return Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * duration;
  }
  function startScrub(e: PointerEvent) {
    if (!duration || e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    scrubbing = msAt(e);
  }
  function moveScrub(e: PointerEvent) {
    if (scrubbing !== null) scrubbing = msAt(e);
  }
  function endScrub() {
    if (scrubbing !== null) np.seek(scrubbing);
    scrubbing = null;
  }

  const rise = { y: 38, duration: 560, easing: cubicOut };
</script>

<svelte:window onkeydown={keys} />

{#snippet grip(id: Block)}
  {#if editing}
    <div
      class="grip"
      role="slider"
      tabindex="-1"
      aria-label={`Move ${BLOCK_NAMES[id]}`}
      aria-valuenow={Math.round(pos(id).s * 100)}
      onpointerdown={(e) => grab(id, e)}
      onpointermove={dragMove}
      onpointerup={drop}
      onpointercancel={drop}
      onwheel={(e) => resize(id, e)}
    >
      <span>{BLOCK_NAMES[id]}</span>
      {#each id === "dock" && dockStyle === "orb" ? [] : EDGES as [edge, label]}
        <i
          class="rz rz-{edge}"
          role="presentation"
          title={label}
          onpointerdown={(e) => startResize(id, edge, e)}
          onpointermove={resizeMove}
          onpointerup={resizeEnd}
          onpointercancel={resizeEnd}
        ></i>
      {/each}
    </div>
  {/if}
{/snippet}

<main
  class="scene"
  class:frozen={!motion}
  class:cinema
  class:side-left={cinema && cineSide === "left"}
  class:side-center={cinema && cineSide === "center"}
  class:side-right={cinema && cineSide === "right"}
  class:size-compact={cinema && cineSize === "compact"}
  class:size-large={cinema && cineSize === "large"}
  class:editing
  class:moving
  class:as-wallpaper={asWallpaper}
  class:bare
  class:out={arranging || full}
  class:has-recent={primary && (settings?.stageRecent ?? true)}
  class:has-upcoming={primary && (settings?.stageUpcoming ?? true)}
  style:--c1={palette[0]}
  style:--c2={palette[1] ?? palette[0]}
  style:--c3={palette[2] ?? palette[1] ?? palette[0]}
>
  <!-- Wall: the album washed across the screen. -->
  {#if !bare}
  <div class="wall" class:silky={wantSilk && !videoId} class:watery={(wantWater || wantCover || wantDots || wantLiving || wantAurora || wantAscii || wantLightWall) && !videoId} class:under-video={Boolean(videoId && videoReady)} aria-hidden="true">
    {#if wantCover && !videoId}
      <!-- Cover: just the album cover, still, on a dark wall. -->
      {#key artSrc}
        {#if artSrc}
          <img class="plain-cover" src={artSrc} alt="" transition:fade={{ duration: 1200 }} />
        {/if}
      {/key}
    {/if}
    {#if wantWater && !videoId}
      <ArtWall src={artSrc} running={motion} beat={shows("stageBeat")} look={(styles?.stageWallpaper ?? "water") as Look} />
    {/if}
    {#if wantDots && !videoId}
      <DotWall colors={palette} src={artSrc} running={motion} beat={shows("stageBeat")} />
    {/if}
    {#if wantLiving && !videoId}
      <LivingWall colors={palette} src={artSrc} running={motion} beat={shows("stageBeat")} />
    {/if}
    {#if wantAurora && !videoId}
      <AuroraWall colors={palette} src={artSrc} running={motion} beat={shows("stageBeat")} />
    {/if}
    {#if wantLightWall && !videoId}
      <LightWall colors={palette} src={artSrc} running={motion} beat={shows("stageBeat")} look="caustics" />
    {/if}
    {#if wantAscii && !videoId}
      <AsciiWall src={artSrc} running={motion} beat={shows("stageBeat")} />
    {/if}
    {#if wantSilk && !videoId}
      <FittedCover src={artSrc} dim={0.82} />
      <SilkWall colors={palette} running={motion} measure={silkHoles} />
    {/if}
    <div class="drift">
      {#key track?.artUrl}
        {#if track?.artUrl}
          <img class="wash" src={track.artUrl} alt="" transition:fade={{ duration: 1200 }} />
        {/if}
      {/key}
    </div>
    <!-- Album art, moving: blurred copies of the cover turning slowly, each
         on its own path, so the colours keep folding into each other. -->
    <div class="swirl">
      {#key track?.artUrl}
        {#if track?.artUrl}
          {#each [1, 2, 3, 4] as k}
            <img class="blob b{k}" src={track.artUrl} alt="" transition:fade={{ duration: 1600 }} />
          {/each}
        {/if}
      {/key}
    </div>
    <div class="field f1"></div>
    <div class="field f2"></div>
    <!-- The lyrics view's picture on the right. A wallpaper that already
         shows the cover (Cover, Water, Aurora, Silk, …) is the picture: a
         second copy beside it was the "double image". It uses the big copy
         of the cover, not the 150 px thumbnail, so it is never blocky. -->
    {#if cinema && !videoId && !(wantWater || wantCover || wantDots || wantLiving || wantAurora || wantAscii || wantLightWall || wantSilk)}
      {#key artSrc}
        {#if artSrc}
          <img class="poster" src={artSrc} alt="" transition:fade={{ duration: 1200 }} />
        {/if}
      {/key}
    {/if}
    {#if videoId && !covered}
      {#key videoId}
        <iframe
          class="mv"
          class:ready={videoReady}
          bind:this={videoFrame}
          onload={videoLoaded}
          title="Music video"
          tabindex="-1"
          allow="autoplay; encrypted-media"
          src={`https://www.youtube-nocookie.com/embed/${videoId}?autoplay=1&mute=1&controls=0&disablekb=1&fs=0&iv_load_policy=3&modestbranding=1&playsinline=1&rel=0&cc_load_policy=0&enablejsapi=1&start=${videoStart}&origin=${encodeURIComponent(location.origin)}`}
        ></iframe>
      {/key}
    {/if}
    <div class="veil" class:over-video={videoId && videoReady}></div>
  </div>
  {/if}

  {#if shows("stageClock")}
    <header class="clock {styles?.stageClockStyle ?? 'outline'}" style:translate={moveOf("clock")} style:scale={scaleOf("clock")} style:width={widthOf("clock")} style:height={heightOf("clock")} class:wset={!!cur().clock?.w} class:hset={!!cur().clock?.h} class:sel={editing && selected === "clock"}>
      {@render grip("clock")}
      {#if newClock}
        <ClockLook kind={newClock} time={timeParts.time} suffix={timeParts.suffix} date={dateText} {progress} title={track?.title ?? ""} active={!covered} sized={Boolean(cur().clock?.w && cur().clock?.h)} />
      {:else}
      <p class="date">{dateText}</p>
      <svg class="face" viewBox="0 0 1000 360" role="img" aria-label={`${timeParts.time} ${timeParts.suffix}`}>
        <defs>
          <linearGradient id="clock-ink" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" style="stop-color: color-mix(in oklab, var(--c1) 70%, white)" />
            <stop offset="1" style="stop-color: color-mix(in oklab, var(--c2) 70%, white)" />
          </linearGradient>
          <linearGradient id="clock-fill" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" style="stop-color: var(--c1); stop-opacity: 0.34" />
            <stop offset="1" style="stop-color: var(--c2); stop-opacity: 0.06" />
          </linearGradient>
        </defs>
        <text x="500" y="318" text-anchor="middle">{timeParts.time}</text>
      </svg>
      {#if timeParts.suffix}<p class="suffix">{timeParts.suffix}</p>{/if}
      {/if}
    </header>
  {/if}

  <section class="now" class:no-lyrics={!showLyrics}>
    {#if cardTrack}
      {@const tr = cardTrack}
      <figure class="card art-{artStyle}" class:gone={!showCard} class:spinning={live} style:translate={moveOf("card")} style:scale={scaleOf("card")} style:width={widthOf("card")} style:height={heightOf("card")} class:wset={!!cur().card?.w} class:hset={!!cur().card?.h} class:sel={editing && selected === "card"}>
        {@render grip("card")}
        {#if artStyle === "glow" && tr.artUrl}
          {#key tr.artUrl}
            <img class="halo" src={tr.artUrl} alt="" aria-hidden="true" transition:fade={{ duration: 900 }} />
          {/key}
        {/if}
        {#if newArt}
          <ArtLook kind={newArt} src={lookSrc} songKey={`${tr.title}|${tr.artist}`} coverKey={tr.artUrl ?? ""} title={tr.title} playing={live} />
        {:else}
        <div class="art">
          {#key artSrc}
            {#if artSrc}
              <img src={artSrc} alt="" draggable="false" onerror={artFailed} />
            {:else}
              <div class="art-empty"></div>
            {/if}
          {/key}
          <div class="sheen"></div>
        </div>
        {/if}
        <figcaption>
          <span class="t">{tr.title}</span>
          <span class="a">{tr.artist || tr.source}</span>
        </figcaption>
      </figure>

      <div class="words" class:flowing={showLyrics && (cinema || lyricsStyle === "flow")} style:translate={moveOf("lyrics")} style:scale={scaleOf("lyrics")} style:width={widthOf("lyrics")} style:height={heightOf("lyrics")} class:wset={!!cur().lyrics?.w} class:hset={!!cur().lyrics?.h} class:sel={editing && selected === "lyrics"}>
        {@render grip("lyrics")}
        {#if showLyrics}
          <StageLyrics
            {lyr}
            style={cinema && lyricsStyle === "bold" ? "flow" : lyricsStyle}
            rate={np.playback.rate || 1}
            playing={live}
            light={bare || Boolean(videoId && videoReady) || wantSilk || wantWater || wantCover || wantLiving || wantAurora || wantLightWall}
            emoji={shows("stageEmoji")}
          />
        {:else}
          {#key tr.title}
            <div class="lines" in:fly={rise}>
              <p class="line title">{tr.title}</p>
              <p class="after">{tr.album || tr.artist}</p>
            </div>
          {/key}
        {/if}
      </div>
    {:else}
      <div class="idle" in:fade>
        <p class="line title">Nothing playing</p>
        <p class="after">Play something anywhere, or search below to start.</p>
      </div>
    {/if}
  </section>

  {#if primary && (settings?.stageRecent ?? true) && history.length > 0}
    <aside class="recent glass" transition:fade={{ duration: 300 }} style:translate={moveOf("recent")} style:scale={scaleOf("recent")} style:width={widthOf("recent")} style:height={heightOf("recent")} class:wset={!!cur().recent?.w} class:hset={!!cur().recent?.h} class:sel={editing && selected === "recent"}>
      {@render grip("recent")}
      <h2>Recently played</h2>
      <div class="list"><ol>
        {#each history.slice(0, 9) as item, i (item.title + item.artist)}
          <li>
            <button
              class:current={i === 0 && track?.title === item.title}
              title={`Play “${item.title}” on ${SERVICES.find((s) => s.id === serviceFor(item.source))?.name}`}
              onclick={() => play(`${item.title} ${item.artist}`, serviceFor(item.source))}
            >
              {#if item.artUrl}<img src={item.artUrl} alt="" />{:else}<span class="ph"></span>{/if}
              <span class="txt">
                <span class="t">{item.title}</span>
                <span class="a">{item.artist}</span>
              </span>
              {#if i === 0 && track?.title === item.title && np.playing}
                <span class="eq" aria-label="Playing"><i></i><i></i><i></i></span>
              {/if}
            </button>
          </li>
        {/each}
      </ol></div>
    </aside>
  {/if}

  {#if primary && (settings?.stageUpcoming ?? true)}
    <aside class="recent upcoming glass" style:translate={moveOf("upcoming")} style:scale={scaleOf("upcoming")} style:width={widthOf("upcoming")} style:height={heightOf("upcoming")} class:wset={!!cur().upcoming?.w} class:hset={!!cur().upcoming?.h} class:sel={editing && selected === "upcoming"}>
      {@render grip("upcoming")}
      <h2>Up next</h2>
      <div class="list"><UpNext visible={!covered} /></div>
    </aside>
  {/if}

  {#if main && searchOpen && !editing}
    <MusicBrowser
      bind:target
      anchor={searchBtn}
      onclose={(restore) => {
        searchOpen = false;
        if (restore) searchBtn?.focus();
      }}
    />
  {/if}

  {#if main && panelOpen}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="scrim" onclick={() => (panelOpen = false)}></div>
    <!-- Drag it by its title to see the scene change behind it. -->
    <div class="panel glass" use:movable={{ name: MENU_NAME, handle: ".title" }} transition:fly={{ y: 16, duration: 260, easing: cubicOut }}>
      {#if settings && styles}<SceneMenu
        settings={each ? styles : settings}
        {full}
        save={saveHere}
        {layoutNow}
        oncard={() => { panelOpen = false; makeCard(); }}
        onfullscreen={() => { panelOpen = false; toggleFull(); }}
        onmore={() => { panelOpen = false; invoke("open_settings"); }}
        onstore={() => { panelOpen = false; invoke("open_settings_tab", { tab: "store" }); }}
        onedit={() => { panelOpen = false; editing = true; }}
        onreset={resetLayout}
        onroll={roll}
        lyricsView={cinema}
        onoff={() => save({ stageEnabled: false })}
      />{/if}
    </div>
  {/if}

  {#if main && editing}
    <div class="editbar glass" role="toolbar" aria-label="Edit layout">
      <span>{cinema ? "Drag an edge or corner to resize the lyrics. Scroll to scale." : "Drag to move. Drag an edge or corner to resize. Scroll to scale."}</span>
      <button onclick={resetLayout} title="Put every block back where it started">Reset layout</button>
      <button class="done" onclick={() => (editing = false)}>Done</button>
    </div>
  {/if}

  {#if main && editing && asWallpaper && arranging}
    <!-- The wallpaper's own looks, next to moving its lyrics and clock. -->
    <div class="lookbar glass" role="group" aria-label="Wallpaper look" use:movable={{ name: `look${each ? "@" + screenId : ""}`, handle: ".lb-head" }}>
      <p class="lb-head" title="Drag to move. Double-click to put it back.">Wallpaper look</p>
      {#if settings && styles}
        <WallpaperPanel look={styles as unknown as ScreenLook} looks={looksIn(settings, true)} {each} {screenId} beats={BEAT_WALLS} save={saveHere} onscreen={wallOn} onroll={roll} oncopy={copyFromWindow} />
      {/if}
    </div>
  {/if}

  {#if cinema}
    {#if main}
    <nav class="toolbar" aria-label="Scene">
      <button class="icon" aria-label="Scene options" aria-expanded={panelOpen} onclick={() => { panelOpen = !panelOpen; searchOpen = false; }}>
        <svg viewBox="0 0 24 24"><path d="M4 7h10M18 7h2M4 17h4M12 17h8M16 5v4M10 15v4" /></svg>
      </button>
      <div class="seg" role="radiogroup" aria-label="Lyrics position">
        {#each SIDES as s}
          <button
            class="icon"
            class:on={cineSide === s.id}
            role="radio"
            aria-checked={cineSide === s.id}
            aria-label={s.label}
            title={s.label}
            onclick={() => setCineSide(s.id)}
          >
            <svg viewBox="0 0 24 24"><path d={s.icon} /></svg>
          </button>
        {/each}
      </div>
      <div class="seg" role="radiogroup" aria-label="Lyrics size">
        {#each SIZES as z}
          <button
            class="txt-btn"
            class:on={cineSize === z.id}
            role="radio"
            aria-checked={cineSize === z.id}
            onclick={() => setCineSize(z.id)}
          >{z.label}</button>
        {/each}
      </div>
      <button class="icon on lyr-ic" aria-label="Close lyrics view" aria-pressed="true" onclick={toggleCinema}>
        <svg viewBox="0 0 24 24"><path class="o" d="M5 7h9M5 17h7" /><path class="m" d="M5 12h14" /></svg>
      </button>
      <button class="icon" aria-label={full ? "Exit full screen" : "Full screen"} onclick={toggleFull}>
        <svg viewBox="0 0 24 24"><path d={full ? "M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5" : "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"} /></svg>
      </button>
    </nav>
    {/if}
    {#if main && track}
      <div class="corner">
        <p class="ct">{track.title}</p>
        <p class="ca">{track.artist || track.source}</p>
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="bar" class:drag={scrubbing !== null} onpointerdown={startScrub} onpointermove={moveScrub} onpointerup={endScrub} onpointercancel={endScrub}>
          <div class="fill" style:width={`${progress * 100}%`}></div>
        </div>
        <div class="times"><span>{formatTime(position)}</span><span>{formatTime(duration)}</span></div>
        <div class="transport"><PlayerControls /></div>
      </div>
    {/if}
  {/if}

  {#if main}
  <footer class="dock glass dock-{dockStyle}" class:open={orbOpen} onpointerenter={orbEnter} onpointerleave={orbLeave} class:keep={searchOpen || panelOpen} class:hidden={cinema} class:tucked={!(styles?.stageDock ?? true) && !editing} style:translate={moveOf("dock")} style:scale={scaleOf("dock")} style:width={dockStyle === "orb" ? undefined : widthOf("dock")} style:height={dockStyle === "orb" ? undefined : heightOf("dock")} style:--orb={dockStyle === "orb" && cur().dock?.h ? `calc(${cur().dock?.h}vh - 16px)` : undefined} style:--dh={heightOf("dock")} class:wset={dockStyle !== "orb" && !!cur().dock?.w} class:hset={dockStyle !== "orb" && !!cur().dock?.h} class:sel={editing && selected === "dock"}>
    {@render grip("dock")}
    {#if track}
      <div class="seg seg-np">
      <div class="np">
        {#if dockStyle === "orb"}
          <span class="orbart">
            {#if track.artUrl}<img src={track.artUrl} alt="" />{:else}<span class="ph"></span>{/if}
            <svg viewBox="0 0 100 100" aria-hidden="true">
              <defs>
                <linearGradient id="ob-ink" x1="0" y1="0" x2="1" y2="1">
                  <stop offset="0" style="stop-color: color-mix(in oklab, var(--c1) 80%, white)" />
                  <stop offset="1" style="stop-color: color-mix(in oklab, var(--c2) 80%, white)" />
                </linearGradient>
              </defs>
              <circle class="trk" cx="50" cy="50" r="46" fill="none" />
              <circle class="arc" cx="50" cy="50" r="46" fill="none" pathLength="100" stroke-linecap="round" style:stroke-dasharray={`${progress * 100} 100`} />
            </svg>
          </span>
        {:else if track.artUrl}<img src={track.artUrl} alt="" />{:else}<span class="ph"></span>{/if}
        <span class="txt"><span class="t">{track.title}</span><span class="a">{track.artist || track.source}</span></span>
        {#if dockStyle === "ticker"}
          <span class="win" aria-hidden="true"><span class="run"><b>{track.title} <span>{track.artist || track.source}</span></b><b>{track.title} <span>{track.artist || track.source}</span></b></span></span>
        {/if}
      </div>
      </div>
      <div class="seg seg-play">
      <PlayerControls />
      <div class="progress">
        <span class="time">{formatTime(position)}</span>
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="bar" class:drag={scrubbing !== null} onpointerdown={startScrub} onpointermove={moveScrub} onpointerup={endScrub} onpointercancel={endScrub}>
          {#if dockStyle === "wave"}
            <span class="wv" style:--p={`${progress * 100}%`} aria-hidden="true">
              <span class="bars">{#each waveBars as h}<i style:height={`${h}%`}></i>{/each}</span>
              <span class="bars on">{#each waveBars as h}<i style:height={`${h}%`}></i>{/each}</span>
            </span>
          {/if}
          <div class="fill" style:width={`${progress * 100}%`}></div>
        </div>
        <span class="time">{formatTime(duration)}</span>
      </div>
      </div>
    {/if}
    <div class="seg seg-tools">
    <button
      bind:this={searchBtn}
      class="search browse"
      class:open={searchOpen}
      onclick={() => { searchOpen = !searchOpen; panelOpen = false; }}
      aria-label="Find something to play"
      aria-haspopup="dialog"
      aria-expanded={searchOpen}
      aria-controls="music-panel"
    >
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM15.5 15.5 20 20" /></svg>
      <span>Find something to play</span>
    </button>
    <button class="icon lyr-ic" class:on={cinema} aria-label="Lyrics view" aria-pressed={cinema} title="Lyrics view (L)" onclick={toggleCinema}>
      <svg viewBox="0 0 24 24"><path class="o" d="M5 7h9M5 17h7" /><path class="m" d="M5 12h14" /></svg>
    </button>
    <button class="icon" aria-label="Full screen" title="Full screen (F11)" onclick={toggleFull}>
      <svg viewBox="0 0 24 24"><path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" /></svg>
    </button>
    <button class="icon gear" aria-label="Desktop scene options" aria-expanded={panelOpen} onclick={() => { panelOpen = !panelOpen; searchOpen = false; }}>
      <svg viewBox="0 0 24 24"><path d="M4 7h10M18 7h2M4 17h4M12 17h8M16 5v4M10 15v4" /></svg>
    </button>
    </div>
  </footer>
  {/if}
</main>

<style>
  /* As your wallpaper: hidden in place, so the clock and lyrics don't move. */
  .as-wallpaper .card,
  .as-wallpaper > .recent,
  .as-wallpaper > .dock,
  .as-wallpaper > .toolbar,
  .as-wallpaper > .corner,
  .as-wallpaper > .panel,
  .as-wallpaper > .scrim {
    visibility: hidden;
  }
  .as-wallpaper .card,
  .as-wallpaper .card * {
    animation: none !important;
  }
  .scene {
    --glass: rgba(14, 12, 22, 0.46);
    --glass-line: rgba(255, 255, 255, 0.09);
    --base: color-mix(in oklab, var(--c1) 16%, #06050b);
    position: relative;
    width: 100vw;
    height: 100vh;
    overflow: hidden;
    background: var(--base);
    transition: background-color 1.2s ease;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr) auto;
    padding: 4vh 4vw 3.2vh;
    gap: 2vh;
  }

  /* None: the user's own wallpaper shows through. Out in front to be arranged
     (or full screen), other apps would: a plain dark instead. */
  .scene.bare {
    background: transparent;
    transition: none;
  }
  /* (Spark's dark patch under the line would be a smudge on it.) */
  .scene.bare :global(.spark.light) {
    --shade: 0.16;
  }
  .scene.bare.out {
    background: rgba(10, 10, 14, 0.94);
  }

  /* ── Wall ─────────────────────────────────────────── */
  .wall,
  .wall > * {
    position: absolute;
    inset: 0;
  }
  .wall {
    z-index: 0;
    overflow: hidden;
  }
  /* The art is blurred at a small size, then scaled up by the compositor:
     a huge soft wash for the price of a thumbnail. */
  .drift {
    inset: -12%;
    display: grid;
    place-items: center;
    animation: drift 70s steps(840) infinite alternate;
    will-change: transform;
  }
  .wash {
    grid-area: 1 / 1;
    width: 18vw;
    aspect-ratio: 16 / 10;
    object-fit: cover;
    filter: blur(9px) saturate(1.5) brightness(0.78);
    transform: scale(7.2);
    opacity: 0.85;
  }
  .field {
    inset: auto;
    width: 70vmax;
    height: 70vmax;
    border-radius: 50%;
    mix-blend-mode: screen;
    opacity: 0.5;
    will-change: transform;
  }
  .f1 {
    left: -18vmax;
    top: -24vmax;
    background: radial-gradient(closest-side, color-mix(in oklab, var(--c1) 80%, transparent), transparent);
    animation: float-a 48s steps(576) infinite alternate;
  }
  .f2 {
    right: -22vmax;
    bottom: -30vmax;
    background: radial-gradient(closest-side, color-mix(in oklab, var(--c2) 75%, transparent), transparent);
    animation: float-b 56s steps(672) infinite alternate;
  }
  .veil {
    background:
      radial-gradient(120% 90% at 50% 40%, transparent 40%, rgba(3, 2, 8, 0.62) 100%),
      linear-gradient(180deg, rgba(3, 2, 8, 0.18), rgba(3, 2, 8, 0.5));
  }
  /* Silk: the art sharp but dark, seen through the hole in the silk. The
     wash, the colour fields and the veil step aside. */
  .silky > .drift,
  .silky > .field,
  .silky > .veil {
    display: none;
  }
  /* Music video wallpaper: cover the screen like object-fit: cover. */
  .wall > .mv {
    inset: auto;
    top: 50%;
    left: 50%;
    width: max(100vw, 177.78vh);
    height: max(100vh, 56.25vw);
    transform: translate(-50%, -50%) scale(1.14);
    border: 0;
    pointer-events: none;
    opacity: 0;
    transition: opacity 1.4s ease;
  }
  .wall > .mv.ready {
    opacity: 1;
  }
  .veil.over-video {
    background:
      linear-gradient(90deg, rgba(3, 2, 8, 0.72) 0, rgba(3, 2, 8, 0.25) 55%, rgba(3, 2, 8, 0.1) 100%),
      linear-gradient(0deg, rgba(3, 2, 8, 0.65), transparent 45%);
  }
  .veil::after {
    /* Fine grain: no banding in the big gradients. */
    content: "";
    position: absolute;
    inset: 0;
    opacity: 0.07;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='160' height='160'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='2' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)'/%3E%3C/svg%3E");
  }
  @keyframes drift {
    from { transform: translate3d(-2.5%, -1.5%, 0) rotate(-2deg) scale(1.02); }
    to { transform: translate3d(2.5%, 2%, 0) rotate(2.5deg) scale(1.1); }
  }
  @keyframes float-a {
    from { transform: translate3d(0, 0, 0); }
    to { transform: translate3d(22vmax, 14vmax, 0); }
  }
  @keyframes float-b {
    from { transform: translate3d(0, 0, 0); }
    to { transform: translate3d(-26vmax, -12vmax, 0); }
  }
  /* Album art, moving: four blurred copies of the cover, each drifting on
     its own slow loop and turning (Apple Music's trick, our own take). The
     blur is done on a small image and the compositor scales it up, so each
     layer is cheap; motion is capped at 24 steps a second. */
  .swirl > .blob {
    position: absolute;
    inset: auto;
    width: 20vmax;
    height: 20vmax;
    margin: -10vmax 0 0 -10vmax;
    object-fit: cover;
    border-radius: 50%;
    filter: blur(13px) saturate(1.7) brightness(0.9);
    opacity: 0.78;
    will-change: transform;
  }
  .b1 {
    left: 28%;
    top: 32%;
    animation: loop-a 84s steps(2016) infinite;
  }
  .b2 {
    left: 74%;
    top: 30%;
    animation: loop-b 102s steps(2448) infinite;
  }
  .b3 {
    left: 38%;
    top: 78%;
    animation: loop-c 96s steps(2304) infinite;
  }
  .b4 {
    left: 70%;
    top: 74%;
    opacity: 0.6;
    animation: loop-d 120s steps(2880) infinite;
  }
  @keyframes loop-a {
    0% { transform: translate(0, 0) rotate(0deg) scale(3.4); }
    25% { transform: translate(9vmax, 5vmax) rotate(90deg) scale(3.8); }
    50% { transform: translate(4vmax, 12vmax) rotate(180deg) scale(3.3); }
    75% { transform: translate(-6vmax, 6vmax) rotate(270deg) scale(3.7); }
    100% { transform: translate(0, 0) rotate(360deg) scale(3.4); }
  }
  @keyframes loop-b {
    0% { transform: translate(0, 0) rotate(0deg) scale(3.6); }
    25% { transform: translate(-10vmax, 6vmax) rotate(-90deg) scale(3.2); }
    50% { transform: translate(-14vmax, -2vmax) rotate(-180deg) scale(3.9); }
    75% { transform: translate(-4vmax, -7vmax) rotate(-270deg) scale(3.4); }
    100% { transform: translate(0, 0) rotate(-360deg) scale(3.6); }
  }
  @keyframes loop-c {
    0% { transform: translate(0, 0) rotate(40deg) scale(3.3); }
    25% { transform: translate(12vmax, -6vmax) rotate(130deg) scale(3.7); }
    50% { transform: translate(20vmax, 2vmax) rotate(220deg) scale(3.2); }
    75% { transform: translate(8vmax, 6vmax) rotate(310deg) scale(3.6); }
    100% { transform: translate(0, 0) rotate(400deg) scale(3.3); }
  }
  @keyframes loop-d {
    0% { transform: translate(0, 0) rotate(0deg) scale(3.2); }
    25% { transform: translate(-8vmax, -10vmax) rotate(-90deg) scale(3.6); }
    50% { transform: translate(-18vmax, -4vmax) rotate(-180deg) scale(3.1); }
    75% { transform: translate(-6vmax, 4vmax) rotate(-270deg) scale(3.5); }
    100% { transform: translate(0, 0) rotate(-360deg) scale(3.2); }
  }
  /* Other wallpapers cover the moving art: don't draw it under them. */
  /* The playing music video covers the whole wall: the drift and the two
     fields under it were ~15 million pixels of animated layers nobody saw. */
  .watery > .drift,
  .watery > .swirl,
  .watery > .field,
  .silky > .swirl,
  .under-video > .swirl,
  .under-video > .drift,
  .under-video > .field {
    display: none;
  }
  .plain-cover {
    inset: auto;
    left: 50%;
    top: 50%;
    width: min(78vh, 62vw);
    height: auto;
    aspect-ratio: 1;
    object-fit: cover;
    translate: -50% -50%;
    border-radius: 6px;
    box-shadow: 0 40px 120px -30px rgba(0, 0, 0, 0.9);
  }
  /* Water: the cover is the page; the veil keeps words readable on it. */
  .watery > .veil {
    background:
      radial-gradient(130% 100% at 50% 45%, rgba(3, 2, 8, 0.12) 30%, rgba(3, 2, 8, 0.6) 100%),
      linear-gradient(180deg, rgba(3, 2, 8, 0.25), rgba(3, 2, 8, 0.45));
  }
  @media (prefers-reduced-motion: reduce) {
    .swirl > .blob {
      animation: none;
    }
  }
  .frozen .drift,
  .frozen .blob,
  .frozen .field,
  .frozen .eq i {
    animation-play-state: paused;
  }

  .scene > :not(.wall) {
    position: relative;
    z-index: 1;
  }

  /* Fixed rows: hiding the clock must not shift the dock into the stretchy row. */
  .scene > .clock {
    grid-row: 1;
  }
  .scene > .now {
    grid-row: 2;
  }
  .scene > .dock {
    grid-row: 3;
  }
  .cinema > .now {
    grid-row: 1 / -1;
  }

  /* ── Clock ────────────────────────────────────────── */
  .clock {
    justify-self: center;
    text-align: center;
    display: grid;
    justify-items: center;
    margin-top: 1vh;
  }
  .date {
    margin: 0 0 -1.2vh;
    font-size: clamp(14px, 1.15vw, 22px);
    font-weight: 560;
    letter-spacing: 0.01em;
    color: rgba(255, 255, 255, 0.72);
  }
  .face {
    height: clamp(120px, 25vh, 380px);
    width: auto;
    overflow: visible;
    filter: drop-shadow(0 0 18px color-mix(in oklab, var(--c1) 55%, transparent))
      drop-shadow(0 6px 30px rgba(0, 0, 0, 0.35));
  }
  .face text {
    font-family: var(--font-display);
    font-size: 340px;
    font-weight: 260;
    font-stretch: 75%;
    letter-spacing: -6px;
    fill: url(#clock-fill);
    stroke: url(#clock-ink);
    stroke-width: 2.4px;
    vector-effect: non-scaling-stroke;
    paint-order: stroke;
  }
  /* Its own line under the time (it used to be pulled up into the digits). */
  .suffix {
    margin: 0.35em 0 0;
    line-height: 1;
    font-size: clamp(12px, 0.95vw, 18px);
    font-weight: 600;
    color: rgba(255, 255, 255, 0.55);
  }

  /* ── Now: art card + words ────────────────────────── */
  .now {
    align-self: center;
    justify-self: center;
    width: min(100%, 1500px);
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    gap: 4.5vw;
    padding-left: 2vw;
  }
  .has-upcoming .now { padding-right: clamp(260px, 17vw, 340px); }
  .has-recent .now {
    padding-left: clamp(260px, 17vw, 340px);
  }
  .card {
    margin: 0;
    width: clamp(180px, 15vw, 300px);
    perspective: 1400px;
  }
  /* Hidden by this screen's look; keeps its room so the lyrics stay put
     (shown faintly while moving things, so it can still be placed). */
  .card.gone {
    visibility: hidden;
  }
  .editing .card.gone {
    visibility: visible;
    opacity: 0.3;
  }
  .art {
    position: relative;
    aspect-ratio: 1;
    border-radius: 20px;
    overflow: hidden;
    transform: rotateY(14deg) rotateX(3deg);
    transform-origin: 60% 50%;
    box-shadow:
      0 30px 60px -18px rgba(0, 0, 0, 0.7),
      0 0 70px -10px color-mix(in oklab, var(--c1) 60%, transparent);
    background: linear-gradient(135deg, var(--c1), var(--c2));
  }
  .art img,
  .art-empty {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .art-empty {
    background: linear-gradient(135deg, var(--c1), var(--c2));
  }
  .sheen {
    position: absolute;
    inset: 0;
    background: linear-gradient(115deg, rgba(255, 255, 255, 0.22), transparent 38%, transparent 70%, rgba(255, 255, 255, 0.06));
    mix-blend-mode: soft-light;
  }
  figcaption {
    margin-top: calc(clamp(180px, 15vw, 300px) * 0.36);
    display: grid;
    gap: 2px;
    padding-left: 4px;
    /* Above the Glow look's light, and readable on any cover. */
    position: relative;
    z-index: 2;
    text-shadow: 0 1px 10px rgba(0, 0, 0, 0.55);
  }
  figcaption .t {
    font-weight: 650;
    font-size: clamp(14px, 1vw, 19px);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  figcaption .a {
    font-size: clamp(12px, 0.85vw, 16px);
    color: rgba(255, 255, 255, 0.6);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .words {
    display: grid;
    min-height: 40vh;
    align-content: center;
  }
  .lines {
    grid-area: 1 / 1;
    max-width: min(100%, 50vw);
  }
  .line,
  .after {
    margin: 0;
    font-family: var(--font-display);
    text-wrap: balance;
  }
  .line {
    font-size: clamp(38px, 4.4vw, 104px);
    line-height: 1.02;
    font-weight: 780;
    font-stretch: 78%;
    letter-spacing: -0.015em;
    color: transparent;
    background: linear-gradient(180deg, #fff 35%, color-mix(in oklab, var(--c1) 45%, #fff) 100%);
    -webkit-background-clip: text;
    background-clip: text;
    filter: drop-shadow(0 0 26px color-mix(in oklab, var(--c1) 55%, transparent))
      drop-shadow(0 4px 18px rgba(0, 0, 0, 0.45));
  }
  .line.title {
    font-size: clamp(34px, 3.6vw, 86px);
  }
  .after {
    margin-top: 1.6vh;
    font-size: clamp(18px, 1.6vw, 36px);
    font-weight: 560;
    font-stretch: 88%;
    color: rgba(255, 255, 255, 0.46);
  }
  .idle {
    grid-column: 1 / -1;
    text-align: center;
  }

  /* ── Glass ────────────────────────────────────────── */
  .glass {
    background: var(--glass);
    border: 1px solid var(--glass-line);
    backdrop-filter: blur(28px) saturate(1.5);
    box-shadow: 0 24px 60px -20px rgba(0, 0, 0, 0.6), inset 0 1px 0 rgba(255, 255, 255, 0.06);
  }

  /* ── Recently played ──────────────────────────────── */
  .upcoming { left: auto !important; right: 2.2vw; }
  /* The box sizes to its content (capped) and never scrolls itself: the edit
     outline and its label sit just outside it and must stay visible. Only
     the inner list scrolls, and only vertically. */
  .recent {
    display: flex;
    flex-direction: column;
    max-height: min(480px, 44vh);
    min-height: 150px;
    overflow: visible;
    position: absolute !important;
    left: 2.2vw;
    top: 50%;
    transform: translateY(-55%);
    width: clamp(230px, 14.5vw, 300px);
    border-radius: 22px;
    padding: 16px 10px 10px;
  }
  .recent .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    scrollbar-width: thin;
    scrollbar-color: rgba(255, 255, 255, 0.22) transparent;
    margin-right: -4px;
    padding-right: 4px;
  }
  .recent h2 {
    flex: none;
  }
  h2 {
    margin: 0 8px 10px;
    font-size: 13px;
    font-weight: 650;
    color: rgba(255, 255, 255, 0.62);
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .recent button {
    width: 100%;
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) auto;
    align-items: center;
    gap: 11px;
    padding: 7px 8px;
    border: 0;
    border-radius: 12px;
    background: transparent;
    text-align: left;
    cursor: pointer;
    transition: background 160ms ease;
  }
  .recent button:hover {
    background: rgba(255, 255, 255, 0.07);
  }
  .recent button.current {
    background: color-mix(in oklab, var(--c1) 22%, rgba(255, 255, 255, 0.05));
    box-shadow: inset 2px 0 0 var(--c1);
  }
  .recent img,
  .ph {
    width: 40px;
    height: 40px;
    border-radius: 8px;
    object-fit: cover;
    background: rgba(255, 255, 255, 0.08);
  }
  .txt {
    display: grid;
    min-width: 0;
  }
  .txt .t,
  .txt .a {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .txt .t {
    font-size: 13.5px;
    font-weight: 600;
  }
  .txt .a {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.55);
  }
  .eq {
    display: flex;
    gap: 2px;
    align-items: end;
    height: 14px;
  }
  /* Full height, squashed with scaleY (GPU work); animating `height` re-laid
     out the page ~30 times a second. */
  .eq i {
    width: 3px;
    height: 14px;
    border-radius: 2px;
    background: var(--c1);
    transform-origin: 50% 100%;
    animation: eq 0.9s steps(9) infinite alternate;
  }
  .eq i:nth-child(2) { animation-delay: -0.3s; }
  .eq i:nth-child(3) { animation-delay: -0.6s; }
  @keyframes eq {
    from { transform: scaleY(0.215); }
    to { transform: scaleY(1); }
  }

  /* ── Dock ─────────────────────────────────────────── */
  .dock {
    justify-self: center;
    width: min(100%, 1180px);
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 10px 12px 10px 10px;
    border-radius: 24px;
  }
  .np {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 230px;
    min-width: 0;
  }
  .np img,
  .np .ph {
    width: 46px;
    height: 46px;
    border-radius: 11px;
    object-fit: cover;
    flex: none;
  }
  .transport {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  button.icon {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border: 0;
    border-radius: 50%;
    background: transparent;
    cursor: pointer;
    transition: background 160ms ease, transform 160ms ease;
  }
  /* Lyrics view button: the middle line stands out when the view is on. */
  .lyr-ic svg .o {
    transition: opacity 0.3s ease;
  }
  .lyr-ic svg .m {
    transition: stroke-width 0.3s ease;
  }
  .lyr-ic.on svg .o {
    opacity: 0.45;
  }
  .lyr-ic.on svg .m {
    stroke-width: 2.6;
  }
  button.icon:hover {
    background: rgba(255, 255, 255, 0.1);
  }
  /* ── Edit layout ─────────────────────────────────── */
  /* The lyrics view has no dragging, only the resize handles. */
  .cinema .grip {
    cursor: default;
  }
  .grip {
    position: absolute;
    inset: -10px;
    z-index: 6;
    border: 1.5px dashed color-mix(in oklab, var(--c1) 70%, white);
    border-radius: 18px;
    background: color-mix(in oklab, var(--c1) 10%, transparent);
    cursor: grab;
    touch-action: none;
  }
  .grip:active {
    cursor: grabbing;
    background: color-mix(in oklab, var(--c1) 18%, transparent);
  }
  .editing .sel,
  .editing .now:has(.sel) {
    z-index: 8 !important;
  }
  .sel > .grip {
    border-style: solid;
    background: color-mix(in oklab, var(--c1) 16%, transparent);
  }
  /* Resize handles: every edge and corner. */
  .rz {
    position: absolute;
    z-index: 1;
    touch-action: none;
  }
  .rz-e,
  .rz-w {
    top: 18%;
    bottom: 18%;
    width: 14px;
    cursor: ew-resize;
  }
  .rz-e {
    right: -7px;
  }
  .rz-w {
    left: -7px;
  }
  .rz-n,
  .rz-s {
    left: 18%;
    right: 18%;
    height: 14px;
    cursor: ns-resize;
  }
  .rz-n {
    top: -7px;
  }
  .rz-s {
    bottom: -7px;
  }
  .rz-nw,
  .rz-ne,
  .rz-sw,
  .rz-se {
    width: 20px;
    height: 20px;
  }
  .rz-nw {
    left: -9px;
    top: -9px;
    cursor: nwse-resize;
  }
  .rz-ne {
    right: -9px;
    top: -9px;
    cursor: nesw-resize;
  }
  .rz-sw {
    left: -9px;
    bottom: -9px;
    cursor: nesw-resize;
  }
  .rz-se {
    right: -9px;
    bottom: -9px;
    cursor: nwse-resize;
  }
  .rz-e::after,
  .rz-w::after,
  .rz-n::after,
  .rz-s::after {
    content: "";
    position: absolute;
    border-radius: 3px;
    background: color-mix(in oklab, var(--c1) 70%, white);
    opacity: 0.8;
  }
  .rz-e::after,
  .rz-w::after {
    top: 50%;
    left: 5px;
    width: 4px;
    height: 34px;
    translate: 0 -50%;
  }
  .rz-n::after,
  .rz-s::after {
    left: 50%;
    top: 5px;
    height: 4px;
    width: 34px;
    translate: -50% 0;
  }
  .rz-nw::after,
  .rz-ne::after,
  .rz-sw::after,
  .rz-se::after {
    content: "";
    position: absolute;
    inset: 3px;
    border: 0 solid color-mix(in oklab, var(--c1) 70%, white);
  }
  .rz-nw::after {
    border-left-width: 3px;
    border-top-width: 3px;
    border-radius: 6px 0 0 0;
  }
  .rz-ne::after {
    border-right-width: 3px;
    border-top-width: 3px;
    border-radius: 0 6px 0 0;
  }
  .rz-sw::after {
    border-left-width: 3px;
    border-bottom-width: 3px;
    border-radius: 0 0 0 6px;
  }
  .rz-se::after {
    border-right-width: 3px;
    border-bottom-width: 3px;
    border-radius: 0 0 6px 0;
  }

  /* ── Your sizes: each block adapts to the box you give it ── */
  .wset {
    container-type: inline-size;
    min-width: 0;
    max-width: none;
  }
  .wset.hset {
    container-type: size;
  }
  /* Clip spill-over, but leave room for the edit outline, its label and the
     resize handles, which sit just outside the block (else a resized block
     can't be grabbed again). */
  .hset {
    max-height: none !important;
    min-height: 0;
    overflow: visible;
  }
  /* Clock: the face scales to fit the box (both ways); date follows. */
  .clock.wset {
    justify-self: center;
  }
  .clock.wset .face {
    width: 100%;
    height: auto;
    max-height: 32vh;
  }
  .clock.wset.hset {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
  }
  .clock.wset.hset .face {
    width: 100%;
    height: auto;
    max-height: calc(100cqh - 3.4em);
    flex: 0 1 auto;
    min-height: 0;
  }
  .clock.wset .date {
    font-size: clamp(10px, min(3.4cqi, 9cqh), 24px);
  }
  /* Album card: the art takes the largest square that fits, caption below. */
  .card.wset.hset {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
  }
  .card.wset.hset .art {
    width: max(40px, min(100cqi, calc(100cqh - 4.6em)));
    height: auto;
    aspect-ratio: 1;
    flex: none;
    -webkit-box-reflect: none;
  }
  .card.wset.hset figcaption {
    margin-top: 0.6em;
    width: max(40px, min(100cqi, calc(100cqh - 4.6em)));
  }
  .card.wset.hset figcaption .t {
    font-size: clamp(11px, min(7cqi, 5cqh), 22px);
  }
  .card.wset.hset figcaption .a {
    font-size: clamp(10px, min(5.5cqi, 4cqh), 17px);
  }
  @container (max-width: 170px) {
    figcaption .a {
      display: none;
    }
  }
  /* Short card: art only, as big as the box allows. */
  @container (max-height: 190px) {
    .card.wset.hset figcaption {
      display: none;
    }
    .card.wset.hset .art {
      width: max(40px, min(100cqi, 100cqh));
    }
  }
  /* Small clock: just the time, filling the box. */
  @container (max-height: 150px) {
    .clock .date,
    .clock .suffix {
      display: none;
    }
    .clock.wset.hset .face {
      max-height: 100cqh;
    }
  }
  /* Lyrics: type size follows the box, whichever side is tighter. */
  .words.wset {
    --flow-size: clamp(12px, 6.2cqi, 84px);
    --line-size: clamp(14px, 8.5cqi, 120px);
  }
  .words.wset.hset {
    --flow-size: clamp(13px, min(6.2cqi, 16cqh), 84px);
    --line-size: clamp(14px, min(8.5cqi, 24cqh), 120px);
  }
  .words.wset :global(.lines) {
    max-width: 100%;
  }
  .words.hset {
    align-content: stretch;
  }
  /* Recently played / Up next: rows shrink, art and second lines tuck away. */
  .recent.hset .list {
    flex: 1;
  }
  @container (max-width: 200px) {
    .recent img,
    .recent .ph {
      width: 30px;
      height: 30px;
    }
    .recent button {
      grid-template-columns: 30px minmax(0, 1fr) auto;
      gap: 8px;
    }
  }
  @container (max-width: 150px) {
    .recent .txt .a {
      display: none;
    }
  }
  /* Dock: as it narrows, the title, progress and search label tuck away. */
  .dock.wset {
    justify-self: center;
  }
  @container (max-width: 980px) {
    .np {
      width: auto;
    }
    .np .txt {
      display: none;
    }
  }
  @container (max-width: 760px) {
    .progress {
      display: none;
    }
  }
  @container (max-width: 560px) {
    .search span {
      display: none;
    }
    .search {
      width: auto;
    }
  }

  .grip span {
    position: absolute;
    z-index: 2;
    top: -12px;
    left: 14px;
    padding: 3px 9px;
    border-radius: 999px;
    background: linear-gradient(135deg, var(--c1), var(--c2));
    font-size: 11.5px;
    font-weight: 700;
    color: #fff;
  }
  .editing .upcoming,
  .editing .recent,
  .editing .card,
  .editing .words,
  .editing .clock,
  .editing .dock {
    position: relative;
  }
  .editing .recent {
    position: absolute !important;
  }
  .editbar {
    position: absolute !important;
    /* Above every block, also the one you grabbed (.sel). */
    z-index: 10 !important;
    top: 2.4vh;
    left: 50%;
    translate: -50% 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 8px 8px 16px;
    border-radius: 999px;
    font-size: 13px;
  }
  .editbar button {
    height: 30px;
    padding: 0 14px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 999px;
    background: transparent;
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }
  /* The wallpaper's style panel (while moving its lyrics and clock). */
  .lookbar {
    position: absolute !important;
    z-index: 10 !important;
    top: 50%;
    right: 2.2vw;
    translate: var(--dx, 0px) calc(-50% + var(--dy, 0px));
    width: min(364px, calc(100vw - 32px));
    max-height: 86vh;
    overflow-y: auto;
    display: grid;
    gap: 16px;
    padding: 16px;
    border-radius: 18px;
    font-size: 13px;
  }
  /* While you drag or resize a block, the bars step aside so you can see it. */
  .editbar,
  .lookbar {
    transition: opacity 180ms ease;
  }
  .moving .editbar,
  .moving .lookbar {
    opacity: 0.12;
    pointer-events: none;
  }
  .lb-head {
    display: flex;
    align-items: center;
    margin: -4px 0 -6px;
    padding: 4px 0;
    font-family: var(--font-display);
    font-size: 14px;
    font-weight: 700;
    cursor: grab;
    user-select: none;
    touch-action: none;
  }
  .lb-head::after,
  .panel :global(.title)::after {
    content: "";
    margin-left: auto;
    width: 14px;
    height: 8px;
    background: radial-gradient(circle, rgba(255, 255, 255, 0.5) 1.1px, transparent 1.5px) 0 0 / 4.67px 4px;
  }
  .panel :global(.title) {
    display: flex;
    align-items: center;
    cursor: grab;
    user-select: none;
    touch-action: none;
  }
  :global(.dragging) .lb-head,
  .panel:global(.dragging) :global(.title) {
    cursor: grabbing;
  }
  .editbar .done {
    border: 0;
    background: linear-gradient(135deg, var(--c1), var(--c2));
  }

  button.icon.on {
    background: linear-gradient(135deg, var(--c1), var(--c2));
    color: #fff;
  }
  button.icon:active {
    transform: scale(0.94);
  }
  button.icon svg,
  .search svg {
    width: 20px;
    height: 20px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .progress {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 120px;
  }
  .progress .time {
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: rgba(255, 255, 255, 0.55);
  }
  .bar {
    flex: 1;
    height: 18px;
    display: flex;
    align-items: center;
    cursor: pointer;
    position: relative;
    touch-action: none;
    user-select: none;
  }
  .bar::before,
  .fill {
    height: 4px;
    border-radius: 2px;
  }
  /* A knob to grab, shown on hover and while dragging. */
  .bar:hover .fill::after,
  .bar.drag .fill::after {
    content: "";
    position: absolute;
    right: -6px;
    top: 50%;
    width: 12px;
    height: 12px;
    translate: 0 -50%;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 0 10px 2px color-mix(in oklab, var(--c1) 70%, transparent);
  }
  .bar.drag {
    cursor: grabbing;
  }
  .bar::before {
    content: "";
    position: absolute;
    inset: 7px 0;
    background: rgba(255, 255, 255, 0.14);
  }
  .fill {
    position: relative;
    background: linear-gradient(90deg, var(--c1), var(--c2));
    box-shadow: 0 0 10px color-mix(in oklab, var(--c1) 70%, transparent);
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 280px;
    height: 42px;
    padding: 0 14px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid rgba(255, 255, 255, 0.06);
    transition: background 160ms ease, border-color 160ms ease;
  }
  .search:focus-within {
    background: rgba(255, 255, 255, 0.11);
    border-color: color-mix(in oklab, var(--c1) 60%, transparent);
  }
  .search svg {
    width: 17px;
    height: 17px;
    opacity: 0.6;
    flex: none;
  }
  .browse { color: rgba(255,255,255,.7); cursor: pointer; text-align:left; }
  .browse.open {
    background: rgba(255, 255, 255, 0.12);
    border-color: color-mix(in oklab, var(--c1) 60%, transparent);
    color: #fff;
  }

  /* ── Search results ───────────────────────────────── */
  .scrim {
    position: absolute !important;
    inset: 0;
    z-index: 2 !important;
  }
  .panel {
    position: absolute !important;
    z-index: 3 !important;
    bottom: calc(3.2vh + 86px);
    border-radius: 24px;
  }
  .panel {
    right: max(4vw, calc(50% - 590px));
    width: 360px;
    padding: 14px 8px 8px;
    /* Where you dragged it (movable.ts). */
    translate: var(--dx, 0px) var(--dy, 0px);
  }
  /* Flowing lyrics need a tall window to scroll through. */
  .words.flowing {
    height: 56vh;
    min-height: 0;
    align-content: stretch;
  }

  .dock.hidden {
    display: none;
  }
  /* Dock off: tucked under the bottom edge, back when you point at it. */
  .dock {
    transition: opacity 260ms ease, transform 320ms cubic-bezier(0.2, 0.85, 0.25, 1);
  }
  .dock.tucked {
    opacity: 0;
    transform: translateY(74%);
  }
  .dock.tucked:hover,
  .dock.tucked:focus-within {
    opacity: 1;
    transform: none;
  }

  /* ── Album looks ──────────────────────────────────── */
  /* Tilt is the base look above. The others stand flat, without the
     mirror, so the caption sits close under them. */
  .card {
    position: relative;
  }
  .art-tilt .art {
    -webkit-box-reflect: below 10px linear-gradient(transparent 68%, rgba(255, 255, 255, 0.16));
  }
  .card:not(.art-tilt) .art {
    transform: none;
  }
  .card:not(.art-tilt) figcaption {
    margin-top: 22px;
  }
  /* Print: the art on a thick white mat, like a photo print. */
  .art-print .art {
    border-radius: 18px;
    background: linear-gradient(160deg, #fbfaf6, #e6e3dc);
    box-shadow:
      0 30px 60px -22px rgba(0, 0, 0, 0.78),
      inset 0 1px 0 rgba(255, 255, 255, 0.9),
      inset 0 -1px 0 rgba(0, 0, 0, 0.12);
  }
  .art-print .art img,
  .art-print .art .art-empty {
    inset: 9%;
    width: 82%;
    height: 82%;
    border-radius: 5px;
    box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.1), 0 1px 4px rgba(0, 0, 0, 0.3);
  }
  .art-print .sheen {
    opacity: 0.45;
  }
  /* Vinyl: the cover is the record. It turns slowly while the song plays
     (slow enough to still see the art), under fine grooves, a centre hole
     and a reflection that stays still while the record turns. */
  .art-vinyl .art {
    border-radius: 50%;
    box-shadow:
      0 28px 56px -20px rgba(0, 0, 0, 0.85),
      0 0 0 1px rgba(255, 255, 255, 0.08),
      0 0 60px -14px color-mix(in oklab, var(--c1) 55%, transparent);
  }
  .art-vinyl .art img,
  .art-vinyl .art .art-empty {
    animation: spin 7s linear infinite;
    animation-play-state: paused;
  }
  .spinning.art-vinyl .art img,
  .spinning.art-vinyl .art .art-empty {
    animation-play-state: running;
  }
  /* Grooves over the art, darker toward the rim, plus the label ring. */
  .art-vinyl .art::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: 1;
    border-radius: 50%;
    background:
      radial-gradient(circle, transparent 0 15%, rgba(0, 0, 0, 0.35) 15.4% 16.2%, transparent 16.6%),
      repeating-radial-gradient(circle, rgba(0, 0, 0, 0.16) 0 1px, transparent 1.5px 3px),
      radial-gradient(circle, transparent 55%, rgba(0, 0, 0, 0.38) 100%);
    pointer-events: none;
  }
  /* The spindle hole. */
  .art-vinyl .art::after {
    content: "";
    position: absolute;
    left: 50%;
    top: 50%;
    z-index: 2;
    width: 5.5%;
    aspect-ratio: 1;
    translate: -50% -50%;
    border-radius: 50%;
    background: #08070c;
    box-shadow: 0 0 0 2px rgba(255, 255, 255, 0.18), inset 0 1px 2px rgba(0, 0, 0, 0.8);
  }
  /* Vinyl's sheen: two soft light wedges that don't turn with the record. */
  .art-vinyl .sheen {
    z-index: 1;
    border-radius: 50%;
    mix-blend-mode: screen;
    background: conic-gradient(
      from 210deg,
      transparent 0 6%,
      rgba(255, 255, 255, 0.16) 12%,
      transparent 19% 51%,
      rgba(255, 255, 255, 0.1) 57%,
      transparent 64%
    );
  }
  @keyframes spin {
    to {
      rotate: 360deg;
    }
  }
  /* Glow: the art floats over a soft light made of itself. */
  .art-glow .art {
    z-index: 1;
    border-radius: 14px;
    box-shadow: 0 18px 44px -16px rgba(0, 0, 0, 0.6);
  }
  .halo {
    position: absolute;
    left: 0;
    top: 0;
    width: 100%;
    aspect-ratio: 1;
    object-fit: cover;
    border-radius: 30%;
    /* Softer and kept round the cover: it used to spill over the song's
       name below and wash it out. */
    filter: blur(40px) saturate(1.6) brightness(1.1);
    opacity: 0.6;
    transform: scale(1.12);
    pointer-events: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .art-vinyl .art img,
    .art-vinyl .art .art-empty {
      animation: none;
    }
  }

  /* ── Dock looks ───────────────────────────────────── */
  /* The three groups only matter to Islands; elsewhere they vanish. */
  .dock .seg {
    display: contents;
  }
  /* Pill: a compact capsule; the progress is a hairline along its foot. */
  .dock-pill {
    position: relative;
    width: auto;
    max-width: min(100%, 780px);
    gap: 12px;
    padding: 7px 8px 7px 7px;
    border-radius: 999px;
  }
  .dock-pill .np {
    width: auto;
    max-width: 240px;
  }
  /* The Pill is compact by design: its title and hairline stay at any
     width (the Bar's narrow-dock rules would hide them below 980 px). */
  .dock-pill .np .txt {
    display: grid;
    min-width: 110px;
  }
  .dock-pill .progress {
    display: flex;
  }
  .dock-pill .np img,
  .dock-pill .np .ph {
    width: 40px;
    height: 40px;
    border-radius: 50%;
  }
  .dock-pill .progress {
    position: absolute;
    left: 28px;
    right: 28px;
    bottom: 0;
    min-width: 0;
  }
  .dock-pill .progress .time {
    display: none;
  }
  .dock-pill .bar {
    height: 6px;
  }
  /* The hairline is thin: a taller, invisible area to grab it by. */
  .dock-pill .bar::after {
    content: "";
    position: absolute;
    inset: -8px 0;
  }
  .dock-pill .bar::before {
    inset: 2px 0;
    height: auto;
  }
  .dock-pill .fill {
    height: 2px;
  }
  .dock-pill .search {
    width: 40px;
    height: 40px;
    padding: 0;
    justify-content: center;
    border-radius: 50%;
  }
  .dock-pill .search span {
    display: none;
  }
  /* Islands: three pieces of glass floating apart. */
  .dock-islands.glass {
    background: none;
    border-color: transparent;
    backdrop-filter: none;
    box-shadow: none;
    padding: 0;
    gap: 14px;
  }
  .dock-islands .seg {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 9px 12px 9px 9px;
    border-radius: 22px;
    background: var(--glass);
    border: 1px solid var(--glass-line);
    backdrop-filter: blur(28px) saturate(1.5);
    box-shadow: 0 24px 60px -20px rgba(0, 0, 0, 0.6), inset 0 1px 0 rgba(255, 255, 255, 0.06);
  }
  .dock-islands .seg-play {
    flex: 1;
    min-width: 0;
    padding-left: 12px;
  }
  .dock-islands .seg-tools {
    padding: 9px;
  }
  /* Line: next to nothing. A glowing line across the foot of the screen,
     the song and the controls above it, quiet until you point at them. */
  .dock-line.glass {
    background: none;
    border-color: transparent;
    backdrop-filter: none;
    box-shadow: none;
    width: 100%;
    max-width: none;
    padding: 0 0 10px;
    position: relative;
    opacity: 0.62;
    transition: opacity 260ms ease;
  }
  .dock-line:hover,
  .dock-line:focus-within {
    opacity: 1;
  }
  .dock-line .np img,
  .dock-line .np .ph {
    width: 34px;
    height: 34px;
    border-radius: 8px;
  }
  .dock-line .progress {
    position: absolute;
    left: 0;
    right: 0;
    bottom: -6px;
  }
  .dock-line .progress .time {
    display: none;
  }
  .dock-line .bar::before {
    inset: 8px 0;
    height: auto;
    background: rgba(255, 255, 255, 0.1);
  }
  .dock-line .fill {
    height: 2px;
    box-shadow: 0 0 14px color-mix(in oklab, var(--c1) 90%, transparent);
  }
  .dock-line .fill::after {
    content: "";
    position: absolute;
    right: -3px;
    top: 50%;
    width: 7px;
    height: 7px;
    translate: 0 -50%;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 0 12px 3px color-mix(in oklab, var(--c1) 80%, white);
  }
  .dock-line .search {
    margin-left: auto;
    background: none;
    border-color: transparent;
  }

  /* Orb: just the cover in a progress ring; it opens into the controls when pointed at. */
  .dock-orb {
    width: auto;
    max-width: 100%;
    padding: 8px;
    gap: 0;
    border-radius: 999px;
    position: relative;
  }
  .dock-orb .np {
    width: auto;
    gap: 0;
  }
  /* A wider hover range: an invisible margin around the orb counts as pointing at it. */
  .dock-orb::before {
    content: "";
    position: absolute;
    inset: -28px;
    border-radius: 999px;
    /* Behind the buttons: without this it sat on top of them and took their clicks. */
    z-index: -1;
  }
  .orbart {
    position: relative;
    width: var(--orb, 60px);
    height: var(--orb, 60px);
    flex: none;
    display: grid;
    place-items: center;
  }
  .dock-orb .orbart img,
  .dock-orb .orbart .ph {
    width: 73%;
    height: 73%;
    border-radius: 50%;
  }
  .orbart svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    rotate: -90deg;
    overflow: visible;
  }
  .orbart .trk {
    stroke: rgba(255, 255, 255, 0.16);
    stroke-width: 3.2;
  }
  .orbart .arc {
    stroke: url(#ob-ink);
    stroke-width: 3.6;
    transition: stroke-dasharray 0.6s linear;
  }
  .dock-orb .np .txt,
  .dock-orb .seg-play,
  .dock-orb .seg-tools {
    display: flex;
    max-width: 0;
    margin-left: 0;
    opacity: 0;
    overflow: hidden;
    white-space: nowrap;
    transition: max-width 0.45s cubic-bezier(0.3, 0.8, 0.2, 1), margin 0.45s cubic-bezier(0.3, 0.8, 0.2, 1), opacity 0.25s ease;
    pointer-events: none;
  }
  .dock-orb .np .txt {
    display: grid;
  }
  .dock-orb:is(.open, :focus-within, .keep) .np .txt {
    max-width: 240px;
    margin-left: 12px;
    opacity: 1;
    pointer-events: auto;
    transition-delay: 0s, 0s, 0.15s;
  }
  .dock-orb:is(.open, :focus-within, .keep) .seg-play {
    max-width: 560px;
    margin-left: 14px;
    opacity: 1;
    pointer-events: auto;
    transition-delay: 0s, 0s, 0.15s;
  }
  .dock-orb:is(.open, :focus-within, .keep) .seg-tools {
    max-width: 420px;
    margin-left: 10px;
    opacity: 1;
    pointer-events: auto;
    transition-delay: 0s, 0s, 0.15s;
  }
  /* Ticker: a slim strip, the title scrolling, the progress along its top edge. */
  .dock-ticker {
    position: relative;
    gap: 14px;
    padding: 8px 14px 8px 8px;
    border-radius: 16px;
  }
  .dock-ticker .np {
    flex: 1;
    width: auto;
    max-width: 460px;
  }
  /* Resized: the strip fills the width, the cover and title grow with the height. */
  .dock-ticker.wset .np {
    max-width: none;
  }
  .dock-ticker.hset .np img,
  .dock-ticker.hset .np .ph {
    width: calc(var(--dh) - 16px);
    height: calc(var(--dh) - 16px);
    border-radius: calc(var(--dh) * 0.2);
  }
  .dock-ticker.hset .run {
    font-size: max(12px, calc(var(--dh) * 0.28));
  }
  .dock-ticker .np .txt {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .dock-ticker .win {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    mask-image: linear-gradient(90deg, transparent, #000 6%, #000 92%, transparent);
  }
  .dock-ticker .run {
    display: inline-flex;
    white-space: nowrap;
    font-size: 14.5px;
    font-weight: 650;
    animation: dock-run 16s linear infinite;
  }
  .dock-ticker .run b {
    padding-right: 44px;
    font-weight: 650;
  }
  .dock-ticker .run b span {
    color: rgba(255, 255, 255, 0.55);
    font-weight: 500;
  }
  @keyframes dock-run {
    to {
      transform: translateX(-50%);
    }
  }
  .dock-ticker .progress {
    position: absolute;
    left: 10px;
    right: 10px;
    top: 0;
    min-width: 0;
    gap: 0;
  }
  .dock-ticker .progress .time {
    display: none;
  }
  /* The line sits 7px down so its knob (12px) is whole, not cut by the top edge. */
  .dock-ticker .bar {
    height: 16px;
    align-items: flex-start;
  }
  .dock-ticker .bar::before {
    inset: 7px 0 auto;
    height: 3px;
    border-radius: 2px;
  }
  .dock-ticker .fill {
    margin-top: 7px;
    height: 3px;
    border-radius: 2px;
  }
  .dock-ticker .search {
    margin-left: auto;
  }
  /* Wave: the progress bar is a waveform; played bars light up. */
  .dock-wave .bar {
    height: 40px;
  }
  .dock-wave .bar::before,
  .dock-wave .fill {
    display: none;
  }
  .wv {
    position: relative;
    display: block;
    width: 100%;
    height: 34px;
  }
  .wv .bars {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .wv .bars i {
    flex: 1;
    min-width: 0;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.22);
  }
  .wv .bars.on i {
    background: linear-gradient(180deg, color-mix(in oklab, var(--c1) 80%, white), var(--c2));
  }
  .wv .bars.on {
    clip-path: inset(0 calc(100% - var(--p)) 0 0);
  }
  @media (prefers-reduced-motion: reduce) {
    .dock-ticker .run {
      animation: none;
    }
  }
  /* The newer album looks take a little more room under them. */
  .card.art-cassette figcaption,
  .card.art-stack figcaption {
    margin-top: 30px;
  }
  .card.art-cd figcaption {
    margin-top: 26px;
  }
  .card.art-polaroid figcaption {
    margin-top: 46px;
  }
  .card.wset.hset :global(.alook) {
    width: max(40px, min(100cqi, calc(100cqh - 4.6em)));
    flex: none;
  }

  /* Clock looks */
  .clock.solid .face text {
    fill: url(#clock-ink);
    stroke: none;
    font-weight: 640;
  }
  .clock.minimal .face {
    height: clamp(90px, 15vh, 230px);
    filter: drop-shadow(0 4px 24px rgba(0, 0, 0, 0.45));
  }
  .clock.minimal .face text {
    fill: rgba(255, 255, 255, 0.94);
    stroke: none;
    font-weight: 200;
    font-stretch: 100%;
    letter-spacing: 0;
  }

  /* ── Full screen: lyrics on the left, art on the right, info in the corner ── */
  .poster {
    inset: 0 0 0 auto !important;
    width: 64vw;
    height: 100%;
    object-fit: cover;
    filter: brightness(0.62) saturate(1.15);
    -webkit-mask-image: linear-gradient(90deg, transparent 0, #000 42%);
    mask-image: linear-gradient(90deg, transparent 0, #000 42%);
  }
  .cinema .wash {
    opacity: 0.55;
  }
  .cinema .veil {
    background:
      linear-gradient(90deg, rgba(3, 2, 8, 0.78) 0, rgba(3, 2, 8, 0.35) 55%, rgba(3, 2, 8, 0.15) 100%),
      linear-gradient(0deg, rgba(3, 2, 8, 0.7), transparent 40%);
  }
  .cinema {
    padding: 6vh 4vw;
    grid-template-rows: minmax(0, 1fr);
  }
  .cinema .clock,
  .cinema .upcoming,
  .cinema .recent,
  .cinema .card {
    display: none !important;
  }
  .cinema .now,
  .cinema.has-recent .now {
    align-self: stretch;
    justify-self: start;
    width: 58vw;
    grid-template-columns: minmax(0, 1fr);
    padding-left: 0;
    padding-right: 0;
  }
  .cinema .words,
  .cinema .words.flowing {
    height: 88vh;
    align-content: center;
  }
  .cinema .words.flowing {
    align-content: stretch;
  }
  .cinema .panel {
    top: calc(3vh + 50px);
    bottom: auto;
    right: 2.4vw;
  }
  .cinema .words :global(.fl) {
    --flow-size: clamp(30px, 3.1vw, 72px);
  }
  .toolbar {
    position: absolute !important;
    top: 3vh;
    right: 2.4vw;
    display: flex;
    gap: 6px;
    z-index: 4 !important;
  }
  .toolbar .icon {
    background: rgba(255, 255, 255, 0.08);
  }
  .toolbar .seg {
    display: flex;
    gap: 2px;
    padding: 2px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.06);
  }
  .toolbar .seg .icon {
    background: transparent;
  }
  .toolbar .seg .icon.on {
    background: linear-gradient(135deg, var(--c1), var(--c2));
  }
  .txt-btn {
    height: 34px;
    padding: 0 12px;
    border: 0;
    border-radius: 999px;
    background: transparent;
    font-size: 12.5px;
    font-weight: 600;
    color: rgba(255, 255, 255, 0.75);
    cursor: pointer;
  }
  .txt-btn.on {
    background: linear-gradient(135deg, var(--c1), var(--c2));
    color: #fff;
  }

  /* Lyrics view: which side the lyrics sit on (art and info take the other). */
  .cinema.side-center .now {
    justify-self: center;
    width: min(70vw, 1100px);
  }
  .cinema.side-center .words :global(.lines),
  .cinema.side-center .words :global(.fl) {
    text-align: center;
    transform-origin: center center;
  }
  .cinema.side-right .now {
    justify-self: end;
  }
  .cinema.side-right .words :global(.fl) {
    text-align: right;
    transform-origin: right center;
  }
  .cinema.side-right .poster {
    inset: 0 auto 0 0 !important;
    -webkit-mask-image: linear-gradient(270deg, transparent 0, #000 42%);
    mask-image: linear-gradient(270deg, transparent 0, #000 42%);
  }
  .cinema.side-right .veil {
    background:
      linear-gradient(270deg, rgba(3, 2, 8, 0.78) 0, rgba(3, 2, 8, 0.35) 55%, rgba(3, 2, 8, 0.15) 100%),
      linear-gradient(0deg, rgba(3, 2, 8, 0.7), transparent 40%);
  }
  .cinema.side-right .corner {
    right: auto;
    left: 3vw;
    text-align: left;
  }
  /* Lyrics view size: compact (a narrow column of smaller lines) to large. */
  .cinema.size-compact .now {
    width: min(40vw, 640px);
  }
  .cinema.size-compact .words :global(.fl) {
    --flow-size: clamp(20px, 1.9vw, 40px);
  }
  .cinema.size-large .now {
    width: 72vw;
  }
  .cinema.size-large .words :global(.fl) {
    --flow-size: clamp(36px, 4.2vw, 96px);
  }
  /* Lyrics you sized by hand in the lyrics view: the type follows your box. */
  .cinema .words.wset :global(.fl),
  .cinema.size-compact .words.wset :global(.fl),
  .cinema.size-large .words.wset :global(.fl) {
    --flow-size: inherit;
  }
  .corner {
    position: absolute !important;
    right: 3vw;
    bottom: 5vh;
    width: clamp(320px, 24vw, 480px);
    display: grid;
    gap: 6px;
    text-align: right;
  }
  .corner .ct {
    margin: 0;
    font-family: var(--font-display);
    font-size: clamp(22px, 1.8vw, 40px);
    font-weight: 760;
    font-stretch: 88%;
    line-height: 1.05;
  }
  .corner .ca {
    margin: 0 0 10px;
    font-size: clamp(13px, 0.95vw, 18px);
    color: rgba(255, 255, 255, 0.7);
  }
  .corner .times {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: rgba(255, 255, 255, 0.6);
  }
  .corner .transport {
    justify-content: center;
    gap: 14px;
    margin-top: 4px;
  }

  /* ── Portrait screens ─────────────────────────────── */
  @media (max-aspect-ratio: 1/1) {
    .now,
    .has-recent .now,
    .has-upcoming .now {
      grid-template-columns: 1fr;
      justify-items: center;
      text-align: center;
      padding-left: 0;
      padding-right: 0;
      gap: 3vh;
    }
    .card {
      width: clamp(200px, 42vw, 420px);
    }
    figcaption {
      display: none;
    }
    .lines {
      max-width: none;
    }
    .line {
      font-size: clamp(34px, 7.5vw, 90px);
    }
    .after {
      font-size: clamp(18px, 3.2vw, 34px);
    }
    .recent, .upcoming {
      display: none;
    }
    .np {
      display: none;
    }
    .search {
      width: 200px;
    }
  }
</style>
