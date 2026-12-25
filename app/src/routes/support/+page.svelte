<script lang="ts">
  // The support card: a glass card in the bottom-right corner, shown by Rust
  // (`support.rs`) on start. The close button unlocks after a countdown;
  // "Don't show this again" works right away.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { np } from "$lib/nowPlaying.svelte";

  const SECONDS = 10;
  let left = $state(SECONDS * 1000);
  const locked = $derived(left > 0);
  const palette = $derived(np.palette);

  onMount(() => {
    np.start();
    const end = Date.now() + SECONDS * 1000;
    const timer = setInterval(() => {
      left = Math.max(0, end - Date.now());
      if (!left) clearInterval(timer);
    }, 100);
    return () => clearInterval(timer);
  });

  function close() {
    if (!locked) invoke("close_support").catch(() => {});
  }
  function never() {
    invoke("support_never").catch(() => {});
  }
  function visit(to: "kofi" | "star") {
    invoke("open_support", { to }).catch(() => {});
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") close();
  }
</script>

<svelte:window onkeydown={onKey} />

<main class="pane" style:--c1={palette[0]} style:--c2={palette[1] ?? palette[0]}>
  <header data-tauri-drag-region>
    <span class="mark" aria-hidden="true">
      <svg viewBox="0 0 24 24"><path d="M12 21s-7.5-4.6-7.5-10.6A4.4 4.4 0 0 1 12 7.3a4.4 4.4 0 0 1 7.5 3.1C19.5 16.4 12 21 12 21z" /></svg>
    </span>
    <div class="titles" data-tauri-drag-region>
      <h1>Enjoying Glowtune?</h1>
      <p>It's free and open source. A coffee or a star helps us keep building it.</p>
    </div>
    <button class="x" disabled={locked} title={locked ? "Close" : "Close (Esc)"} aria-label="Close" onclick={close}>
      {#if locked}
        <svg class="ring" viewBox="0 0 30 30" aria-hidden="true">
          <circle cx="15" cy="15" r="13" style:stroke-dashoffset={81.7 * (1 - left / (SECONDS * 1000))} />
        </svg>
        {Math.ceil(left / 1000)}
      {:else}
        <svg class="cross" viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
      {/if}
    </button>
  </header>

  <div class="actions">
    <button class="primary" onclick={() => visit("kofi")}>☕ Support us on Ko-fi</button>
    <button onclick={() => visit("star")}>⭐ Star us on GitHub</button>
  </div>
  <button class="quiet" onclick={never}>Don't show this again</button>
</main>

<style>
  main {
    font-family: var(--font-app);
    height: 100vh;
    box-sizing: border-box;
    padding: 20px;
    background:
      radial-gradient(120% 90% at 0% 0%, color-mix(in oklab, var(--c1) 26%, transparent), transparent 62%),
      radial-gradient(90% 70% at 100% 100%, color-mix(in oklab, var(--c2) 14%, transparent), transparent 70%),
      var(--tint);
    animation: rise 380ms cubic-bezier(0.2, 0.9, 0.25, 1) both;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(14px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    main {
      animation: none;
    }
  }
  header {
    display: flex;
    gap: 14px;
    align-items: flex-start;
  }
  .mark {
    flex: none;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 14px;
    background: linear-gradient(135deg, var(--c1), var(--c2));
    box-shadow: 0 6px 22px color-mix(in oklab, var(--c1) 45%, transparent);
  }
  .mark svg {
    width: 22px;
    height: 22px;
    fill: #fff;
  }
  .titles {
    flex: 1;
    min-width: 0;
  }
  h1 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 20px;
    font-weight: 740;
    font-stretch: 90%;
    line-height: 1.2;
  }
  p {
    margin: 5px 0 0;
    font-size: 13px;
    line-height: 18px;
    color: var(--ink-soft);
  }
  button {
    border: 1px solid var(--hairline);
    border-radius: calc(var(--radius) * 0.7);
    background: rgba(255, 255, 255, 0.07);
    font: inherit;
    font-size: 13px;
    color: inherit;
    cursor: pointer;
  }
  button:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.12);
  }
  button:focus-visible {
    outline: 2px solid color-mix(in oklab, var(--c1) 70%, #fff);
    outline-offset: 2px;
  }
  .x {
    position: relative;
    flex: none;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: transparent;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .x:disabled {
    cursor: default;
    color: var(--ink-faint);
  }
  .ring {
    position: absolute;
    inset: 0;
    width: 30px;
    height: 30px;
    transform: rotate(-90deg);
    fill: none;
    stroke: var(--c1);
    stroke-width: 2;
    stroke-dasharray: 81.7;
  }
  .cross {
    width: 15px;
    height: 15px;
    fill: none;
    stroke: var(--ink-soft);
    stroke-width: 2;
    stroke-linecap: round;
  }
  .actions {
    display: grid;
    gap: 8px;
    margin-top: 18px;
  }
  .actions button {
    height: 38px;
    font-weight: 620;
  }
  .actions .primary,
  .actions .primary:hover {
    border-color: transparent;
    background: linear-gradient(135deg, var(--c1), color-mix(in oklab, var(--c2) 80%, var(--c1)));
    color: #fff;
  }
  .actions .primary:hover {
    filter: brightness(1.1);
  }
  .quiet {
    display: block;
    margin: 12px auto 0;
    border: 0;
    background: none;
    color: var(--ink-faint);
    font-size: 12.5px;
  }
  .quiet:hover:not(:disabled) {
    background: none;
    color: var(--ink-soft);
    text-decoration: underline;
  }
</style>
