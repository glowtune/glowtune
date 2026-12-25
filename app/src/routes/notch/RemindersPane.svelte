<script lang="ts">
  // Reminders: a month to pick a day (its dots wear the reminders' colors) and
  // that day's reminders and countdowns; adding one opens the form
  // (ReminderForm), with a dial in the calendar's place for a countdown.
  // Rust fires them (planner.rs).
  import Badge from "./Badge.svelte";
  import Dial from "./Dial.svelte";
  import ReminderForm from "./ReminderForm.svelte";
  import { draft, MAX_MIN } from "./draft.svelte";
  import { MIN, colorFor, day0, dayName, left, remain, share, span } from "./look";
  import { planner, timeOf, type Reminder } from "./planner.svelte";

  let { now, onfile, onkeys }: { now: number; onfile: (open: boolean) => void; onkeys: () => void } = $props();

  const first = (t: number) => new Date(new Date(t).getFullYear(), new Date(t).getMonth(), 1);
  let sel = $state(day0(Date.now()));
  let month = $state(first(Date.now()));

  const today = $derived(day0(now));
  const upcoming = $derived(planner.data.reminders.filter((r) => !r.fired));
  /** The day it's on; a countdown is always today's. */
  const dayOf = (r: Reminder) => (r.totalMs ? today : day0(r.atMs));
  const dots = $derived.by(() => {
    const by = new Map<number, string[]>();
    for (const r of upcoming) {
      const k = dayOf(r);
      const c = by.get(k) ?? [];
      if (c.length < 3 && !c.includes(colorFor(r))) by.set(k, [...c, colorFor(r)]);
    }
    return by;
  });
  const cells = $derived.by(() => {
    const skip = (month.getDay() + 6) % 7;
    return Array.from({ length: 42 }, (_, k) => new Date(month.getFullYear(), month.getMonth(), k - skip + 1).getTime());
  });
  const dayList = $derived(
    upcoming.filter((r) => dayOf(r) === sel).sort((a, b) => Number(Boolean(b.totalMs)) - Number(Boolean(a.totalMs)) || remain(a, now) - remain(b, now)),
  );
  const shown = $derived(draft.on ? day0(draft.target(now).at) : sel);
  const title = $derived.by(() => {
    const name = dayName(sel, now);
    return /^To/.test(name) ? `${name}, ${new Date(sel).toLocaleDateString([], { month: "short", day: "numeric" })}` : name;
  });

  // Past midnight the list moves on to the new day by itself.
  let was = day0(Date.now());
  $effect(() => {
    if (today === was) return;
    if (sel === was) pick(today);
    was = today;
  });

  function shift(n: number) {
    month = new Date(month.getFullYear(), month.getMonth() + n, 1);
  }
  function pick(t: number) {
    if (draft.on) draft.day = t;
    else sel = t;
    if (new Date(t).getMonth() !== month.getMonth()) month = first(t);
  }
  function edit(r?: Reminder) {
    draft.start(sel, r);
    month = first(draft.target(Date.now()).at);
  }
  const PLAY = "M7 5l12 7-12 7z";
</script>

<div class="rem" style:--k={draft.on ? draft.color : null}>
  <div>
    {#if draft.on && draft.mode === "in"}
      <Dial value={draft.dur} max={MAX_MIN} onset={(v) => draft.setDur(v)} />
    {:else}
      <div class="cal-head">
        <button aria-label="Previous month" onclick={() => shift(-1)}>‹</button>
        <span>{month.toLocaleDateString([], { month: "long", year: "numeric" })}</span>
        <button aria-label="Next month" onclick={() => shift(1)}>›</button>
      </div>
      <div class="cal">
        {#each ["M", "T", "W", "T", "F", "S", "S"] as d}<span class="wd">{d}</span>{/each}
        {#each cells as t (t)}
          <button
            class:out={new Date(t).getMonth() !== month.getMonth()}
            class:today={t === today}
            class:sel={t === shown}
            disabled={draft.on && t < today}
            onclick={() => pick(t)}
            >{new Date(t).getDate()}{#if dots.has(t)}<u>{#each dots.get(t)! as c}<i style:background={c}></i>{/each}</u>{/if}</button
          >
        {/each}
      </div>
    {/if}
  </div>
  <div class="day">
    {#if draft.on}
      <ReminderForm
        {now}
        {onfile}
        {onkeys}
        onsaved={(at) => {
          sel = draft.mode === "in" ? day0(Date.now()) : day0(at);
          month = first(sel);
        }}
      />
    {:else}
      <div class="day-title">
        <span>{title}</span>
        <button onclick={() => edit()}>+ Add</button>
      </div>
      <ul class="rlist">
        {#each dayList as r (r.id)}
          {@const run = Boolean(r.totalMs)}
          {@const paused = r.pausedMs !== undefined}
          <li style:--k={colorFor(r)}>
            <button class="hit" aria-label={`Change ${r.text}`} onclick={() => edit(r)}></button>
            <Badge {r} left={run ? share(r, now) : null} />
            <div class="n">
              <p>{r.text}</p>
              <small>
                {#if paused}Paused{:else if run}Ends at {timeOf(r.atMs)}{:else}{r.kind === "alarm" ? "Alarm, in" : "In"} {span(Math.max(0, Math.round((r.atMs - now) / MIN)))}{/if}
              </small>
            </div>
            <time class:live={run}>{run ? left(remain(r, now)) : timeOf(r.atMs)}</time>
            <div class="tools">
              {#if run}
                <button aria-label={paused ? "Go on" : "Pause"} onclick={() => planner.pauseReminder(r.id)}>
                  <svg viewBox="0 0 24 24">{#if paused}<path d={PLAY} />{:else}<path d="M8 5v14M16 5v14" stroke-width="4" />{/if}</svg>
                </button>
                <button onclick={() => planner.moreReminder(r.id, 5)}>+5 min</button>
              {/if}
              <button aria-label={`Remove ${r.text}`} onclick={() => planner.removeReminder(r.id)}>
                <svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18" stroke-width="2.6" /></svg>
              </button>
            </div>
          </li>
        {:else}
          <li class="empty">Nothing on this day.</li>
        {/each}
      </ul>
    {/if}
  </div>
</div>

<style>
  .rem {
    display: grid;
    grid-template-columns: 196px 1fr;
    gap: 18px;
  }
  .rem > * {
    min-width: 0;
  }
  .cal-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 12.5px;
    margin-bottom: 4px;
  }
  .cal-head button {
    color: var(--mute);
    padding: 0 6px;
  }
  .cal {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 1px;
    font-size: 10.5px;
    text-align: center;
  }
  .wd {
    color: var(--mute);
    padding-bottom: 2px;
  }
  .cal button {
    position: relative;
    height: 24px;
    padding-bottom: 4px;
    border-radius: 8px;
    font-size: 11px;
  }
  .cal button:hover:enabled {
    background: rgba(255, 255, 255, 0.07);
  }
  .cal .out,
  .cal button:disabled {
    color: rgba(255, 255, 255, 0.26);
  }
  .cal button:disabled {
    cursor: default;
  }
  .cal .today {
    color: var(--c3);
    font-weight: 700;
  }
  .cal .sel {
    background: rgba(255, 255, 255, 0.16);
  }
  u {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 2px;
    display: flex;
    justify-content: center;
    gap: 2px;
  }
  u i {
    width: 4px;
    height: 4px;
    border-radius: 50%;
  }
  .day-title {
    display: flex;
    justify-content: space-between;
    align-items: center;
    height: 24px;
    margin-bottom: 6px;
    font-size: 12.5px;
    color: var(--mute);
  }
  .day-title button {
    padding: 3px 13px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.14);
    font-size: 12.5px;
    color: var(--ink);
  }
  .rlist {
    list-style: none;
    margin: 0;
    padding: 0 2px 0 0;
    display: grid;
    gap: 5px;
    max-height: 172px;
    overflow: auto;
    scrollbar-width: thin;
    scrollbar-color: rgba(255, 255, 255, 0.2) transparent;
  }
  li {
    position: relative;
    display: grid;
    grid-template-columns: 32px 1fr auto;
    gap: 11px;
    align-items: center;
    height: 46px;
    padding: 0 12px 0 7px;
    border-radius: 13px;
    background: rgba(255, 255, 255, 0.07);
  }
  li:hover {
    background: rgba(255, 255, 255, 0.11);
  }
  .hit {
    position: absolute;
    inset: 0;
    border-radius: inherit;
  }
  .n {
    min-width: 0;
  }
  .n p {
    margin: 0;
    font-size: 13.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .n small {
    display: block;
    margin-top: -1px;
    font-size: 11.5px;
    color: var(--mute);
  }
  time {
    font-size: 13.5px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .live {
    font-size: 17px;
    color: color-mix(in oklab, var(--k) 78%, white);
  }
  .tools {
    position: absolute;
    right: 6px;
    top: 8px;
    display: flex;
    gap: 4px;
    padding-left: 26px;
    border-radius: 99px;
    background: linear-gradient(90deg, transparent, #2a2830 22px);
    opacity: 0;
    pointer-events: none;
  }
  li:hover .tools,
  li:focus-within .tools {
    opacity: 1;
    pointer-events: auto;
  }
  .tools button {
    display: grid;
    place-items: center;
    min-width: 30px;
    height: 30px;
    padding: 0 9px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.12);
    font-size: 12px;
  }
  .tools button:hover {
    background: rgba(255, 255, 255, 0.22);
  }
  .tools svg {
    width: 13px;
    height: 13px;
    fill: currentColor;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
  }
  .rlist .empty {
    display: block;
    height: auto;
    padding: 14px 2px;
    background: none;
    font-size: 13px;
    color: var(--mute);
  }
  button:focus-visible {
    outline: 2px solid #fff;
    outline-offset: 1px;
  }
</style>
