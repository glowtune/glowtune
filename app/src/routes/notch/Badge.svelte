<script lang="ts">
  // A reminder's badge: its icon on its color, or its picture. While a
  // countdown runs (`left` 1 → 0) the outline runs down with it.
  import { colorFor, iconFor } from "./look";

  let { r, size = 32, left = null }: { r: { icon?: string; color?: string; picture?: string }; size?: number; left?: number | null } = $props();
  const RING = "M12 1.5h5A5.5 5.5 0 0 1 22.5 7v10a5.5 5.5 0 0 1-5.5 5.5H7A5.5 5.5 0 0 1 1.5 17V7A5.5 5.5 0 0 1 7 1.5z";
</script>

<span class="badge" class:pic={r.picture} class:run={left !== null} style:--k={colorFor(r)} style:--s="{size}px" aria-hidden="true">
  <i style:background-image={r.picture ? `url("${r.picture}")` : null}></i>
  {#if !r.picture}
    <!-- Our own drawings (icons.ts), nothing typed by anyone. -->
    <svg class="g" viewBox="0 0 24 24">{@html iconFor(r.icon).svg}</svg>
  {/if}
  {#if left !== null}
    <svg class="r" viewBox="0 0 24 24"><path class="t" d={RING} /><path d={RING} pathLength="100" stroke-dasharray="{(left * 100).toFixed(2)} 200" /></svg>
  {/if}
</span>

<style>
  .badge {
    position: relative;
    flex: none;
    width: var(--s);
    height: var(--s);
    display: grid;
    place-items: center;
    color: #14101a;
  }
  i {
    position: absolute;
    inset: 0;
    border-radius: 30%;
    background: var(--k) center / cover;
  }
  .pic i {
    box-shadow: 0 0 0 calc(var(--s) * 0.06) var(--k);
  }
  .g {
    position: relative;
    width: 66%;
    height: 66%;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .run {
    color: color-mix(in oklab, var(--k) 82%, white);
  }
  .run i {
    background-color: color-mix(in oklab, var(--k) 20%, #0d0b12);
  }
  .run.pic i {
    inset: 17%;
    box-shadow: none;
  }
  .run .g {
    width: 56%;
    height: 56%;
    stroke-width: 2.2;
  }
  .r {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    fill: none;
    stroke: var(--k);
    stroke-width: 2.3;
    stroke-linecap: round;
  }
  .r .t {
    opacity: 0.25;
  }
</style>
