<script lang="ts">
  // To-do: add a task, tick it off, start a focus stretch on it.
  import { planner, type Todo } from "./planner.svelte";

  let { onfocus, ondone }: { onfocus: (t: Todo) => void; ondone: () => void } = $props();
  let text = $state("");
  let error = $state("");

  async function add(e: SubmitEvent) {
    e.preventDefault();
    const t = text.trim();
    if (!t) return;
    try {
      await planner.addTodo(t);
      text = "";
      error = "";
    } catch (err) {
      error = String(err);
    }
  }

  function tick(t: Todo) {
    planner.setTodo(t.id, !t.done);
    if (!t.done) ondone();
  }

  const anyDone = $derived(planner.data.todos.some((t) => t.done));
</script>

<form class="add" onsubmit={add}>
  <input bind:value={text} placeholder="Add a task" autocomplete="off" maxlength="200" aria-label="New task" />
  <button>Add</button>
</form>
{#if error}<p class="err">{error}</p>{/if}
{#if planner.data.todos.length}
  <ul class="todos">
    {#each planner.data.todos as t (t.id)}
      <li class:done={t.done}>
        <button class="box" aria-label={t.done ? `Not done: ${t.text}` : `Done: ${t.text}`} onclick={() => tick(t)}></button>
        <span>{t.text}</span>
        {#if !t.done}<button class="fgo" onclick={() => onfocus(t)}>Focus</button>{/if}
        <button class="x" aria-label={`Remove ${t.text}`} onclick={() => planner.removeTodo(t.id)}>×</button>
      </li>
    {/each}
  </ul>
  {#if anyDone}<button class="clear" onclick={() => planner.clearDone()}>Clear done</button>{/if}
{:else}
  <p class="empty">Nothing to do. Add a task, and start a focus stretch on it from here.</p>
{/if}

<style>
  .add {
    display: flex;
    gap: 8px;
    margin-bottom: 8px;
  }
  .add input {
    flex: 1;
    min-width: 0;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 10px;
    color: var(--ink);
    padding: 7px 10px;
    font: inherit;
    font-size: 13px;
    outline: none;
    user-select: text;
  }
  .add input:focus {
    border-color: color-mix(in oklab, var(--c1) 60%, white);
  }
  .add button {
    border-radius: 10px;
    padding: 0 12px;
    background: rgba(255, 255, 255, 0.1);
    font-size: 12.5px;
  }
  .todos {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
    max-height: 150px;
    overflow: auto;
  }
  .todos li {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 5px 6px;
    border-radius: 8px;
    font-size: 13px;
  }
  .todos li:hover {
    background: rgba(255, 255, 255, 0.05);
  }
  .todos span {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .box {
    width: 16px;
    height: 16px;
    border-radius: 5px;
    border: 1.5px solid rgba(255, 255, 255, 0.35) !important;
    flex: none;
    display: grid;
    place-items: center;
  }
  li.done .box {
    background: var(--ok);
    border-color: var(--ok) !important;
  }
  li.done .box::after {
    content: "";
    width: 7px;
    height: 4px;
    border: 2px solid #0b2016;
    border-top: 0;
    border-right: 0;
    transform: rotate(-45deg) translate(1px, -1px);
  }
  li.done span {
    color: var(--mute);
    text-decoration: line-through;
  }
  .fgo,
  .x {
    opacity: 0;
    flex: none;
  }
  .fgo {
    background: rgba(255, 255, 255, 0.1);
    border-radius: 99px;
    padding: 2px 9px;
    font-size: 11px;
  }
  .x {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    color: var(--mute);
    font-size: 16px;
    line-height: 1;
  }
  .x:hover {
    background: rgba(255, 255, 255, 0.1);
    color: var(--ink);
  }
  li:hover .fgo,
  li:hover .x,
  .fgo:focus-visible,
  .x:focus-visible {
    opacity: 1;
  }
  .clear {
    margin-top: 4px;
    font-size: 11.5px;
    color: var(--mute);
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .empty,
  .err {
    margin: 6px 4px;
    font-size: 12.5px;
    color: var(--mute);
  }
  .err {
    color: #ff9b9b;
  }
</style>
