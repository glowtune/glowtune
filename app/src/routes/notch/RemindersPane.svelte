<script lang="ts">
  // Reminders: a month to pick a day, that day's reminders and alarms, and a
  // small form to add one. Rust fires them (planner.rs).
  import { planner, timeOf } from "./planner.svelte";

  const today = new Date();
  const dayKey = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
  let month = $state(new Date(today.getFullYear(), today.getMonth(), 1));
  let sel = $state(new Date(today.getFullYear(), today.getMonth(), today.getDate()));
  let adding = $state(false);
  let time = $state("");
  let text = $state("");
  let kind = $state<"reminder" | "alarm">("reminder");
  let error = $state("");

  const upcoming = $derived(planner.data.reminders.filter((r) => !r.fired));
  const marked = $derived(new Set(upcoming.map((r) => dayKey(new Date(r.atMs)))));
  const cells = $derived.by(() => {
    const first = (month.getDay() + 6) % 7;
    return Array.from({ length: 42 }, (_, k) => new Date(month.getFullYear(), month.getMonth(), k - first + 1));
  });
  const dayList = $derived(upcoming.filter((r) => dayKey(new Date(r.atMs)) === dayKey(sel)));
  const title = $derived.by(() => {
    const s = sel.toLocaleDateString([], { weekday: "long", day: "numeric", month: "short" });
    return dayKey(sel) === dayKey(today) ? `Today, ${sel.toLocaleDateString([], { day: "numeric", month: "short" })}` : s;
  });

  function shift(n: number) {
    month = new Date(month.getFullYear(), month.getMonth() + n, 1);
  }

  function startAdd() {
    const soon = new Date(Date.now() + 60 * 60 * 1000);
    time = `${String(soon.getHours()).padStart(2, "0")}:00`;
    text = "";
    kind = "reminder";
    error = "";
    adding = true;
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    const [h, m] = time.split(":").map(Number);
    if (Number.isNaN(h) || Number.isNaN(m)) {
      error = "Pick a time";
      return;
    }
    const at = new Date(sel.getFullYear(), sel.getMonth(), sel.getDate(), h, m).getTime();
    try {
      await planner.addReminder(at, text, kind);
      adding = false;
    } catch (err) {
      error = String(err);
    }
  }
</script>

<div class="rem">
  <div>
    <div class="cal-head">
      <button aria-label="Previous month" onclick={() => shift(-1)}>‹</button>
      <span>{month.toLocaleDateString([], { month: "long", year: "numeric" })}</span>
      <button aria-label="Next month" onclick={() => shift(1)}>›</button>
    </div>
    <div class="cal">
      {#each ["M", "T", "W", "T", "F", "S", "S"] as d}<span class="wd">{d}</span>{/each}
      {#each cells as d}
        <button
          class:out={d.getMonth() !== month.getMonth()}
          class:today={dayKey(d) === dayKey(today)}
          class:sel={dayKey(d) === dayKey(sel)}
          class:has={marked.has(dayKey(d))}
          onclick={() => {
            sel = d;
            if (d.getMonth() !== month.getMonth()) month = new Date(d.getFullYear(), d.getMonth(), 1);
          }}>{d.getDate()}</button
        >
      {/each}
    </div>
  </div>
  <div class="day">
    <div class="day-title">
      <span>{title}</span>
      {#if !adding}<button onclick={startAdd}>+ Add</button>{/if}
    </div>
    {#if adding}
      <form class="form" onsubmit={save}>
        <div class="line">
          <input type="time" bind:value={time} aria-label="Time" />
          <input class="what" bind:value={text} placeholder="What to remember" maxlength="200" autocomplete="off" aria-label="Reminder" />
        </div>
        <div class="line">
          <div class="chips" role="radiogroup" aria-label="Kind">
            <button type="button" role="radio" aria-checked={kind === "reminder"} onclick={() => (kind = "reminder")}>Reminder</button>
            <button type="button" role="radio" aria-checked={kind === "alarm"} onclick={() => (kind = "alarm")}>Alarm</button>
          </div>
          <button type="button" class="ghost" onclick={() => (adding = false)}>Cancel</button>
          <button class="main">Save</button>
        </div>
        {#if error}<p class="err">{error}</p>{/if}
      </form>
    {:else}
      <ul class="rlist">
        {#each dayList as r (r.id)}
          <li>
            <time>{timeOf(r.atMs)}</time>
            <span class="t">{r.text}</span>
            <span class="kind">{r.kind === "alarm" ? "Alarm" : "Reminder"}</span>
            <button class="x" aria-label={`Remove ${r.text}`} onclick={() => planner.removeReminder(r.id)}>×</button>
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
    gap: 16px;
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
    border-radius: 7px;
    height: 22px;
    position: relative;
    font-size: 11px;
  }
  .cal button:hover {
    background: rgba(255, 255, 255, 0.07);
  }
  .cal button.out {
    color: rgba(255, 255, 255, 0.22);
  }
  .cal button.today {
    color: var(--c3);
    font-weight: 700;
  }
  .cal button.sel {
    background: rgba(255, 255, 255, 0.14);
  }
  .cal button.has::after {
    content: "";
    position: absolute;
    left: 50%;
    bottom: 2px;
    width: 3px;
    height: 3px;
    border-radius: 50%;
    background: var(--warn);
    transform: translateX(-50%);
  }
  .day {
    min-width: 0;
  }
  .day-title {
    font-size: 12.5px;
    color: var(--mute);
    margin-bottom: 6px;
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .day-title button {
    background: rgba(255, 255, 255, 0.1);
    border-radius: 99px;
    padding: 2px 10px;
    font-size: 12px;
    color: var(--ink);
  }
  .rlist {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
    max-height: 168px;
    overflow: auto;
  }
  .rlist li {
    display: grid;
    grid-template-columns: 64px 1fr auto auto;
    gap: 8px;
    align-items: center;
    padding: 6px 6px 6px 10px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.05);
    font-size: 13px;
  }
  .rlist time {
    font-variant-numeric: tabular-nums;
    color: var(--warn);
    font-weight: 600;
    font-size: 12.5px;
  }
  .t {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .kind {
    font-size: 11px;
    color: var(--mute);
  }
  .x {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    color: var(--mute);
    font-size: 16px;
    line-height: 1;
    opacity: 0;
  }
  li:hover .x,
  .x:focus-visible {
    opacity: 1;
  }
  .x:hover {
    background: rgba(255, 255, 255, 0.1);
    color: var(--ink);
  }
  .rlist .empty {
    background: none;
    color: var(--mute);
    grid-template-columns: 1fr;
  }
  .form {
    display: grid;
    gap: 8px;
  }
  .line {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  input {
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 8px;
    color: var(--ink);
    padding: 5px 8px;
    font: inherit;
    font-size: 12.5px;
    outline: none;
    color-scheme: dark;
    user-select: text;
  }
  input:focus {
    border-color: color-mix(in oklab, var(--c1) 60%, white);
  }
  .what {
    flex: 1;
    min-width: 0;
  }
  .chips {
    display: flex;
    gap: 4px;
    margin-right: auto;
  }
  .chips button {
    border: 1px solid rgba(255, 255, 255, 0.08) !important;
    border-radius: 99px;
    padding: 3px 10px;
    font-size: 12px;
    color: var(--mute);
  }
  .chips button[aria-checked="true"] {
    background: rgba(255, 255, 255, 0.12);
    border-color: rgba(255, 255, 255, 0.3) !important;
    color: var(--ink);
  }
  .ghost,
  .main {
    border-radius: 99px;
    padding: 4px 12px;
    font-size: 12.5px;
  }
  .ghost {
    color: var(--mute);
  }
  .main {
    background: rgba(255, 255, 255, 0.92);
    color: #0b0a10;
    font-weight: 600;
  }
  .err {
    margin: 0;
    font-size: 12px;
    color: #ff9b9b;
  }
</style>
