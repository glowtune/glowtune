<script lang="ts">
  // Which tool a session belongs to: its logo (or a letter) on a small tile,
  // with the session's own colour in the corner.
  import { LOGOS } from "$lib/agentLogos";
  import { toolName } from "./agents.svelte";

  let { agent, color, state = "" }: { agent: string; color: string; state?: string } = $props();

  // Tools without a logo we can use yet, and your own AI.
  const LETTERS: Record<string, string> = { codex: "Cx", antigravity: "A", ollama: "Ol", llamacpp: "Ll" };
  const logo = $derived(LOGOS[agent]);
  const letters = $derived(LETTERS[agent] ?? (agent in LOGOS ? "" : "◎"));
</script>

<i class="svc {state}" class:own={!logo && !LETTERS[agent]} style:--m={color} title={toolName(agent)}>
  {#if logo}
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d={logo} /></svg>
  {:else}
    {letters}
  {/if}
</i>

<style>
  .svc {
    position: relative;
    width: 18px;
    height: 18px;
    flex: none;
    border-radius: 5px;
    display: grid;
    place-items: center;
    background: rgba(255, 255, 255, 0.09);
    color: var(--ink);
    font: 700 9.5px/1 "Segoe UI Variable Display", "Segoe UI", sans-serif;
    font-style: normal;
    letter-spacing: -0.02em;
  }
  .svc.own {
    background: color-mix(in oklab, #7fe0c4 18%, transparent);
  }
  svg {
    width: 12px;
    height: 12px;
    fill: currentColor;
  }
  .svc::after {
    content: "";
    position: absolute;
    right: -2px;
    bottom: -2px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--m);
    box-shadow: 0 0 0 2px var(--black, #050507);
  }
  .svc.ask::after {
    background: var(--warn, #ffb547);
  }
  .svc.done::after {
    background: var(--ok, #7ee2a8);
  }
</style>
