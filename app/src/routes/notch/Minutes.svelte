<script lang="ts">
  // A minutes picker on one line: a few chips plus a box for your own
  // number ("15 25 50 [ 40 ] min"). Used for the focus length and the break.
  import { untrack } from "svelte";

  let {
    presets,
    max,
    label,
    value = $bindable(),
  }: { presets: number[]; max: number; label: string; value: number } = $props();

  // What's in the box; empty while a chip is picked.
  let own = $state("");
  // A value from outside (the remembered choice) that isn't a chip shows in the box.
  $effect(() => {
    const v = value;
    untrack(() => {
      if (presets.includes(v) && own === "") return;
      if (Number(own) !== v) own = presets.includes(v) ? "" : String(v);
    });
  });
  const bad = $derived(own !== "" && !(Number(own) >= 1 && Number(own) <= max));

  function typed() {
    own = own.replace(/\D/g, "").slice(0, 3);
    const n = Number(own);
    if (own !== "" && n >= 1 && n <= max) value = n;
  }
  function done() {
    // Left empty or out of range: show what's really picked again.
    if (own === "" || bad) own = presets.includes(value) ? "" : String(value);
  }
</script>

<div class="chips" role="radiogroup" aria-label={label}>
  {#each presets as m}
    <button
      role="radio"
      aria-checked={value === m && own === ""}
      onclick={() => {
        own = "";
        value = m;
      }}>{m}</button
    >
  {/each}
  <input
    class:on={own !== "" && !bad}
    class:bad
    type="text"
    inputmode="numeric"
    placeholder="Own"
    title="Type your own, 1 to {max} minutes"
    aria-label="{label}, your own minutes (1 to {max})"
    aria-invalid={bad}
    bind:value={own}
    oninput={typed}
    onblur={done}
    onkeydown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()}
  />
  min
</div>

<style>
  .chips {
    display: flex;
    gap: 5px;
    align-items: center;
    color: var(--mute);
    font-size: 12px;
  }
  .chips button,
  .chips input {
    border: 1px solid rgba(255, 255, 255, 0.08) !important;
    border-radius: 99px;
    padding: 3px 10px;
    font: inherit;
    font-size: 12px;
    color: var(--ink);
    font-variant-numeric: tabular-nums;
  }
  .chips button[aria-checked="true"],
  .chips input.on {
    background: rgba(255, 255, 255, 0.12);
    border-color: rgba(255, 255, 255, 0.3) !important;
  }
  .chips input {
    width: 46px;
    background: transparent;
    text-align: center;
    outline: none;
  }
  input::placeholder {
    color: var(--mute);
  }
  input:focus {
    border-color: color-mix(in oklab, var(--c1) 70%, white) !important;
  }
  input.bad {
    border-color: var(--warn) !important;
  }
</style>
