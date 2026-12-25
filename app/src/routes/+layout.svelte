<script lang="ts">
  import "@fontsource-variable/instrument-sans/standard.css";
  import "@fontsource-variable/bricolage-grotesque/standard.css";
  import { onMount } from "svelte";
  import { theme } from "$lib/theme.svelte";
  let { children } = $props();
  onMount(() => {
    theme.start();
  });
</script>

{@render children()}

<style>
  :global(:root) {
    /* Glowtune tokens. --c1/--c2 are replaced live with the album palette. */
    --c1: #8b7cff;
    --c2: #5ca0ff;
    --ink: #f2eff7;
    --ink-soft: rgba(242, 239, 247, 0.62);
    --ink-faint: rgba(242, 239, 247, 0.38);
    --hairline: rgba(255, 255, 255, 0.08);
    --tint: rgba(20, 17, 28, 0.5);
    --surface: rgba(255, 255, 255, 0.08);
    --accent: #8b7cff;
    --radius: 14px;
    --lyrics-size: 50px;
    --font-ui: "Instrument Sans Variable", "Segoe UI Variable Text", system-ui, sans-serif;
    --font-lyrics: "Bricolage Grotesque Variable", "Segoe UI Variable Display", system-ui, sans-serif;
    /* Glowtune's own fonts, never changed by a theme: the Settings window,
       the update card, and titles that aren't lyrics (headings, the clock).
       A theme's "Interface font" sets --font-ui, its "Lyrics font" sets
       --font-lyrics, and those reach only the player and the lyrics. */
    --font-app: "Instrument Sans Variable", "Segoe UI Variable Text", system-ui, sans-serif;
    --font-display: "Bricolage Grotesque Variable", "Segoe UI Variable Display", system-ui, sans-serif;
    color-scheme: dark;
    font-family: var(--font-ui);
    color: var(--ink);
    -webkit-font-smoothing: antialiased;
    text-rendering: optimizeLegibility;
  }
  /* Windows are transparent: the glass comes from the OS (acrylic). */
  :global(html),
  :global(body) {
    margin: 0;
    height: 100%;
    background: transparent;
    overflow: hidden;
    user-select: none;
  }
  :global(*) {
    box-sizing: border-box;
  }
  /* Liquid glass (Settings → Themes → Window look): Glowtune draws what's
     behind the window, bent at its rim; the page adds the glass's own colour,
     its corners (the same 28px as in liquid.rs) and the light on its edge. */
  :global(:root.liquid .pane) {
    --a: calc(0.88 - 0.56 * var(--see, 0.55));
    --glass-top: color-mix(in oklab, var(--glass, #14111c), #fff 5%);
    /* Anything can be behind it: the quieter text stays readable. */
    --ink-soft: color-mix(in oklab, var(--ink) 80%, transparent);
    --ink-faint: color-mix(in oklab, var(--ink) 60%, transparent);
    position: relative;
    isolation: isolate;
    border-radius: calc(28px / var(--zoom, 1));
    background: linear-gradient(
      170deg,
      rgb(from var(--glass-top) r g b / var(--a)),
      rgb(from var(--glass, #14111c) r g b / calc(var(--a) + 0.06))
    );
    box-shadow:
      inset 0 12px 24px -16px rgba(255, 255, 255, 0.5),
      inset 0 -10px 22px -16px rgba(255, 255, 255, 0.3);
  }
  :global(:root.liquid.album .pane) {
    background: linear-gradient(
      150deg,
      color-mix(in oklab, color-mix(in oklab, var(--c1) 62%, #000) 40%, rgb(from var(--glass-top) r g b / var(--a))),
      color-mix(in oklab, color-mix(in oklab, var(--c2) 62%, #000) 36%, rgb(from var(--glass, #14111c) r g b / var(--a)))
    );
  }
  /* The light a glass edge catches: brightest at the top left, a second one across. */
  :global(:root.liquid .pane::after) {
    content: "";
    position: absolute;
    inset: 0;
    z-index: 5;
    border-radius: inherit;
    padding: 1.6px;
    pointer-events: none;
    background: conic-gradient(
      from 300deg,
      #ffffffe0,
      #ffffff66 60deg,
      #ffffff1f 120deg,
      #ffffffa8 190deg,
      #ffffff40 250deg,
      #ffffff1a 310deg,
      #ffffffe0
    );
    mask:
      linear-gradient(#000 0 0) content-box exclude,
      linear-gradient(#000 0 0);
  }
  :global(button) {
    font: inherit;
    color: inherit;
  }
  :global(:focus-visible) {
    outline: 2px solid var(--c1);
    outline-offset: 2px;
  }
  /* Slim scrollbars that sit on the glass instead of a grey gutter. */
  :global(::-webkit-scrollbar) {
    width: 10px;
  }
  :global(::-webkit-scrollbar-track) {
    background: transparent;
  }
  :global(::-webkit-scrollbar-thumb) {
    border: 3px solid transparent;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.16) padding-box;
  }
  :global(::-webkit-scrollbar-thumb:hover) {
    background: rgba(255, 255, 255, 0.28) padding-box;
  }
  :global(input[type="range"]) {
    appearance: none;
    height: 20px;
    background: transparent;
    accent-color: var(--c1);
  }
  :global(input[type="range"]::-webkit-slider-runnable-track) {
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(90deg, var(--c1), var(--c2));
  }
  :global(input[type="range"]::-webkit-slider-thumb) {
    appearance: none;
    width: 16px;
    height: 16px;
    margin-top: -6px;
    border-radius: 50%;
    background: var(--ink);
    box-shadow:
      0 0 0 3px rgba(0, 0, 0, 0.25),
      0 0 12px var(--c1);
  }
  @media (prefers-reduced-motion: reduce) {
    :global(*) {
      animation-duration: 1ms !important;
      transition-duration: 1ms !important;
    }
  }
</style>
