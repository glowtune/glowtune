<script lang="ts">
  // A thin bar you can drag: the song position and the volume on the notch.
  // It is as thin as the old progress bar; touched, it grows a little, shows a
  // knob and, while dragging, a bubble with the value.
  import { invoke } from "@tauri-apps/api/core";

  let {
    value,
    label,
    text,
    bubble,
    step = 0.05,
    oninput,
    oncommit,
  }: {
    /** 0..1 */
    value: number;
    label: string;
    /** Spoken value for screen readers ("1:12 of 3:34", "70 percent"). */
    text: string;
    /** What the bubble says for a position 0..1 while dragging. */
    bubble: (f: number) => string;
    /** One arrow-key press, as a share of the bar. */
    step?: number;
    /** Every move while dragging (and for a key press). */
    oninput?: (f: number) => void;
    /** The final value: let go, or a key press. */
    oncommit?: (f: number) => void;
  } = $props();

  let rail: HTMLDivElement | undefined = $state();
  let drag = $state<number | null>(null);
  const shown = $derived(Math.min(1, Math.max(0, drag ?? value)));

  function at(e: PointerEvent): number {
    const r = rail?.getBoundingClientRect();
    if (!r || !r.width) return 0;
    return Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
  }

  // While a button is held the notch stays open and keeps the mouse, even if
  // the cursor slips off its edge (notch.rs).
  function grab(on: boolean) {
    invoke("notch_grab", { on }).catch(() => {});
  }

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = at(e);
    grab(true);
    oninput?.(drag);
  }
  function move(e: PointerEvent) {
    if (drag === null) return;
    drag = at(e);
    oninput?.(drag);
  }
  function up(e: PointerEvent) {
    if (drag === null) return;
    const f = at(e);
    drag = null;
    grab(false);
    oncommit?.(f);
  }
  function lost() {
    if (drag === null) return;
    const f = drag;
    drag = null;
    grab(false);
    oncommit?.(f);
  }
  function key(e: KeyboardEvent) {
    let f = value;
    if (e.key === "ArrowRight" || e.key === "ArrowUp") f += step;
    else if (e.key === "ArrowLeft" || e.key === "ArrowDown") f -= step;
    else if (e.key === "Home") f = 0;
    else if (e.key === "End") f = 1;
    else return;
    e.preventDefault();
    f = Math.min(1, Math.max(0, f));
    oninput?.(f);
    oncommit?.(f);
  }
</script>

<div
  class="bar"
  class:drag={drag !== null}
  role="slider"
  tabindex="0"
  aria-label={label}
  aria-valuemin="0"
  aria-valuemax="100"
  aria-valuenow={Math.round(shown * 100)}
  aria-valuetext={text}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={lost}
  onlostpointercapture={lost}
  onkeydown={key}
>
  <div class="rail" bind:this={rail}>
    <i class="fill" style:width={`${shown * 100}%`}></i>
    <b class="knob" style:left={`${shown * 100}%`}></b>
  </div>
  <span class="tip" style:left={`${shown * 100}%`}>{bubble(shown)}</span>
</div>

<style>
  .bar {
    position: relative;
    height: 18px;
    display: flex;
    align-items: center;
    cursor: pointer;
    touch-action: none;
    min-width: 0;
  }
  .rail {
    position: relative;
    flex: 1;
    height: 4px;
    border-radius: 3px;
    background: rgba(255, 255, 255, 0.12);
    transition: height 0.12s;
  }
  .fill {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: 3px;
    background: linear-gradient(90deg, var(--c1), var(--c3));
  }
  .knob {
    position: absolute;
    top: 50%;
    width: 12px;
    height: 12px;
    margin: -6px 0 0 -6px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 6px rgba(0, 0, 0, 0.5);
    transform: scale(0);
    transition: transform 0.12s;
  }
  .bar:hover .rail,
  .bar.drag .rail,
  .bar:focus-visible .rail {
    height: 6px;
  }
  .bar:hover .knob,
  .bar.drag .knob,
  .bar:focus-visible .knob {
    transform: scale(1);
  }
  .bar:focus-visible {
    outline: 2px solid color-mix(in oklab, var(--c1) 70%, white);
    outline-offset: 3px;
    border-radius: 6px;
  }
  .tip {
    position: absolute;
    bottom: 19px;
    transform: translateX(-50%);
    padding: 2px 7px;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.95);
    color: #0b0a10;
    font-size: 10.5px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.1s;
  }
  .bar.drag .tip {
    opacity: 1;
  }
  @media (prefers-reduced-motion: reduce) {
    .rail,
    .knob,
    .tip {
      transition-duration: 0.01s;
    }
  }
</style>
