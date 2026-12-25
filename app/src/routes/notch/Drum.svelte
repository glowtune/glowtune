<script lang="ts">
  // Numbers you roll: the mouse wheel, a drag, the arrow keys or just typing.
  // It goes round and round, except `ap` (AM or PM), which has two ends.
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy, tick, untrack } from "svelte";

  let {
    label,
    value,
    n,
    top,
    show,
    typed = (v: number) => (v < n ? v : null),
    ap = false,
    onset,
  }: {
    label: string;
    /** 0 .. n-1 */
    value: number;
    n: number;
    /** The biggest number you'd type (when a digit can't be followed by another). */
    top: number;
    show: (v: number) => string;
    /** The value for a typed number, or null if there's none. */
    typed?: (v: number) => number | null;
    ap?: boolean;
    onset: (v: number) => void;
  } = $props();

  let el: HTMLDivElement | undefined = $state();
  const mod = (v: number) => ((v % n) + n) % n;
  // Where it stands and where it's rolling to; whole numbers are values.
  let pos = $state(untrack(() => value));
  let goal = untrack(() => value);
  let frame = 0;
  let last = 0;
  const step = $derived(ap ? 26 : 33);
  const rows = $derived(Array.from({ length: 5 }, (_, k) => Math.round(pos) + k - 2));

  function roll(t: number) {
    frame = 0;
    const dt = Math.min(0.05, (t - last) / 1000 || 0.016);
    last = t;
    pos += (goal - pos) * (1 - Math.exp(-dt * 18));
    if (Math.abs(goal - pos) < 0.004) pos = goal;
    else frame = requestAnimationFrame(roll);
  }
  function go(to: number) {
    goal = ap ? Math.max(0, Math.min(n - 1, to)) : to;
    if (frame) return;
    last = performance.now();
    frame = requestAnimationFrame(roll);
  }
  function move(to: number) {
    go(to);
    const v = mod(Math.round(goal));
    if (v === value) return;
    onset(v);
    // Not taken (0 min, or past the end): back to what it is.
    void tick().then(() => {
      if (!hold && mod(Math.round(goal)) !== mod(value)) go(near(value));
    });
  }
  /** The shorter way round to `v`. */
  function near(v: number) {
    const c = Math.round(goal);
    const d = mod(v - mod(c));
    return ap ? v : c + (d > n / 2 ? d - n : d);
  }
  // Changed from outside (a chip, the dial): roll there.
  $effect(() => {
    const v = value;
    untrack(() => {
      if (!hold && mod(Math.round(goal)) !== v) go(near(v));
    });
  });

  let turned = 0;
  function wheel(e: WheelEvent) {
    turned += e.deltaY;
    const s = Math.trunc(turned / 60);
    if (!s) return;
    turned -= s * 60;
    move(Math.round(goal) + s);
  }
  function wheels(node: HTMLElement) {
    const on = (e: WheelEvent) => {
      e.preventDefault();
      wheel(e);
    };
    node.addEventListener("wheel", on, { passive: false });
    return { destroy: () => node.removeEventListener("wheel", on) };
  }

  // Held, the notch keeps the mouse even if the cursor slips off it (notch.rs).
  const grab = (on: boolean) => invoke("notch_grab", { on }).catch(() => {});
  let hold: { y: number; from: number; far: number } | null = null;
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    el?.setPointerCapture(e.pointerId);
    hold = { y: e.clientY, from: goal, far: 0 };
    grab(true);
    // (preventDefault below keeps the browser from doing it.)
    el?.focus({ preventScroll: true });
    e.preventDefault();
  }
  function drag(e: PointerEvent) {
    if (!hold) return;
    const d = hold.y - e.clientY;
    hold.far = Math.max(hold.far, Math.abs(d));
    if (hold.far >= 4) move(hold.from + d / step);
  }
  function up(e: PointerEvent) {
    if (!hold) return;
    const tap = hold.far < 4;
    hold = null;
    grab(false);
    const r = el!.getBoundingClientRect();
    const y = e.clientY - r.top - r.height / 2;
    // A click on the number above or below rolls there.
    move(Math.round(goal) + (tap && Math.abs(y) > 18 ? Math.sign(y) : 0));
  }
  function lost() {
    if (!hold) return;
    hold = null;
    grab(false);
    move(Math.round(goal));
  }

  let buf = "";
  let bufTimer: ReturnType<typeof setTimeout> | undefined;
  function beside(by: number) {
    const all = [...(el?.parentElement?.querySelectorAll<HTMLElement>("[role=spinbutton]") ?? [])];
    all[all.indexOf(el!) + by]?.focus();
  }
  function key(e: KeyboardEvent) {
    const k = e.key;
    if (k === "ArrowUp" || k === "ArrowDown") move(Math.round(goal) + (k === "ArrowUp" ? 1 : -1) * (ap ? -1 : 1));
    else if (k === "ArrowRight" || k === "ArrowLeft") beside(k === "ArrowRight" ? 1 : -1);
    else if (ap && /^[ap]$/i.test(k)) move(/p/i.test(k) ? 1 : 0);
    else if (!ap && /^\d$/.test(k)) {
      clearTimeout(bufTimer);
      buf = (buf + k).slice(-2);
      let v = typed(Number(buf));
      if (v === null) {
        buf = k;
        v = typed(Number(k));
      }
      if (v !== null) move(near(v));
      if (buf.length === 2 || Number(buf) * 10 > top) {
        buf = "";
        beside(1);
      } else bufTimer = setTimeout(() => (buf = ""), 1100);
    } else return;
    e.preventDefault();
  }
  onDestroy(() => {
    cancelAnimationFrame(frame);
    clearTimeout(bufTimer);
    if (hold) grab(false);
  });
</script>

<div
  class="drum"
  class:ap
  bind:this={el}
  use:wheels
  role="spinbutton"
  tabindex="0"
  data-keys
  aria-label={label}
  aria-valuenow={value}
  aria-valuetext={show(value)}
  onpointerdown={down}
  onpointermove={drag}
  onpointerup={up}
  onpointercancel={lost}
  onlostpointercapture={lost}
  onkeydown={key}
>
  {#each rows as v, k (k)}
    {@const d = v - pos}
    {@const near = 1 - Math.min(1, Math.abs(d))}
    <b class:mid={k === 2} style:transform="translateY({(d * step).toFixed(1)}px) scale({(1 - (1 - near) * (ap ? 0.24 : 0.46)).toFixed(3)})" style:opacity={(0.5 + near * 0.5).toFixed(3)}
      >{ap && (v < 0 || v >= n) ? "" : show(mod(v))}</b
    >
  {/each}
</div>

<style>
  .drum {
    position: relative;
    width: 52px;
    height: 88px;
    cursor: ns-resize;
    touch-action: none;
    outline: none;
  }
  .ap {
    width: 50px;
    margin-left: 4px;
  }
  b {
    position: absolute;
    inset: 24px 0 auto;
    height: 40px;
    line-height: 40px;
    text-align: center;
    font-size: 36px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .ap b {
    font-size: 21px;
  }
  .drum:focus .mid {
    color: color-mix(in oklab, var(--k) 72%, white);
  }
</style>
