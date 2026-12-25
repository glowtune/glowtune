<script lang="ts">
  // The question about what's picked in the Files tab, and its answer.
  import { ext } from "./files";
  import { ask } from "./ask.svelte";

  /** The answer went on in a terminal: the notch can go out of its way. */
  let { onaway }: { onaway: () => void } = $props();

  const COLORS: Record<string, string> = { claude: "#e8a07a", codex: "#a9b8ff", antigravity: "#7fe0c1", local: "#cfc9dc" };
  const many = $derived(ask.things.length > 1);
  const them = $derived(many ? `these ${ask.things.length}` : "this");

  function submit(e: SubmitEvent) {
    e.preventDefault();
    const v = ask.question.trim();
    if (!v) return;
    ask.question = "";
    ask.ask(v, true);
  }
  async function carryOn() {
    if (await ask.carryOn()) {
      ask.close();
      onaway();
    }
  }
</script>

{#snippet whoAnswers()}
  {#if ask.answerers === null}
    <p class="note">Looking for an AI on this PC…</p>
  {:else if !ask.answerers.length}
    <p class="note">No AI found on this PC. Install Claude Code, Codex or Antigravity, or run a model in Ollama, llama.cpp or LM Studio.</p>
  {:else}
    <div class="who" role="group" aria-label="Answer with">
      Answer with
      {#each ask.answerers as a (a.id)}
        <button aria-pressed={ask.chosen?.id === a.id} onclick={() => ask.pickWho(a.id)} title={a.goes}><i style:--m={COLORS[a.id]}></i>{a.name}</button>
      {/each}
    </div>
    <p class="note">
      {#if ask.wordsOnly}A model on this PC reads text, code and links only.{:else}{ask.chosen?.goes}{ask.links ? ` We open the ${ask.links > 1 ? "links" : "link"} once, to read the page.` : ""}{/if}
    </p>
  {/if}
{/snippet}

<div class="box">
  {#if !ask.answer}
    {#if ask.cant && ask.one}
      <p class="note">Glow can't read inside {ext(ask.one.name) ? `a .${ext(ask.one.name)} file` : "this file"}, but you can still ask about it.</p>
    {:else}
      <div class="acts">
        {#each ask.acts as a (a)}<button onclick={() => ask.ask(a)} disabled={!ask.chosen || ask.wordsOnly}>{a}</button>{/each}
      </div>
    {/if}
  {:else}
    <p class="answer" aria-live="polite">
      {#if ask.answer.error}<span class="dim">{ask.answer.error}</span>
      {:else if ask.answer.text}{ask.answer.text}
      {:else if ask.answer.done}<span class="dim">Stopped.</span>
      {:else}<span class="dim">{ask.answer.by} is reading {many ? `these ${ask.things.length}` : (ask.one?.name ?? "it")}…</span>{/if}
    </p>
    <div class="acts">
      {#if ask.busy}
        <button onclick={() => ask.stop()}>Stop</button>
      {:else}
        {#if ask.answer.text && !ask.answer.error}
          <button onclick={() => ask.copyAnswer()}>{ask.note === "Copied" ? "Copied" : "Copy"}</button>
          {#if ask.answer.who !== "local"}
            <button onclick={carryOn} title="Opens a new chat in a terminal with these things, your question and this answer">{ask.note && ask.note !== "Copied" ? ask.note : `Continue in ${ask.answer.by}`}</button>
          {/if}
          {#if ask.todos.length}
            <button onclick={() => ask.addTodos()} disabled={ask.added}>{ask.added ? `Added ${ask.todos.length} to your to-do` : `Add ${ask.todos.length} to to-do`}</button>
          {/if}
        {/if}
        <button onclick={ask.again}>Ask something else</button>
      {/if}
    </div>
  {/if}
  {#if !ask.busy}
    <form onsubmit={submit}>
      <input bind:value={ask.question} placeholder="Ask about {them}, or drop more in" aria-label="Your question" autocomplete="off" maxlength="2000" />
      <button class="go" disabled={!ask.chosen || !ask.question.trim() || ask.wordsOnly}>Ask</button>
      <button class="done" type="button" onclick={() => ask.close()}>Done</button>
    </form>
  {/if}
  {#if !ask.answer}{@render whoAnswers()}{/if}
</div>

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 10px;
  }
  .acts,
  form {
    display: flex;
    gap: 6px;
  }
  .acts button,
  .done {
    padding: 5px 11px !important;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.1) !important;
    font-size: 12px;
    white-space: nowrap;
  }
  .acts button:hover:not(:disabled),
  .done:hover {
    background: rgba(255, 255, 255, 0.18) !important;
  }
  form input {
    flex: 1;
    min-width: 0;
    padding: 7px 14px;
    border: 0;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.1);
    color: var(--ink);
    font: inherit;
    font-size: 13px;
    outline: none;
  }
  form input:focus-visible {
    box-shadow: inset 0 0 0 1.5px color-mix(in oklab, var(--c3) 60%, white);
  }
  form input::placeholder {
    color: var(--mute);
  }
  .go {
    padding: 0 15px !important;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.92) !important;
    color: #0b0a10 !important;
    font-size: 12.5px;
    font-weight: 600;
  }
  button:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .who {
    display: flex;
    gap: 4px;
    align-items: center;
    margin: 0 4px;
    font-size: 11.5px;
    color: var(--mute);
  }
  .who button {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    padding: 2px 9px 2px 6px !important;
    border-radius: 99px;
    font-size: 11.5px;
    color: var(--mute) !important;
  }
  .who button[aria-pressed="true"] {
    background: rgba(255, 255, 255, 0.1) !important;
    color: var(--ink) !important;
  }
  .who i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--m);
  }
  .note {
    margin: 0 4px;
    font-size: 11px;
    line-height: 1.35;
    color: var(--mute);
  }
  .answer {
    height: 104px;
    margin: 0;
    padding: 8px 12px;
    overflow: auto;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.06);
    font-size: 13px;
    line-height: 1.5;
    white-space: pre-wrap;
    user-select: text;
  }
  .dim {
    color: var(--mute);
  }
</style>
