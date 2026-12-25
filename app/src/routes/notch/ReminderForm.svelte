<script lang="ts">
  // Adding or changing a reminder: what it is, its icon and color, and when
  // (a time you roll, or a countdown; the calendar and the dial sit beside it).
  import { onMount } from "svelte";
  import Badge from "./Badge.svelte";
  import Drum from "./Drum.svelte";
  import { draft as d } from "./draft.svelte";
  import Picker from "./Picker.svelte";
  import { H24, MIN, day0, dayName, plusDays, span } from "./look";
  import { timeOf } from "./planner.svelte";
  import "./form.css";

  let {
    now,
    onsaved,
    onfile,
    onkeys,
  }: {
    now: number;
    onsaved: (at: number) => void;
    onfile: (open: boolean) => void;
    /** Asks for the keyboard: the notch's window doesn't have it by itself. */
    onkeys: () => void;
  } = $props();

  let input: HTMLInputElement | undefined = $state();
  let file: HTMLInputElement | undefined = $state();
  const two = (v: number) => String(v).padStart(2, "0");
  const when = $derived(d.target(now));
  const mins = $derived(Math.max(0, Math.round((when.at - now) / MIN)));
  /** "Tonight" and the like, while they're still ahead. */
  const days = $derived(
    ([["This evening", 0, 18], ["Tonight", 0, 21], ["Tomorrow morning", 1, 9]] as [string, number, number][])
      .map(([name, plus, h]) => ({ name, h, day: plusDays(day0(now), plus) }))
      .map((c) => ({ ...c, at: new Date(c.day).setHours(c.h, 0, 0, 0) }))
      .filter((c) => c.at > now + 5 * MIN),
  );

  onMount(() => {
    // A new one: write right away. (Both at once: a moment without a text box
    // in use and the notch gives the keyboard back.)
    if (d.id !== undefined || d.text) return;
    onkeys();
    input?.focus({ preventScroll: true });
  });

  async function save() {
    if (!d.text.trim()) {
      input?.focus();
      return;
    }
    const at = await d.save();
    if (at !== null) onsaved(at);
  }
  function key(e: KeyboardEvent) {
    const button = (e.target as HTMLElement).tagName === "BUTTON";
    if (e.key === "Enter" && !button) {
      e.preventDefault();
      if (d.picking) d.picking = false;
      else void save();
    }
    if (e.key === "Escape") {
      // One step back, not the whole notch.
      e.stopPropagation();
      if (d.picking) d.picking = false;
      else d.on = false;
    }
  }

  function choose() {
    onfile(true);
    file?.click();
  }
  /** Your own picture: its middle, made small here. Only that small copy is
   *  kept, never where the file is. */
  async function picked() {
    const f = file?.files?.[0];
    if (file) file.value = "";
    onfile(false);
    if (!f) return;
    try {
      const b = await createImageBitmap(f);
      const s = Math.min(b.width, b.height);
      const c = document.createElement("canvas");
      c.width = c.height = 128;
      const g = c.getContext("2d")!;
      g.imageSmoothingQuality = "high";
      g.drawImage(b, (b.width - s) / 2, (b.height - s) / 2, s, s, 0, 0, 128, 128);
      b.close();
      d.picture = c.toDataURL("image/webp", 0.85);
      d.auto = false;
      d.error = "";
    } catch {
      d.error = "That file isn't a picture we can open.";
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="nform" class:picking={d.picking} onkeydown={key}>
  <div class="name">
    <button class="tile" aria-label="Icon and color" aria-expanded={d.picking} onclick={() => (d.picking = !d.picking)}>
      {#key d.auto ? d.icon : ""}<span class="turn"><Badge r={d} size={42} /></span>{/key}
    </button>
    <input
      bind:this={input}
      placeholder="What to remember"
      maxlength="200"
      autocomplete="off"
      aria-label="What to remember"
      value={d.text}
      oninput={(e) => d.type(e.currentTarget.value)}
    />
  </div>
  {#if d.picking}
    <Picker {d} />
    <div class="foot">
      <button class="own" class:on={d.picture} onclick={choose}>
        <i style:background-image={d.picture ? `url("${d.picture}")` : null}>
          {#if !d.picture}<svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14" /></svg>{/if}
        </i>
        {d.picture ? "Change picture" : "Your own picture"}
      </button>
      <span class="err">{d.error}</span>
      <button class="y" onclick={() => (d.picking = false)}>Done</button>
    </div>
    <input class="file" type="file" accept="image/*" tabindex="-1" aria-hidden="true" bind:this={file} onchange={picked} oncancel={() => onfile(false)} />
  {:else}
    <div class="seg" role="radiogroup" aria-label="How to set it">
      <button role="radio" aria-checked={d.mode === "at"} onclick={() => (d.mode = "at")}>At a time</button>
      <button role="radio" aria-checked={d.mode === "in"} onclick={() => (d.mode = "in")}>Countdown</button>
    </div>
    <div class="when">
      <div class="drums">
        {#if d.mode === "in"}
          <Drum label="Hours" n={24} top={23} show={String} value={Math.floor(d.dur / 60)} onset={(v) => d.setDur(v * 60 + (d.dur % 60))} />
          <span class="un">h</span>
          <Drum label="Minutes" n={60} top={59} show={two} value={d.dur % 60} onset={(v) => d.setDur(Math.floor(d.dur / 60) * 60 + v)} />
          <span class="un">min</span>
        {:else}
          {#if H24}
            <Drum label="Hour" n={24} top={23} show={two} value={d.h} onset={(v) => (d.h = v)} />
          {:else}
            <Drum
              label="Hour"
              n={12}
              top={12}
              show={(v) => String(v || 12)}
              typed={(v) => (v >= 1 && v <= 12 ? v % 12 : null)}
              value={d.h % 12}
              onset={(v) => (d.h = v + (d.h >= 12 ? 12 : 0))}
            />
          {/if}
          <span class="c">:</span>
          <Drum label="Minute" n={60} top={59} show={two} value={d.m} onset={(v) => (d.m = v)} />
          {#if !H24}
            <Drum label="AM or PM" ap n={2} top={1} show={(v) => (v ? "PM" : "AM")} value={d.h >= 12 ? 1 : 0} onset={(v) => (d.h = (d.h % 12) + v * 12)} />
          {/if}
        {/if}
      </div>
      <div class="say" aria-live="polite">
        {#if d.mode === "in"}
          <b>{dayName(when.at, now) === "Today" ? "" : `${dayName(when.at, now)}, `}{timeOf(when.at)}</b>That's when it's done
        {:else}
          <b>{dayName(when.at, now)}</b>{when.rolled ? `${timeOf(when.at)} is over for today` : `In ${span(mins)}`}
        {/if}
      </div>
    </div>
    <div class="chips">
      {#if d.mode === "in"}
        {#each [5, 15, 30, 60, 120] as n}
          <button aria-pressed={d.dur === n} onclick={() => d.setDur(n)}>{n < 60 ? `${n} min` : `${n / 60} h`}</button>
        {/each}
      {:else}
        {#each days as c (c.name)}
          <button
            aria-pressed={when.at === c.at}
            onclick={() => {
              d.day = c.day;
              d.h = c.h;
              d.m = 0;
            }}>{c.name}</button
          >
        {/each}
      {/if}
    </div>
    <div class="foot">
      {#if d.error}
        <span class="err">{d.error}</span>
      {:else}
        <button class="sw" role="switch" aria-checked={d.alarm} onclick={() => (d.alarm = !d.alarm)}><i></i>Ring until I answer</button>
        <span class="sp"></span>
      {/if}
      <button class="no" onclick={() => (d.on = false)}>Cancel</button>
      <button class="y" disabled={!d.text.trim()} onclick={save}>{d.id ? "Save" : d.mode === "in" ? "Start" : "Add"}</button>
    </div>
  {/if}
</div>

<style>
  .own svg {
    width: 21px;
    height: 21px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.9;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .foot .own {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 5px 13px 5px 6px;
    background: rgba(255, 255, 255, 0.09);
  }
  .own i {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.14) center / cover;
  }
  .own.on i {
    box-shadow: 0 0 0 2px var(--k);
  }
  .own svg {
    width: 16px;
  }
  .file {
    display: none;
  }
</style>
