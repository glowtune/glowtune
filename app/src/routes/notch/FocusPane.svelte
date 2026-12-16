<script lang="ts">
  // Focus: pick a length, a break and a task, start; while it runs, the
  // time left, "Take the break now" (or "Back to focus" on the break) and
  // Stop. Glow sits in the ring with headphones (the page draws it into
  // `cv`). The last choices come back next time (Rust keeps them).
  import { planner, clock } from "./planner.svelte";
  import Minutes from "./Minutes.svelte";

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
    onstart: (minutes: number, breakMin: number, task: string, todoId: number | null, quiet: boolean) => void;
  } = $props();

  let len = $state(planner.last.minutes);
  let brk = $state(planner.last.breakMin);
  let pick = $state<string>("");
  let quiet = $state(planner.last.quiet);
  // The remembered choices arrive with the first "planner" data.
  let seeded = false;
  $effect(() => {
    const l = planner.data.last;
    if (!l || seeded) return;
    seeded = true;
    len = l.minutes;
    brk = l.breakMin;
    quiet = l.quiet;
  });

  const f = $derived(planner.data.focus);
  const left = $derived(f ? f.endsMs - now : len * 60000);
  const done = $derived(f ? Math.min(100, Math.max(0, (1 - left / f.totalMs) * 100)) : 0);

  function start() {
    const t = planner.open.find((x) => String(x.id) === pick);
    onstart(len, brk, t?.text ?? "", t?.id ?? null, quiet);
  }
</script>

<div class="focus">
  <div class="fring" style:--fp={done}>
    <canvas bind:this={cv} class:off={buddy !== "glow"}></canvas>
    {#if buddy === "vinyl"}
      <span class="disc vinyl" aria-hidden="true"><span class="label"></span><span class="eyes"><i></i><i></i></span></span>
    {:else if buddy === "none"}
      <span class="disc cov" aria-hidden="true">{#if cover}<img src={cover} alt="" draggable="false" />{/if}</span>
    {/if}
    <div class="ftime">{clock(left)}</div>
  </div>
  {#if f}
    <div class="frun">
      <p>{f.phase === "break" ? "Break · stretch a little" : "Focusing"}</p>
      <h3>{f.task || "Just focus"}</h3>
      <p>
        {f.phase === "break"
          ? "Reminders get through on the break"
          : f.quiet
            ? "Quiet: reminders wait until you're done (alarms still ring)"
            : "Reminders get through"}
      </p>
      <div class="row">
        {#if f.phase === "focus"}
          <button class="ghost" onclick={() => planner.breakNow()}>Take the break now</button>
        {:else}
          <button class="start" onclick={() => planner.backToFocus()}>Back to focus</button>
        {/if}
        <button class="ghost" onclick={() => planner.stopFocus()}>{f.phase === "break" ? "End session" : "Stop"}</button>
      </div>
    </div>
  {:else}
    <div class="fopts">
      <div class="frow">
        <span>Length</span>
        <Minutes presets={[15, 25, 50]} max={180} label="Length" bind:value={len} />
      </div>
      <div class="frow">
        <span>Break</span>
        <Minutes presets={[5, 10, 15]} max={60} label="Break" bind:value={brk} />
      </div>
      <div class="frow">
        <span>Task</span>
        <select bind:value={pick} aria-label="Task">
          <option value="">Just focus</option>
          {#each planner.open as t (t.id)}<option value={String(t.id)}>{t.text}</option>{/each}
        </select>
      </div>
      <label class="ftog"><input type="checkbox" bind:checked={quiet} /> Quiet: hold reminders until I'm done</label>
      <div class="row"><button class="start" onclick={start}>Start focus</button></div>
    </div>
  {/if}
</div>

<style>
  .focus {
    display: grid;
    grid-template-columns: 150px 1fr;
    gap: 20px;
    align-items: center;
    height: 100%;
  }
  .fring {
    position: relative;
    width: 150px;
    height: 150px;
    border-radius: 50%;
    background: conic-gradient(from -90deg, var(--c3), var(--c1) calc(var(--fp, 0) * 1%), rgba(255, 255, 255, 0.07) 0);
  }
  .fring::before {
    content: "";
    position: absolute;
    inset: 5px;
    border-radius: 50%;
    background: radial-gradient(circle at 50% 40%, #16121f, #07060b 70%);
  }
  .fring canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .fring canvas.off {
    display: none;
  }
  .disc {
    position: absolute;
    left: 50%;
    top: 18px;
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
  .ftime {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 20px;
    text-align: center;
    font: 600 17px "Segoe UI Variable Display", "Segoe UI", sans-serif;
    font-variant-numeric: tabular-nums;
  }
  .fopts {
    display: grid;
    gap: 10px;
    font-size: 12.5px;
  }
  .frow {
    display: grid;
    grid-template-columns: 46px 1fr;
    align-items: center;
    gap: 8px;
  }
  .frow > span {
    color: var(--mute);
  }
  select {
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.08);
    color: var(--ink);
    border-radius: 8px;
    padding: 4px 8px;
    font: inherit;
    font-size: 12.5px;
    max-width: 100%;
  }
  select option {
    background: #15131c;
  }
  .ftog {
    display: flex;
    gap: 8px;
    align-items: center;
    color: var(--mute);
    font-size: 12px;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .start {
    border-radius: 99px;
    padding: 7px 18px;
    background: rgba(255, 255, 255, 0.92);
    color: #0b0a10;
    font-weight: 600;
  }
  .frun {
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .frun h3 {
    margin: 0;
    font: 600 16px/1.3 "Segoe UI Variable Display", "Segoe UI", sans-serif;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .frun p {
    margin: 0;
    color: var(--mute);
    font-size: 12.5px;
  }
  .ghost {
    border: 1px solid rgba(255, 255, 255, 0.08) !important;
    border-radius: 99px;
    padding: 6px 14px;
    font-size: 12.5px;
  }
</style>
