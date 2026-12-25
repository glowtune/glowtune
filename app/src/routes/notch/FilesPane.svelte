<script lang="ts">
  import { untrack } from "svelte";
  // The Files tab: what you dropped on the notch. Pick some and ask an AI about
  // them, drag them out (a copy lands there), or open, copy, show one in its
  // folder.
  import AskBox from "./AskBox.svelte";
  import { ask, kindOfKept } from "./ask.svelte";
  import { shelf, type Kept } from "./shelf.svelte";
  import { KIND_COLOR, sizeOf, tagOf } from "./files";

  let { shown, fresh, onaway }: { shown: boolean; /** Just dropped. */ fresh: string[]; onaway: () => void } = $props();

  // The tab opens: is everything still there?
  $effect(() => {
    if (shown) shelf.look();
  });
  const here = $derived(shelf.files.filter((f) => !f.gone).map((f) => f.path));
  const picked = $derived(ask.things.map((f) => f.path));
  $effect(() => {
    const there = here;
    untrack(() => ask.tidy(there));
  });
  // The newest are at the front.
  let row: HTMLElement | undefined = $state();
  $effect(() => {
    if (fresh.length) row?.scrollTo({ left: 0 });
  });

  // Clearing also deletes what only we have, so it asks once.
  let sure = $state(false);
  let sureTimer: ReturnType<typeof setTimeout> | undefined;
  const ours = $derived(shelf.files.some((f) => f.link || f.text != null || /[\\/]kept[\\/]\d+[\\/][^\\/]+$/.test(f.path)));
  function clearAll() {
    clearTimeout(sureTimer);
    if (ours && !sure) {
      sure = true;
      sureTimer = setTimeout(() => (sure = false), 3000);
      return;
    }
    sure = false;
    shelf.remove();
  }

  function flip(e: MouseEvent | KeyboardEvent, f: Kept) {
    if (f.gone || (e.target as HTMLElement).closest("button")) return;
    if (e instanceof KeyboardEvent) {
      if (e.key !== "Enter" && e.key !== " ") return;
      e.preventDefault();
    }
    ask.toggle(f.path);
  }
  const about = (f: Kept) => (f.gone ? "Not there any more" : f.link ? new URL(f.link).hostname.replace(/^www\./, "") : f.text != null ? "Text" : f.folder ? "Folder" : sizeOf(f.size));
  let copied = $state(false);
  async function copyPicked() {
    await shelf.copy(picked).catch(() => {});
    copied = true;
    setTimeout(() => (copied = false), 1200);
  }

  let note = $state<{ path: string; text: string } | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  function say(path: string, text: string) {
    note = { path, text };
    clearTimeout(timer);
    timer = setTimeout(() => (note = null), 1800);
  }
  const doing = (path: string, what: Promise<unknown>, done = "") =>
    what.then(() => done && say(path, done)).catch((e) => say(path, String(e)));

  let out = $state(false);
  /** Windows does the dragging: the page only says when. */
  async function drag(e: DragEvent, paths: string[]) {
    e.preventDefault();
    if (out || !paths.length) return;
    out = true;
    await shelf.drag(paths).catch((err) => say(paths[0], String(err)));
    out = false;
  }

  /** Windows' own preview over the plain sheet, if it has one. */
  function picture(cv: HTMLCanvasElement, f: Kept) {
    if (!f.gone && !f.folder && !f.link && f.text == null) shelf.picture(f.path, cv).then((ok) => cv.classList.toggle("on", ok));
  }

  /** A mouse wheel scrolls sideways. */
  function wheel(e: WheelEvent) {
    const row = e.currentTarget as HTMLElement;
    if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) row.scrollLeft += e.deltaY;
  }
</script>

{#if !shelf.files.length}
  <p class="none">See something you'll want later? <b>Drag it here</b>: a picture, a link, some text or a file. Pick a few whenever you're ready and ask AI about them together, or drag them into any app.</p>
{:else}
  <div class="files" class:picking={picked.length > 0} role="list" bind:this={row} onwheel={wheel}>
    {#each shelf.files as f (f.path)}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div
        class="file"
        class:gone={f.gone}
        class:on={picked.includes(f.path)}
        class:new={fresh.includes(f.path)}
        role="listitem"
        tabindex={f.gone ? -1 : 0}
        aria-label="{f.name}{picked.includes(f.path) ? ', picked' : ''}"
        title={f.gone ? "It was moved, deleted, or its drive isn't connected" : `${f.link ?? f.name}: click to pick it, drag it where you need it`}
        draggable={!f.gone}
        onclick={(e) => flip(e, f)}
        onkeydown={(e) => flip(e, f)}
        ondragstart={(e) => drag(e, picked.includes(f.path) ? picked : [f.path])}
      >
        <div class="pic" class:words={f.text != null} style:--k={KIND_COLOR[kindOfKept(f)]}>
          {#if f.text != null}
            {f.text}
          {:else if f.link}
            <svg class="chain" viewBox="0 0 24 24"><path d="M10 14a4 4 0 0 0 6 0l3-3a4 4 0 0 0-6-6l-1 1M14 10a4 4 0 0 0-6 0l-3 3a4 4 0 0 0 6 6l1-1" /></svg>
          {:else}
            <span class="page" class:dir={f.folder}><b>{tagOf(f)}</b></span>
            <canvas use:picture={f}></canvas>
          {/if}
          {#if !f.gone}
            <span class="tick" aria-hidden="true">✓</span>
            <div class="do">
              <button aria-label="Open {f.name}" title="Open" onclick={() => doing(f.path, shelf.open(f.path))}>
                <svg viewBox="0 0 24 24"><path d="M14 5h5v5M19 5l-8 8M10 6H6v12h12v-4" /></svg>
              </button>
              <button aria-label="Copy {f.name}" title="Copy" onclick={() => doing(f.path, shelf.copy([f.path]), "Copied")}>
                <svg viewBox="0 0 24 24"><path d="M9 9h10v10H9zM5 15V5h10" /></svg>
              </button>
              {#if !f.link && f.text == null}
                <button aria-label="Show {f.name} in its folder" title="Show in folder" onclick={() => doing(f.path, shelf.open(f.path, true))}>
                  <svg viewBox="0 0 24 24"><path d="M4 7h6l2 2h8v10H4z" /></svg>
                </button>
              {/if}
            </div>
          {/if}
          <button class="x" aria-label="Take {f.name} off the list" title="Take it off the list (a file of yours stays where it is)" onclick={() => shelf.remove([f.path])}>×</button>
        </div>
        <p>{f.name}</p>
        <small>{note?.path === f.path ? note.text : about(f)}</small>
      </div>
    {/each}
    <div class="more">
      <span>Click to pick, or drag into any app</span>
      {#if here.length > 1}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <span class="all" draggable="true" title="Drag this to take them all" ondragstart={(e) => drag(e, here)}>Drag all {here.length}</span>
      {/if}
      <button onclick={clearAll} title="Your files stay where they are">{sure ? "Sure? Clear it" : "Clear the list"}</button>
    </div>
  </div>
  {#if ask.on && picked.length}
    <AskBox {onaway} />
  {:else if picked.length}
    <div class="acts">
      <button class="main" onclick={() => ask.open()}>{picked.length > 1 ? `Ask AI about these ${picked.length}` : "Ask AI about it"}</button>
      <button onclick={copyPicked}>{copied ? "Copied" : "Copy"}</button>
      <button onclick={() => shelf.remove(picked)}>Remove</button>
      {#if picked.length < here.length}<button onclick={() => (ask.picked = here)}>Pick all {here.length}</button>{/if}
      <button class="quiet" onclick={ask.clear}>Clear selection</button>
    </div>
  {/if}
{/if}

<style>
  .none {
    margin: 30px 10px;
    color: var(--mute);
    font-size: 13px;
  }
  .none b {
    color: var(--ink);
    font-weight: 600;
  }
  .files {
    display: flex;
    gap: 10px;
    height: 118px;
    overflow: auto hidden;
    scrollbar-width: none;
    border-radius: 16px;
  }
  .file,
  .more {
    flex: none;
    box-sizing: border-box;
    width: 128px;
    padding: 8px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.09);
    font-size: 12.5px;
  }
  .file {
    cursor: grab;
  }
  .file:hover {
    background: rgba(255, 255, 255, 0.13);
  }
  .file:focus-visible {
    outline: 2px solid rgba(255, 255, 255, 0.6);
    outline-offset: -2px;
  }
  .file.on {
    background: rgba(255, 255, 255, 0.17);
    box-shadow: inset 0 0 0 2px var(--ink);
  }
  .file.new {
    animation: arrive 0.5s cubic-bezier(0.2, 1.5, 0.4, 1);
  }
  @keyframes arrive {
    from {
      transform: scale(0.6);
      opacity: 0;
    }
  }
  .pic.words {
    place-items: start;
    padding: 7px 9px;
    box-sizing: border-box;
    background: #f4f2f7;
    color: #26232e;
    font-size: 10.5px;
    line-height: 1.3;
    overflow-wrap: anywhere;
  }
  .chain {
    width: 26px;
    fill: none;
    stroke: #cdd9ff;
    stroke-width: 2;
    stroke-linecap: round;
  }
  .tick {
    position: absolute;
    top: 5px;
    left: 5px;
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: rgba(12, 10, 24, 0.72);
    box-shadow: inset 0 0 0 1.5px rgba(255, 255, 255, 0.6);
    color: transparent;
    font-size: 12px;
    opacity: 0;
  }
  .file:hover .tick,
  .picking .tick {
    opacity: 1;
  }
  .file.on .tick {
    background: var(--ink);
    color: #050407;
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 9px;
  }
  .acts button {
    padding: 6px 13px !important;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.12) !important;
    font-size: 12.5px;
  }
  .acts button:hover {
    background: rgba(255, 255, 255, 0.2) !important;
  }
  .acts .main {
    background: rgba(255, 255, 255, 0.92) !important;
    color: #0b0a10 !important;
    font-weight: 600;
  }
  .acts .quiet {
    margin-left: auto;
    background: none !important;
    color: var(--mute) !important;
  }
  @media (prefers-reduced-motion: reduce) {
    .file.new {
      animation: none;
    }
  }
  .file.gone {
    cursor: default;
    opacity: 0.55;
  }
  .file p {
    margin: 7px 2px 0;
    line-height: 1.25;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .file small {
    display: block;
    margin: 0 2px;
    font-size: 11px;
    color: var(--mute);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pic {
    position: relative;
    height: 62px;
    border-radius: 10px;
    overflow: hidden;
    background: color-mix(in oklab, var(--k) 24%, transparent);
    display: grid;
    place-items: center;
  }
  .page {
    position: relative;
    width: 32px;
    height: 41px;
    border-radius: 3px 10px 3px 3px;
    background: #f4f2f7;
    box-shadow: 0 3px 10px rgba(0, 0, 0, 0.35);
  }
  .page.dir {
    width: 46px;
    height: 34px;
    border-radius: 4px 9px 5px 5px;
    background: #f2c766;
  }
  .page b {
    position: absolute;
    left: -5px;
    bottom: 6px;
    padding: 0 4px;
    border-radius: 3px;
    font: 800 8.5px/1.4 "Segoe UI", sans-serif;
    color: #fff;
    background: var(--k);
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0;
    transition: opacity 0.2s;
  }
  canvas:global(.on) {
    opacity: 1;
  }
  .do {
    position: absolute;
    inset: auto 0 0;
    display: flex;
    justify-content: center;
    gap: 4px;
    padding: 5px;
    background: linear-gradient(transparent, rgba(0, 0, 0, 0.6));
    opacity: 0;
    transition: opacity 0.15s;
  }
  .x {
    position: absolute;
    top: 4px;
    right: 4px;
    opacity: 0;
    transition: opacity 0.15s;
    font-size: 15px !important;
    line-height: 1 !important;
  }
  .file:hover .do,
  .file:hover .x,
  .file:has(button:focus-visible) .do,
  .file:has(button:focus-visible) .x {
    opacity: 1;
  }
  .do button,
  .x {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: rgba(12, 10, 18, 0.72) !important;
  }
  .x {
    width: 20px;
    height: 20px;
  }
  .do button:hover,
  .x:hover {
    background: rgba(70, 66, 84, 0.95) !important;
  }
  .do svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .more {
    background: none;
    box-shadow: inset 0 0 0 1.5px rgba(255, 255, 255, 0.17);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 7px;
    color: var(--mute);
    font-size: 12px;
    text-align: center;
  }
  .more .all {
    padding: 4px 12px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.14);
    color: var(--ink);
    cursor: grab;
  }
  .more button {
    font-size: 11.5px;
    text-decoration: underline;
    text-underline-offset: 2px;
    text-decoration-color: rgba(255, 255, 255, 0.25);
  }
  .more button:hover {
    color: var(--ink);
  }
</style>
