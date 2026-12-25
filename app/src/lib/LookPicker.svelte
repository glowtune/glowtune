<script lang="ts">
  // One section's looks (lyrics, background, clock…) with its Shuffle: off, you
  // pick one look; on, you tick the ones a new song may pick from. Used by the
  // scene's menu, the wallpaper's panel and Settings → Your screens. With
  // `tile`, each look is a small picture instead of a chip.
  import type { Snippet } from "svelte";
  import type { Choice } from "./sceneLooks";
  import type { ShuffleSec } from "./screens";

  let {
    list,
    cur,
    sec,
    what,
    onpick,
    onsec,
    onroll,
    tile,
  }: {
    list: Choice[];
    /** The look it has now. */
    cur: string;
    sec: ShuffleSec;
    /** "clock", "lyrics look"… for the labels. */
    what: string;
    onpick: (id: string) => void;
    onsec: (sec: ShuffleSec) => void;
    onroll: () => void;
    tile?: Snippet<[string]>;
  } = $props();

  const DICE = "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM8.5 8.5h.01M15.5 8.5h.01M12 12h.01M8.5 15.5h.01M15.5 15.5h.01";
  const TICK = "M5 12.5l4.5 4.5L19 7.5";
  // Switching on starts with the look you have now ticked.
  const turn = (on: boolean) => onsec({ on, picks: on && sec.picks.length === 0 ? [cur] : sec.picks });
  const flip = (id: string) =>
    onsec({ ...sec, picks: sec.picks.includes(id) ? sec.picks.filter((p) => p !== id) : [...sec.picks, id] });
</script>

<div class="picker">
  <div class="line">
    <span class="shl"><svg viewBox="0 0 24 24" aria-hidden="true"><path d={DICE} /></svg>Shuffle</span>
    <span class="shr">
      {#if sec.on}<button class="roll" title="Pick a new one now" aria-label={`Roll a new ${what} now`} onclick={onroll}><svg viewBox="0 0 24 24" aria-hidden="true"><path d={DICE} /></svg></button>{/if}
      <input type="checkbox" role="switch" aria-label={`Shuffle the ${what}`} checked={sec.on} onchange={(e) => turn(e.currentTarget.checked)} />
    </span>
  </div>
  <div class={tile ? "tiles" : "chips"} class:ticks={sec.on} role={sec.on ? "group" : "radiogroup"} aria-label={sec.on ? `Looks in your ${what} shuffle` : what}>
    {#each list as c (c.id)}
      {@const on = sec.on ? sec.picks.includes(c.id) : cur === c.id}
      <button
        role={sec.on ? "checkbox" : "radio"}
        aria-checked={on}
        class:on
        class:left={sec.on && !on}
        class:playing={sec.on && cur === c.id}
        onclick={() => (sec.on ? flip(c.id) : onpick(c.id))}
      >
        {#if tile}<span class="pic">{@render tile(c.id)}{#if sec.on && on}<svg class="tk" viewBox="0 0 24 24" aria-hidden="true"><path d={TICK} /></svg>{/if}</span><span class="nm">{c.name}</span>
        {:else}{#if sec.on && on}<svg class="tk" viewBox="0 0 24 24" aria-hidden="true"><path d={TICK} /></svg>{/if}{c.name}{/if}
      </button>
    {/each}
  </div>
  {#if sec.on}
    <div class="line count">
      <span>{sec.picks.length} of {list.length} in your shuffle</span>
      <span class="links"><button onclick={() => onsec({ ...sec, picks: list.map((c) => c.id) })}>All</button><button onclick={() => onsec({ ...sec, picks: [] })}>None</button></span>
    </div>
    {#if sec.picks.length < 2}<p class="warn">Tick at least two looks, or nothing will change.</p>{/if}
  {/if}
</div>

<style>
  .picker {
    display: grid;
    gap: 12px;
    min-width: 0;
  }
  button {
    font: inherit;
    color: inherit;
  }
  .line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: 13.5px;
  }
  .shl,
  .shr {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .shl {
    font-weight: 600;
  }
  .shl svg,
  .roll svg {
    width: 15px;
    height: 15px;
  }
  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .roll {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 50%;
    background: transparent;
    cursor: pointer;
  }
  .roll:hover {
    background: rgba(255, 255, 255, 0.1);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chips button {
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: transparent;
    border-radius: 999px;
    padding: 5px 11px;
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .chips button.on {
    background: linear-gradient(135deg, var(--c1), var(--c2));
    border-color: transparent;
  }
  .ticks button.left {
    opacity: 0.5;
  }
  .chips button.playing {
    outline: 2px solid color-mix(in oklab, var(--c1) 70%, white);
    outline-offset: 1px;
    opacity: 1;
  }
  .chips .tk {
    width: 11px;
    height: 11px;
    margin-right: 4px;
    vertical-align: -1px;
    stroke-width: 3;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px 8px;
  }
  .tiles button {
    display: grid;
    gap: 5px;
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
    cursor: pointer;
  }
  .pic {
    position: relative;
    display: block;
    aspect-ratio: 16 / 10;
    border-radius: 8px;
    overflow: hidden;
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.12);
  }
  .tiles button:hover .pic {
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.35);
  }
  .tiles button.on .pic,
  .tiles button.playing .pic {
    box-shadow: 0 0 0 2px color-mix(in oklab, var(--c1) 75%, white);
  }
  .tiles.ticks button.on:not(.playing) .pic {
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.4);
  }
  .tiles button.playing {
    opacity: 1;
  }
  .tiles .tk {
    position: absolute;
    top: 4px;
    right: 4px;
    width: 16px;
    height: 16px;
    padding: 3px;
    border-radius: 50%;
    background: color-mix(in oklab, var(--c1) 80%, black);
    stroke: #fff;
    stroke-width: 3.5;
  }
  .nm {
    font-size: 12px;
    font-weight: 600;
    opacity: 0.8;
  }
  .tiles button.on .nm {
    opacity: 1;
  }
  .count {
    font-size: 12.5px;
    color: rgba(255, 255, 255, 0.6);
  }
  .links button {
    border: 0;
    background: none;
    font-weight: 650;
    padding: 2px 6px;
    cursor: pointer;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .warn {
    margin: 0;
    font-size: 12.5px;
    line-height: 17px;
    color: #ffc27a;
  }
  button:focus-visible,
  input:focus-visible {
    outline: 2px solid #fff;
    outline-offset: 2px;
  }
  input {
    appearance: none;
    flex: none;
    position: relative;
    width: 38px;
    height: 22px;
    margin: 0;
    border-radius: 11px;
    background: rgba(255, 255, 255, 0.16);
    cursor: pointer;
    transition: background 180ms ease;
  }
  input::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    transition: transform 180ms ease;
  }
  input:checked {
    background: linear-gradient(135deg, var(--c1), var(--c2));
  }
  input:checked::after {
    transform: translateX(16px);
  }
</style>
