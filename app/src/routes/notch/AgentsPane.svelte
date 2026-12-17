<script lang="ts">
  // Agents: each session of each tool, what it's doing, and its question.
  // A list on the left (needs you first, then at work, then done), the
  // picked session on the right.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { agents, colorOf, toolName, VERB, type Session } from "./agents.svelte";
  import ServiceMark from "./ServiceMark.svelte";
  import OwnAi from "./OwnAi.svelte";

  let picked = $state<string | null>(null);
  /** The "your own AI" panel is open on the right. */
  let adding = $state(false);
  let connected = $state<boolean | null>(null);
  let openNote = $state("");
  async function openTerminal(id: string) {
    const ok = await invoke<boolean>("agent_open", { id }).catch(() => false);
    openNote = ok ? "" : "Couldn't find its window";
    if (!ok) setTimeout(() => (openNote = ""), 3000);
  }

  const list = $derived(agents.sorted);
  const cur = $derived(list.find((s) => s.id === picked) ?? list.find((s) => s.state === "ask") ?? list[0] ?? null);
  const label: Record<Session["state"], string> = { idle: "Waiting for you", working: "Working", ask: "Needs you", done: "Done" };

  onMount(() => {
    // Claude Code, or any other tool, connected.
    Promise.all([
      invoke<{ installed: boolean } | null>("agents_hook_status").catch(() => null),
      invoke<{ installed: boolean }[]>("agent_tools_status").catch(() => []),
    ]).then(([c, t]) => (connected = Boolean(c?.installed) || t.some((x) => x.installed)));
    // Connected or disconnected in Settings while this is open.
    const un = listen<{ installed: boolean }>("agents-hook", (e) => (connected = e.payload.installed || connected));
    return () => void un.then((f) => f());
  });

  function openSettings() {
    invoke("open_settings_tab", { tab: "notch-agents" }).catch(() => {});
  }
</script>

{#if !list.length && !adding}
  <div class="empty">
    {#if connected === false}
      <p>See what your AI agents are doing, and answer their questions, right here.</p>
      <button class="main" onclick={openSettings}>Connect your AI tools in Settings</button>
    {:else}
      <p>No agents running. Start one of your connected tools and each session shows up here.</p>
    {/if}
    <button class="more" onclick={() => (adding = true)}>+ Add your own AI</button>
  </div>
{:else}
  <div class="agents">
    <div class="alist" role="listbox" aria-label="Sessions">
      {#each list as s (s.id)}
        <button role="option" aria-selected={!adding && cur?.id === s.id} onclick={() => ((picked = s.id), (adding = false))}>
          <ServiceMark agent={s.agent} color={colorOf(s)} state={s.state} />
          <span>{s.project || toolName(s.agent)}</span>
          {#if s.state === "ask"}<b class="flag">!</b>{:else if s.state === "done"}<b class="ok">✓</b>{:else if s.state === "working" && s.steps[0]}<small>{VERB[s.steps[0].verb] ?? s.steps[0].verb.toLowerCase()}</small>{/if}
        </button>
      {/each}
      {#if !list.length}<p class="none">No agents running</p>{/if}
      <button class="more" aria-pressed={adding} onclick={() => (adding = !adding)}>+ Add your own AI</button>
    </div>
    {#if adding}
      <OwnAi />
    {:else if cur}
      <div class="adetail">
        <div class="ah">
          <ServiceMark agent={cur.agent} color={colorOf(cur)} state={cur.state} />
          <b>{toolName(cur.agent)}</b><span>{cur.project}</span>
          <span class="pill {cur.state}">{label[cur.state]}</span>
        </div>
        {#if cur.ask}
          {#if cur.ask.question}
            <div class="q">{cur.ask.question}</div>
            <p class="fin">{cur.ask.card && cur.ask.questions.length ? "Pick an answer on the card." : "Answer it in the terminal."}</p>
          {:else}
            <code title={cur.ask.what}>{cur.ask.what}</code>
            {#if cur.ask.card}
              <div class="choices">
                <button onclick={() => agents.answer(cur.ask!.id, "deny")}>Deny</button>
                <button class="main" onclick={() => agents.answer(cur.ask!.id, "allow")}>Allow</button>
                {#if cur.ask.always}<button onclick={() => agents.answer(cur.ask!.id, "always")}>Always</button>{/if}
              </div>
            {:else}
              <p class="fin">Answer it in the terminal.</p>
            {/if}
          {/if}
        {:else if cur.state === "done"}
          <p class="fin">Finished. Your turn in the terminal.</p>
        {:else if cur.steps.length}
          <ul class="steps">
            {#each cur.steps as st}
              <li><b>{st.verb}</b><span>{st.what}</span></li>
            {/each}
          </ul>
        {:else}
          <p class="fin">Ready when you are.</p>
        {/if}
        {#if !cur.id.includes("/")}
          <button class="clear" onclick={() => openTerminal(cur.id)}>{openNote || "Open terminal"}</button>
        {/if}
        {#if list.some((s) => s.state === "done")}
          <button class="clear" onclick={() => agents.clearDone()}>Clear finished</button>
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .none {
    margin: 6px 10px;
    font-size: 12px;
    color: var(--mute);
  }
  .empty {
    display: grid;
    gap: 12px;
    justify-items: start;
    padding: 18px 10px;
    color: var(--mute);
    font-size: 13px;
  }
  .empty p {
    margin: 0;
  }
  .agents {
    display: grid;
    grid-template-columns: 170px 1fr;
    gap: 14px;
    height: 100%;
  }
  .alist {
    display: flex;
    flex-direction: column;
    gap: 4px;
    overflow: auto;
    max-height: 200px;
  }
  .alist button {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 6px 10px;
    border-radius: 10px;
    color: var(--mute);
    font-size: 12.5px;
    text-align: left;
  }
  .more {
    margin-top: auto;
    padding: 6px 10px;
    color: var(--mute);
    font-size: 12px;
    text-align: left;
    border-radius: 10px;
  }
  .more:hover,
  .more[aria-pressed="true"] {
    color: var(--ink);
  }
  .empty .more {
    margin-top: 0;
    padding: 0;
  }
  .alist button small {
    font-size: 11px;
    flex: none;
  }
  .alist button span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .alist button[aria-selected="true"] {
    background: rgba(255, 255, 255, 0.08);
    color: var(--ink);
  }
  .flag {
    color: var(--warn);
  }
  .ok {
    color: var(--ok);
  }
  .adetail {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .ah {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13.5px;
  }
  .ah span {
    color: var(--mute);
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pill {
    margin-left: auto;
    flex: none;
    font-size: 11px;
    padding: 2px 9px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.08);
    color: var(--ink) !important;
  }
  .pill.ask {
    background: color-mix(in oklab, var(--warn) 25%, transparent);
    color: #ffd9a0 !important;
  }
  .pill.done {
    background: color-mix(in oklab, var(--ok) 20%, transparent);
    color: var(--ok) !important;
  }
  .steps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 4px;
    font-size: 12.5px;
  }
  .steps li {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 5px 9px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.035);
    color: var(--mute);
    white-space: nowrap;
    overflow: hidden;
  }
  .steps li:first-child {
    background: rgba(255, 255, 255, 0.08);
    color: var(--ink);
  }
  .steps b {
    font-weight: 600;
    width: 50px;
    flex: none;
    font-size: 11.5px;
  }
  .steps span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  code {
    display: block;
    padding: 7px 10px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.07);
    font:
      12.5px/1.3 "Cascadia Code",
      Consolas,
      monospace;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .q {
    font-size: 14px;
    font-weight: 600;
  }
  .fin {
    margin: 0;
    color: var(--mute);
    font-size: 13px;
  }
  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .choices button,
  .empty button {
    border-radius: 99px;
    padding: 6px 13px;
    background: rgba(255, 255, 255, 0.1);
    font-size: 12.5px;
  }
  .choices button.main,
  .empty button.main {
    background: rgba(255, 255, 255, 0.92);
    color: #0b0a10;
    font-weight: 600;
  }
  .clear {
    margin-top: auto;
    align-self: flex-start;
    color: var(--mute);
    font-size: 11.5px;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
</style>
