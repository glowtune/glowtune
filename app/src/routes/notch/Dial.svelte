<script lang="ts">
  // The countdown's dial: once round is an hour, go round again for the next.
  // Turn it, tap the ring, roll the wheel over it or use the arrow keys.
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy } from "svelte";
  import { span } from "./look";

  let { value, max, onset }: { value: number; max: number; onset: (min: number) => void } = $props();

  const TAU = Math.PI * 2;
  const at = (r: number, a: number) => [98 + r * Math.sin(a), 98 - r * Math.cos(a)];
  const TICKS = Array.from({ length: 60 }, (_, i) => {
    const [x1, y1] = at(i % 5 ? 77 : 74, (i / 60) * TAU);
    const [x2, y2] = at(86, (i / 60) * TAU);
    return { x1, y1, x2, y2, big: i % 5 === 0 };
  });
  const m = $derived(value % 60 || (value >= 60 ? 60 : 0));
  const full = $derived(value > 60);
  const arc = $derived.by(() => {
    const a = Math.min(0.9999, m / 60) * TAU;
    const [x, y] = at(80, a);
    return { x, y, d: `M98 18A80 80 0 ${a > Math.PI ? 1 : 0} 1 ${x} ${y}` };
  });

  let el: SVGSVGElement | undefined = $state();
  let turn: { a: number; v: number } | null = null;
  const angle = (e: PointerEvent) => {
    const r = el!.getBoundingClientRect();
    return Math.atan2(e.clientX - r.left - r.width / 2, -(e.clientY - r.top - r.height / 2));
  };
  const keep = (v: number) => Math.max(1, Math.min(max, v));
  const grab = (on: boolean) => invoke("notch_grab", { on }).catch(() => {});

  function down(e: PointerEvent) {
    if (e.button !== 0 || !el) return;
    el.setPointerCapture(e.pointerId);
    grab(true);
    const a = angle(e);
    const r = el.getBoundingClientRect();
    let v = value;
    // A tap on the ring jumps there; from there on, turning adds up.
    if (Math.hypot(e.clientX - r.left - 98, e.clientY - r.top - 98) > 58) {
      const min = Math.round((((a + TAU) % TAU) / TAU) * 60) || 60;
      v = keep(Math.floor((value - 1) / 60) * 60 + min);
      onset(v);
    }
    turn = { a, v };
  }
  function move(e: PointerEvent) {
    if (!turn) return;
    const a = angle(e);
    let d = a - turn.a;
    if (d > Math.PI) d -= TAU;
    if (d < -Math.PI) d += TAU;
    turn = { a, v: keep(turn.v + (d / TAU) * 60) };
    if (Math.round(turn.v) !== value) onset(Math.round(turn.v));
  }
  function up() {
    if (!turn) return;
    turn = null;
    grab(false);
  }
  function wheels(node: SVGSVGElement) {
    const on = (e: WheelEvent) => {
      e.preventDefault();
      onset(keep(value - Math.sign(e.deltaY)));
    };
    node.addEventListener("wheel", on, { passive: false });
    return { destroy: () => node.removeEventListener("wheel", on) };
  }
  function key(e: KeyboardEvent) {
    const by = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1, PageUp: 5, PageDown: -5 }[e.key];
    if (!by) return;
    onset(keep(value + by));
    e.preventDefault();
  }
  onDestroy(up);
</script>

<svg
  class="dial"
  viewBox="0 0 196 196"
  bind:this={el}
  use:wheels
  role="slider"
  tabindex="0"
  data-keys
  aria-label="How long"
  aria-valuemin={1}
  aria-valuemax={max}
  aria-valuenow={value}
  aria-valuetext={span(value)}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onlostpointercapture={up}
  onkeydown={key}
>
  <circle class="bed" cx="98" cy="98" r="93" />
  {#if full}<circle class="full" cx="98" cy="98" r="80" />{/if}
  <path class="arc" d={arc.d} />
  {#each TICKS as t, i}
    <line class:big={t.big} class:lit={full || i <= m} x1={t.x1} y1={t.y1} x2={t.x2} y2={t.y2} />
  {/each}
  <circle class="hand" r="9" cx={arc.x} cy={arc.y} />
  <text x="98" y="102">{value < 60 ? value : `${Math.floor(value / 60)}:${String(value % 60).padStart(2, "0")}`}</text>
  <text class="s" x="98" y="122">{value < 60 ? "min" : "hours"}</text>
</svg>

<style>
  .dial {
    display: block;
    width: 196px;
    height: 196px;
    margin-top: 6px;
    touch-action: none;
    cursor: grab;
    outline: none;
  }
  .dial:active {
    cursor: grabbing;
  }
  .bed {
    fill: rgba(255, 255, 255, 0.06);
  }
  .arc,
  .full {
    fill: none;
    stroke: var(--k);
    stroke-width: 22;
  }
  .full {
    stroke: color-mix(in oklab, var(--k) 45%, #14101a);
  }
  line {
    stroke: rgba(255, 255, 255, 0.3);
    stroke-width: 1.6;
  }
  .big {
    stroke: rgba(255, 255, 255, 0.75);
    stroke-width: 2.4;
  }
  .lit {
    stroke: rgba(20, 16, 26, 0.55);
  }
  .hand {
    fill: #fff;
    filter: drop-shadow(0 1px 4px rgba(0, 0, 0, 0.6));
  }
  .dial:focus-visible .hand {
    stroke: color-mix(in oklab, var(--k) 45%, #14101a);
    stroke-width: 2.5;
  }
  text {
    fill: var(--ink);
    text-anchor: middle;
    font: 600 25px "Segoe UI Variable Display", "Segoe UI", sans-serif;
    font-variant-numeric: tabular-nums;
  }
  .s {
    font: 12px "Segoe UI Variable Text", "Segoe UI", sans-serif;
    fill: var(--mute);
  }
</style>
