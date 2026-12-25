<script lang="ts">
  // Focus: what it's for, its icon and color, how long and the break after it,
  // set like a countdown in Reminders (numbers you roll, or the dial). While it
  // runs: a ring in its color with Glow in headphones inside (the page draws it
  // into `cv`), more time, "Take the break now" and Stop.
  import Badge from "./Badge.svelte";
  import Dial from "./Dial.svelte";
  import Drum from "./Drum.svelte";
  import Picker from "./Picker.svelte";
  import { focusDraft as d } from "./focusDraft.svelte";
  import { BREAK_LOOK, MIN, left } from "./look";
  import { planner, timeOf, type FocusForm } from "./planner.svelte";
  import "./form.css";

  let {
    now,
    buddy = "glow",
    cover = "",
    cv = $bindable(),
    onstart,
  }: {
    now: number;
    buddy?: string;
    cover?: string;
    cv?: HTMLCanvasElement;
    onstart: (f: FocusForm) => void;
  } = $props();

  $effect(() => {
    const l = planner.data.last;
    if (l) d.seed(l);
  });
  // Its to-do is done or gone: not the next one's name.
  $effect(() => {
    if (d.todoId !== null && !planner.open.some((t) => t.id === d.todoId)) d.choose(null);
  });

  const f = $derived(planner.data.focus);
  const resting = $derived(f?.phase === "break");
  const look = $derived(!f ? d : resting ? BREAK_LOOK : planner.last);
  const rest = $derived(f ? Math.max(0, f.endsMs - now) : 0);
  const share = $derived(f ? Math.min(1, rest / f.totalMs) : 0);
  const two = (v: number) => String(v).padStart(2, "0");

  function start() {
    d.picking = false;
    onstart({ minutes: d.len, breakMin: d.brk, task: d.text.trim(), todoId: d.todoId, quiet: d.quiet, icon: d.icon, color: d.color });
  }
  function key(e: KeyboardEvent) {
    const own = /^(BUTTON|SELECT)$/.test((e.target as HTMLElement).tagName);
    if (e.key === "Enter" && !own) {
      e.preventDefault();
      if (d.picking) d.picking = false;
      else start();
    }
    if (e.key === "Escape" && d.picking) {
      // One step back, not the whole notch.
      e.stopPropagation();
      d.picking = false;
    }
  }
</script>

<div class="focus" class:on={f} style:--k={look.color}>
  <div>
    {#if !f}<Dial value={d.mins} max={d.max} onset={(v) => d.set(v)} />{/if}
    <div class="ring" class:off={!f}>
      <svg viewBox="0 0 176 176" aria-hidden="true">
        <circle class="bed" cx="88" cy="88" r="80" />
        {#if share > 0}<circle class="arc" cx="88" cy="88" r="80" pathLength="1" stroke-dasharray="{share.toFixed(4)} 2" />{/if}
      </svg>
      <canvas bind:this={cv} class:off={buddy !== "glow"}></canvas>
      {#if buddy === "vinyl"}
        <span class="disc vinyl" aria-hidden="true"><span class="label"></span><span class="eyes"><i></i><i></i></span></span>
      {:else if buddy === "none"}
        <span class="disc cov" aria-hidden="true">{#if cover}<img src={cover} alt="" draggable="false" />{/if}</span>
      {/if}
      <div class="time" role="timer">{left(rest)}</div>
    </div>
  </div>
  {#if f}
    <div class="run">
      <div class="who">
        <Badge r={look} size={42} />
        <div>
          <h3>{resting ? "Break" : f.task || "Just focus"}</h3>
          <p>{resting ? "Over" : "Break"} at {timeOf(f.endsMs)}</p>
        </div>
      </div>
      <p>
        {resting
          ? "Stretch a little. Reminders get through now."
          : f.quiet
            ? "Reminders wait. Alarms and countdowns still ring."
            : "Reminders get through."}
      </p>
      <div class="acts">
        {#if resting}
          <button class="main" onclick={() => planner.backToFocus()}>Back to focus</button>
        {:else}
          <button onclick={() => planner.breakNow()}>Take the break now</button>
        {/if}
        <button onclick={() => planner.moreFocus(5)}>+5 min</button>
        <button onclick={() => planner.stopFocus()}>{resting ? "End" : "Stop"}</button>
      </div>
    </div>
  {:else}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="nform" class:picking={d.picking} onkeydown={key}>
      <div class="name">
        <button class="tile" aria-label="Icon and color" aria-expanded={d.picking} onclick={() => (d.picking = !d.picking)}>
          {#key d.auto ? d.icon : ""}<span class="turn"><Badge r={d} size={42} /></span>{/key}
        </button>
        <input
          placeholder="What are you working on?"
          maxlength="200"
          autocomplete="off"
          aria-label="What are you working on?"
          value={d.text}
          oninput={(e) => d.type(e.currentTarget.value)}
        />
        {#if planner.open.length}
          <label class="todo">
            To-do
            <select
              aria-label="Pick from your to-do list"
              value={String(d.todoId ?? "")}
              onchange={(e) => d.choose(planner.open.find((t) => String(t.id) === e.currentTarget.value) ?? null)}
            >
              <option value="">Just focus</option>
              {#each planner.open as t (t.id)}<option value={String(t.id)}>{t.text}</option>{/each}
            </select>
          </label>
        {/if}
      </div>
      {#if d.picking}
        <Picker {d} />
        <div class="foot">
          <span class="sp"></span>
          <button class="y" onclick={() => (d.picking = false)}>Done</button>
        </div>
      {:else}
        <div class="seg" role="radiogroup" aria-label="What to set">
          <button role="radio" aria-checked={d.part === "focus"} onclick={() => (d.part = "focus")}>Focus {d.len} min</button>
          <button role="radio" aria-checked={d.part === "break"} onclick={() => (d.part = "break")}>Break {d.brk} min</button>
        </div>
        <div class="when">
          <div class="drums">
            {#if d.part === "focus"}
              <Drum label="Hours" n={4} top={3} show={String} value={Math.floor(d.len / 60)} onset={(v) => d.set(v * 60 + (d.len % 60))} />
              <span class="un">h</span>
              <Drum label="Minutes" n={60} top={59} show={two} value={d.len % 60} onset={(v) => d.set(Math.floor(d.len / 60) * 60 + v)} />
            {:else}
              <Drum label="Break minutes" n={61} top={60} show={two} value={d.brk} onset={(v) => d.set(v)} />
            {/if}
            <span class="un">min</span>
          </div>
          <div class="say" aria-live="polite">
            {#if d.part === "focus"}
              <b>{timeOf(now + d.len * MIN)}</b>That's when your break starts
            {:else}
              <b>{timeOf(now + (d.len + d.brk) * MIN)}</b>That's when the break is over
            {/if}
          </div>
        </div>
        <div class="chips">
          {#each d.part === "focus" ? [15, 25, 50, 90] : [5, 10, 15, 20] as n (n)}
            <button aria-pressed={d.mins === n} onclick={() => d.set(n)}>{n} min</button>
          {/each}
        </div>
        <div class="foot">
          <button class="sw" role="switch" aria-checked={d.quiet} title="Alarms and countdowns still ring" onclick={() => (d.quiet = !d.quiet)}><i></i>Hold my reminders</button>
          <span class="sp"></span>
          <button class="y" onclick={start}>Start focus</button>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .focus {
    display: grid;
    grid-template-columns: 196px 1fr;
    gap: 18px;
  }
  .focus > * {
    min-width: 0;
  }
  .on {
    height: 100%;
    align-items: center;
  }
  .ring {
    position: relative;
    width: 176px;
    height: 176px;
    margin: 0 auto;
  }
  .off {
    display: none;
  }
  .ring svg,
  .ring canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  circle {
    fill: none;
    stroke-width: 12;
  }
  .bed {
    fill: rgba(255, 255, 255, 0.05);
    stroke: color-mix(in oklab, var(--k) 20%, transparent);
  }
  .arc {
    stroke: var(--k);
    stroke-linecap: round;
    transform: rotate(-90deg);
    transform-origin: center;
  }
  .disc {
    position: absolute;
    left: 50%;
    top: 34px;
    width: 76px;
    height: 76px;
    margin-left: -38px;
    border-radius: 50%;
    overflow: hidden;
  }
  .vinyl {
    background: repeating-radial-gradient(circle, #1b1b20 0 1.2px, #0c0c10 1.2px 2.6px);
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.08);
  }
  .vinyl .label {
    position: absolute;
    inset: 26%;
    border-radius: 50%;
    background: radial-gradient(circle at 35% 30%, var(--c3), var(--c1) 60%, var(--c2));
  }
  .vinyl .eyes {
    position: absolute;
    left: 50%;
    top: 48%;
    transform: translate(-50%, -50%);
    display: flex;
    gap: 18%;
    width: 70%;
    justify-content: center;
  }
  .vinyl .eyes i {
    width: 16%;
    aspect-ratio: 1 / 1.5;
    background: #1a0f22;
    border-radius: 50%;
  }
  .cov {
    border-radius: 14px;
    background: linear-gradient(135deg, var(--c1), var(--c2));
  }
  .cov img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .time {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 32px;
    text-align: center;
    font: 600 22px "Segoe UI Variable Display", "Segoe UI", sans-serif;
    font-variant-numeric: tabular-nums;
  }
  .run {
    display: grid;
    gap: 12px;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .who > div {
    min-width: 0;
  }
  h3 {
    margin: 0;
    font: 600 18px/1.3 "Segoe UI Variable Display", "Segoe UI", sans-serif;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .run p {
    margin: 0;
    font-size: 12.5px;
    color: var(--mute);
  }
  .acts {
    display: flex;
    gap: 6px;
  }
  .acts button {
    padding: 7px 14px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.1);
    font-size: 13px;
    white-space: nowrap;
  }
  .acts button:hover {
    background: rgba(255, 255, 255, 0.18);
  }
  .acts .main {
    background: var(--k);
    color: #14101a;
    font-weight: 650;
  }
  /* The whole pill opens the list; the select itself isn't seen. */
  .todo {
    position: relative;
    flex: none;
    padding: 5px 12px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.12);
    font-size: 12.5px;
  }
  .todo:hover {
    background: rgba(255, 255, 255, 0.2);
  }
  .todo:focus-within {
    outline: 2px solid #fff;
    outline-offset: 1px;
  }
  select {
    position: absolute;
    inset: 0;
    width: 100%;
    opacity: 0;
    font: inherit;
    cursor: pointer;
  }
  option {
    background: #15131c;
    color: #f4f1fb;
  }
  .acts button:focus-visible {
    outline: 2px solid #fff;
    outline-offset: 2px;
  }
</style>
