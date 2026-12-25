<script lang="ts">
  // Drop on Glow: drag something up to the notch and it opens wide; Glow hangs
  // under it and pulls it in like a little black hole. Let go and Glow swallows
  // it: it's kept at once, and the notch opens on its Files tab. While this
  // runs, it draws the notch itself (the page hides its own). With the notch
  // open already there's no show: what's dropped just joins the others.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onFileDrag } from "$lib/fileDrop";
  import { Drop, setDropPalette, type ChipFile, type DropShape, type Look } from "$lib/glow/blackhole";
  import { shelf } from "./shelf.svelte";
  import { KIND_COLOR, kindOf, tagOf, type Kind } from "./files";

  type Rect = { x: number; y: number; w: number; h: number };
  let {
    notchEl,
    restR,
    blocked,
    palette,
    onactive,
    onrect,
    opened,
    onkept,
    onover,
  }: {
    notchEl: HTMLElement | undefined;
    restR: number;
    /** An alert or a question is showing: drops wait. */
    blocked: boolean;
    palette: string[];
    onactive: (on: boolean) => void;
    onrect: (r: Rect | null) => void;
    /** The notch is open: nothing to animate. */
    opened: boolean;
    /** These are on the Files tab's list now: show them. */
    onkept: (paths: string[]) => void;
    /** Something is held over the open notch. */
    onover: (on: boolean) => void;
  } = $props();

  type File = { name: string; path: string; size: number; folder: boolean; kind: Kind };
  const chip = (f: File): ChipFile => ({ name: f.name, tag: tagOf(f), col: KIND_COLOR[f.kind] });

  let cv: HTMLCanvasElement | undefined = $state();
  let drop: Drop | undefined;
  let mode = $state<"off" | "rest" | "catch" | "swallow" | "box">("off");
  let files = $state<File[]>([]);
  let shape = $state<DropShape | null>(null);
  let raf = 0;
  let count = $state(1);
  /** Kept, and shown once they're swallowed. */
  let kept: string[] = [];

  $effect(() => {
    setDropPalette(palette[0], palette[1] ?? palette[0], palette[2] ?? palette[1] ?? palette[0]);
  });

  /** The notch as it is now, and where Glow sits in it. */
  function restLook(): Look {
    const W = innerWidth;
    const b = notchEl?.getBoundingClientRect();
    const g = notchEl?.querySelector(".glowc")?.getBoundingClientRect();
    if (!b || !b.width) return { w: 200, h: 34, r: 17, y: 0, gx: W / 2 - 78, gy: 17, R: restR };
    const r = parseFloat(getComputedStyle(notchEl!).borderBottomLeftRadius) || 17;
    return {
      w: b.width,
      h: b.height,
      r,
      y: Math.max(0, b.top),
      gx: g && g.width ? g.left + g.width / 2 : b.left + 22,
      gy: g && g.height ? g.top + g.height * 0.55 : b.top + b.height / 2,
      R: restR,
    };
  }

  let drawn = false;
  function loop(now: number) {
    raf = 0;
    if (!drop) return;
    let going = false;
    try {
      going = drop.frame(now);
    } catch (e) {
      note2("draw failed");
      console.error(e);
    }
    if (!drawn && going) {
      drawn = true;
      note2("drawing");
    }
    shape = drop.shape();
    mode = drop.mode;
    sendShape();
    if (going) raf = requestAnimationFrame(loop);
  }
  function run() {
    if (!raf) raf = requestAnimationFrame(loop);
  }

  let lastRect = "";
  function sendShape() {
    const s = shape;
    if (!s) return;
    const cx = innerWidth / 2;
    const h = Math.max(s.h, s.gy + s.R * 1.6);
    const r = { x: cx - s.w / 2 - 14, y: 0, w: s.w + 28, h };
    const key = [r.x, r.w, r.h].map(Math.round).join(",");
    if (key === lastRect) return;
    lastRect = key;
    onrect(r);
  }

  async function filesOf(paths: string[]): Promise<File[]> {
    const got = await invoke<{ name: string; path: string; size: number; folder: boolean }[]>("drop_files", { paths }).catch(() => []);
    return got.map((f) => ({ ...f, kind: kindOf(f.name, f.folder) }));
  }
  function guess(paths: string[]): File[] {
    return paths.slice(0, 6).map((p) => {
      const name = p.split(/[\\/]/).pop() || p;
      return { name, path: p, size: 0, folder: !name.includes("."), kind: kindOf(name, !name.includes(".")) };
    });
  }

  function start() {
    if (mode === "off") {
      onactive(true);
      lastRect = "";
      mode = "rest";
    }
  }

  const note2 = (what: string) => invoke("drop_note", { what }).catch(() => {});

  /** On the list at once, whatever the show does. Browser things already are. */
  async function keep(paths: string[]) {
    await shelf.add(paths).catch(() => 0);
    await shelf.look();
  }

  async function onDrag(p: { type: string; paths?: string[]; count?: number; position?: { x: number; y: number } }) {
    if (!drop) return;
    if (opened && mode === "off") {
      if (p.type !== "over") onover(p.type === "enter");
      if (p.type === "drop" && p.paths?.length) {
        await keep(p.paths);
        onkept(p.paths);
      }
      return;
    }
    onover(false);
    const dpr = devicePixelRatio || 1;
    const at = p.position ? ([p.position.x / dpr, p.position.y / dpr] as const) : null;
    if (p.type === "enter") {
      // Busy with the last one or an alert: let the drag pass.
      if (blocked || (mode !== "off" && mode !== "rest" && mode !== "catch")) {
        note2(blocked ? "enter skipped: notch busy" : `enter skipped: ${mode}`);
        return;
      }
      const paths = p.paths ?? [];
      if (!paths.length && !p.count) {
        note2("enter skipped: no files");
        return;
      }
      note2("enter: catching");
      // The browser hands over names only at the drop; until then, stand-ins.
      files = paths.length
        ? guess(paths)
        : Array.from({ length: Math.min(p.count ?? 1, 6) }, () => ({ name: "File", path: "", size: 0, folder: false, kind: kindOf("x.bin", false) }));
      count = Math.max(1, p.count ?? paths.length);
      start();
      drop.begin(restLook(), files.map(chip));
      if (at) drop.over(at[0], at[1]);
      run();
      if (paths.length)
        filesOf(paths).then((f) => {
          if (f.length && (mode === "catch" || mode === "rest")) files = f;
        });
    } else if (p.type === "over" && at && mode === "catch") {
      drop.over(at[0], at[1]);
    } else if (p.type === "leave" && mode === "catch") {
      drop.leave();
    } else if (p.type === "drop" && p.paths?.length) {
      const paths = p.paths;
      await keep(paths);
      // The show was over already (the drag had left): only the tab.
      if (!at || (mode !== "catch" && mode !== "rest")) {
        kept.push(...paths);
        if (mode === "off") show();
        return;
      }
      swallow(paths, at[0], at[1], await filesOf(paths));
    } else if (p.type === "drop") {
      // Nothing we can keep came with it.
      note2("nothing in it");
      drop.leave();
      run();
    }
  }

  function swallow(paths: string[], x: number, y: number, got: File[]) {
    if (!drop) return;
    if (got.length) files = got;
    kept = [...kept, ...paths];
    // The show ended while they were being saved: only the tab.
    if (drop.mode === "off") {
      show();
      return;
    }
    drop.to = openLook();
    drop.drop(x, y, files.map(chip));
    run();
  }
  /** The notch open on its Files tab (.open.low), Glow in its corner. */
  function openLook(): Look {
    const y = Math.max(0, notchEl?.getBoundingClientRect().top ?? 0);
    return { w: 610, h: 182, r: 28, y, gx: innerWidth / 2 - 305 + 38, gy: y + 24, R: 8.6 };
  }
  function show() {
    const paths = kept;
    kept = [];
    if (paths.length) onkept(paths);
  }

  // Files dropped on Glow on the desktop: they fly up into the notch.
  async function dropInto(paths: string[]) {
    if (!drop || blocked) return;
    await keep(paths);
    if (opened && mode === "off") {
      onkept(paths);
      return;
    }
    const f = await filesOf(paths);
    if (!f.length || !drop) return;
    files = f;
    start();
    drop.begin(restLook(), files.map(chip));
    swallow(paths, innerWidth / 2, 320, f);
  }

  onMount(() => {
    drop = new Drop(cv!, {
      kept: show,
      rest: () => {
        mode = "off";
        shape = null;
        files = [];
        if (drop) drop.to = null;
        onrect(null);
        onactive(false);
      },
    });
    const offs = [
      // Our own drop handler's events (the browser's own one turns files away).
      onFileDrag((e) => onDrag(e)),
      listen<string[]>("drop-into", (e) => dropInto(e.payload)),
    ];
    return () => {
      cancelAnimationFrame(raf);
      offs.forEach((o) => o.then((f) => f()));
    };
  });

  const s = $derived(shape);
</script>

<div class="drop" class:on={mode !== "off"}>
  {#if s}
    <div
      class="shape"
      class:glowing={s.mode === "catch" || s.mode === "swallow"}
      style:width="{s.w}px"
      style:height="{s.h}px"
      style:top="{s.y}px"
      style:border-radius="{s.y > 1 ? `${s.r}px` : `0 0 ${s.r}px ${s.r}px`}"
      style:--bh={s.bh}
      style:--ears={Math.max(0, 1 - s.y / 6)}
    ></div>
  {/if}
  <canvas bind:this={cv} aria-hidden="true"></canvas>
  {#if s}
    <div class="views" style:width="{s.w}px" style:height="{s.h}px">
      <div class="view v-catch" style:opacity={s.a.catch.toFixed(3)} aria-live="polite">
        <div>
          <h2>Let go to keep {count > 1 ? `these ${count}` : "it"}</h2>
          <p>{count > 1 ? "They wait" : "It waits"} in the Files tab</p>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .drop {
    position: absolute;
    inset: 0;
    pointer-events: none;
    display: none;
    z-index: 30;
  }
  .drop.on {
    display: block;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .shape {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    background: var(--black);
    box-shadow:
      0 10px 30px rgba(0, 0, 0, 0.45),
      inset 0 -1px 0 rgba(255, 255, 255, 0.07);
  }
  .shape.glowing {
    box-shadow:
      0 0 0 1.5px color-mix(in oklab, var(--c3) calc(30% + 50% * var(--bh)), transparent),
      0 14px calc(30px + 40px * var(--bh)) color-mix(in oklab, var(--c1) calc(25% + 35% * var(--bh)), transparent);
  }
  .shape::before,
  .shape::after {
    content: "";
    position: absolute;
    top: 0;
    width: 14px;
    height: 14px;
    opacity: var(--ears);
    background: radial-gradient(circle at 0 100%, transparent 13.5px, var(--black) 14px);
  }
  .shape::before {
    left: -14px;
  }
  .shape::after {
    right: -14px;
    transform: scaleX(-1);
  }
  .views {
    position: absolute;
    top: 0;
    left: 50%;
    transform: translateX(-50%);
  }
  .view {
    position: absolute;
    inset: 0;
    opacity: 0;
  }
  .v-catch {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 26px 6px;
  }
  .v-catch h2 {
    margin: 0;
    font: 600 17px/1.2 "Segoe UI Variable Display", "Segoe UI", sans-serif;
  }
  .v-catch p {
    margin: 4px 0 0;
    font-size: 12.5px;
    color: var(--mute);
    max-width: 26ch;
  }
  @media (prefers-reduced-motion: reduce) {
    .shape {
      transition: none;
    }
  }
</style>
