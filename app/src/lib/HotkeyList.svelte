<!--
  Settings → Hotkeys: the built-in Ctrl+Alt keys, plus a second key of your
  own for any of them. The built-in key always stays; yours works as well.
  While a key is being recorded every hotkey is off (hotkey_hold), so the
  keys pressed reach this window instead of playing or pausing the music.
-->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  type Hotkey = {
    id: string;
    keys: string[];
    label: string;
    ok: boolean;
    note: string | null;
    extra: string[] | null;
    extraNote: string | null;
  };

  let { on }: { on: boolean } = $props();

  let hotkeys = $state<Hotkey[]>([]);
  let recording = $state<string | null>(null);
  let problem = $state("");
  let presetsOpen = $state(false);

  const isPreset = (k: Hotkey) => /^preset\d$/.test(k.id);
  const main = $derived(hotkeys.filter((k) => !isPreset(k)));
  const presets = $derived(hotkeys.filter(isPreset));
  const presetsOwn = $derived(presets.filter((k) => k.extra).length);
  const presetsNote = $derived(on ? presets.find((k) => k.note)?.note ?? null : null);

  function refresh(delay = 250) {
    // The hotkey thread registers the keys a moment after a change.
    setTimeout(() => invoke<Hotkey[]>("hotkey_list").then((h) => (hotkeys = h)).catch(() => {}), delay);
  }

  // Again after the switch flips: keys taken by other apps show up then.
  $effect(() => {
    void on;
    refresh();
  });

  const MODIFIERS = new Set([16, 17, 18, 91, 92, 93]);

  async function onKey(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (MODIFIERS.has(e.keyCode)) return;
    if (e.key === "Escape" && !e.ctrlKey && !e.altKey && !e.shiftKey) {
      stop();
      return;
    }
    const combo = { ctrl: e.ctrlKey, alt: e.altKey, shift: e.shiftKey, vk: e.keyCode };
    try {
      await invoke("hotkey_set", { action: recording, combo });
      stop();
    } catch (err) {
      problem = String(err);
    }
  }

  function start(id: string) {
    stop();
    recording = id;
    problem = "";
    invoke("hotkey_hold", { on: true }).catch(() => {});
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("blur", stop);
  }

  function stop() {
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("blur", stop);
    if (recording) {
      recording = null;
      problem = "";
      invoke("hotkey_hold", { on: false }).catch(() => {});
      refresh(350);
    }
  }

  async function remove(id: string) {
    stop();
    await invoke("hotkey_set", { action: id, combo: null }).catch(() => {});
    refresh(350);
  }

  // Leaving the page mid-recording turns the keys back on.
  $effect(() => () => stop());
</script>

{#snippet caps(parts: string[])}
  <span class="combo">
    {#each parts as part, i}{#if i}<span class="plus">+</span>{/if}<kbd>{part}</kbd>{/each}
  </span>
{/snippet}

{#snippet row(k: Hotkey)}
  <li class:listening={recording === k.id}>
    <span class="what">{k.label}</span>
    {@render caps(k.keys)}
    <span class="own">
      {#if recording === k.id}
        <span class="listen" role="status">Press your keys…</span>
        <button class="link" onclick={stop}>Cancel</button>
      {:else if k.extra}
        <span class="or">or</span>
        {@render caps(k.extra)}
        <button class="x" title="Remove your key" aria-label="Remove your key for {k.label}" onclick={() => remove(k.id)}>×</button>
      {:else}
        <button class="add" onclick={() => start(k.id)} aria-label="Add your own key for {k.label}">Add key</button>
      {/if}
    </span>
    {#if on && k.note}<span class="taken">{k.note}</span>{/if}
    {#if on && k.extra && k.extraNote && recording !== k.id}<span class="taken">Your key: {k.extraNote.toLowerCase()}</span>{/if}
    {#if recording === k.id}
      <p class="help" class:bad={problem}>
        {problem || "Hold two of Ctrl, Alt and Shift with a key, or use an F-key with one of them. Esc cancels."}
      </p>
    {/if}
  </li>
{/snippet}

<ul>
    {#each main as k (k.id)}
      {@render row(k)}
    {/each}
    {#if presets.length}
      <li>
        <span class="what">Your presets</span>
        {@render caps(["Ctrl", "Alt", "1…9"])}
        <span class="own">
          <button class="add" aria-expanded={presetsOpen} onclick={() => (presetsOpen = !presetsOpen)}>
            {presetsOpen ? "Hide" : presetsOwn ? `Your keys (${presetsOwn})` : "Add keys"}
          </button>
        </span>
        {#if presetsNote}<span class="taken">{presetsNote}</span>{/if}
      </li>
      {#if presetsOpen}
        {#each presets as k (k.id)}
          {@render row(k)}
        {/each}
      {/if}
    {/if}
</ul>

<style>
  ul {
    list-style: none;
    margin: 0 0 10px;
    padding: 0;
    display: grid;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    padding: 7px 0;
    border-bottom: 1px solid var(--hairline);
    font-size: 13.5px;
  }
  li:last-child {
    border-bottom: 0;
  }
  li.listening {
    background: color-mix(in oklab, var(--c1) 10%, transparent);
    margin: 0 -10px;
    padding: 7px 10px;
    border-radius: 10px;
  }
  .what {
    flex: 1;
    min-width: 140px;
  }
  .combo {
    display: flex;
    align-items: center;
    gap: 3px;
  }
  .plus {
    font-size: 11px;
    color: var(--ink-faint);
  }
  kbd {
    min-width: 14px;
    padding: 2px 7px;
    border-radius: 6px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-bottom-width: 2px;
    background: rgba(255, 255, 255, 0.05);
    font: inherit;
    font-size: 12px;
    font-weight: 650;
    text-align: center;
  }
  .own {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 150px;
    justify-content: flex-end;
  }
  .own .combo kbd {
    border-color: color-mix(in oklab, var(--c1) 55%, rgba(255, 255, 255, 0.2));
    background: color-mix(in oklab, var(--c1) 14%, transparent);
  }
  .or {
    font-size: 11.5px;
    color: var(--ink-faint);
  }
  button {
    font: inherit;
    cursor: pointer;
  }
  .add,
  .link {
    padding: 3px 10px;
    border-radius: 999px;
    border: 1px dashed rgba(255, 255, 255, 0.22);
    background: transparent;
    color: var(--ink-soft, inherit);
    font-size: 12px;
  }
  .add:hover,
  .link:hover {
    border-style: solid;
    border-color: color-mix(in oklab, var(--c1) 60%, #fff);
  }
  .x {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 0;
    background: rgba(255, 255, 255, 0.07);
    color: inherit;
    font-size: 14px;
    line-height: 1;
  }
  .x:hover {
    background: rgba(255, 120, 120, 0.25);
  }
  button:focus-visible {
    outline: 2px solid color-mix(in oklab, var(--c1) 70%, #fff);
    outline-offset: 2px;
  }
  .listen {
    font-size: 12.5px;
    font-weight: 650;
    color: color-mix(in oklab, var(--c1) 70%, #fff);
    animation: pulse 1.2s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.55;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .listen {
      animation: none;
    }
  }
  .help {
    flex-basis: 100%;
    margin: 0;
    font-size: 12px;
    color: var(--ink-faint);
  }
  .help.bad {
    color: #ffcf9a;
  }
  .taken {
    font-size: 11.5px;
    color: #ffcf9a;
  }
</style>
