<script lang="ts">
  // The icon and color of a reminder or of focus: eight colors, any other on
  // the slider, and our own icons.
  import { ICONS } from "./icons";
  import { COLORS, COLOR_NAMES } from "./look";

  let { d }: { d: { icon: string; color: string; hue: number | null; picture?: string; auto: boolean } } = $props();

  function hue(e: Event) {
    d.hue = Number((e.currentTarget as HTMLInputElement).value);
    const c = document.createElement("canvas").getContext("2d", { willReadFrequently: true })!;
    c.fillStyle = `oklch(0.78 0.14 ${d.hue})`;
    c.fillRect(0, 0, 1, 1);
    d.color = "#" + [...c.getImageData(0, 0, 1, 1).data].slice(0, 3).map((v) => v.toString(16).padStart(2, "0")).join("");
    d.auto = false;
  }
</script>

<div class="cols" role="radiogroup" aria-label="Color">
  {#each COLORS as c, i}
    <button
      role="radio"
      style:--q={c}
      aria-label={COLOR_NAMES[i]}
      aria-checked={c === d.color}
      onclick={() => {
        d.color = c;
        d.hue = null;
        d.auto = false;
      }}
    ></button>
  {/each}
  <input class="hue" type="range" min="0" max="360" value={d.hue ?? 200} aria-label="Any color" style:--h={d.hue !== null ? d.color : "#fff"} oninput={hue} />
</div>
<div class="icons" role="radiogroup" aria-label="Icon">
  {#each ICONS as i}
    <button
      role="radio"
      title={i.name}
      aria-label={i.name}
      aria-checked={!d.picture && i.name === d.icon}
      onclick={() => {
        d.icon = i.name;
        d.picture = undefined;
        d.auto = false;
      }}><svg viewBox="0 0 24 24">{@html i.svg}</svg></button
    >
  {/each}
</div>

<style>
  .cols {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 12px;
  }
  .cols button {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: var(--q);
  }
  .cols [aria-checked="true"] {
    box-shadow:
      0 0 0 2px #0d0b12,
      0 0 0 4px #fff;
  }
  .hue {
    appearance: none;
    width: 92px;
    height: 14px;
    margin: 0;
    border-radius: 99px;
    background: linear-gradient(
      90deg,
      oklch(0.78 0.14 0),
      oklch(0.78 0.14 60),
      oklch(0.78 0.14 120),
      oklch(0.78 0.14 180),
      oklch(0.78 0.14 240),
      oklch(0.78 0.14 300),
      oklch(0.78 0.14 360)
    );
  }
  .hue::-webkit-slider-thumb {
    appearance: none;
    width: 20px;
    height: 20px;
    border: 3px solid #fff;
    border-radius: 50%;
    background: var(--h);
    box-shadow: 0 1px 5px rgba(0, 0, 0, 0.5);
  }
  .icons {
    display: grid;
    grid-template-columns: repeat(10, 1fr);
    gap: 5px 3px;
    margin-top: 12px;
  }
  .icons button {
    height: 34px;
    display: grid;
    place-items: center;
    border-radius: 11px;
    color: rgba(244, 241, 251, 0.85);
  }
  .icons button:hover:not([aria-checked="true"]) {
    background: rgba(255, 255, 255, 0.11);
  }
  .icons [aria-checked="true"] {
    background: var(--k);
    color: #14101a;
  }
  .icons svg {
    width: 21px;
    height: 21px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.9;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  button:focus-visible,
  .hue:focus-visible {
    outline: 2px solid #fff;
    outline-offset: 2px;
  }
</style>
