<script lang="ts">
  // The album cover sized to the screen, as the wallpapers show it (Aurora,
  // Living cover, Silk, Dots): the whole cover at the screen's height (as
  // wide, on a tall screen), nothing cut off, its left and right edges
  // melting into a soft, blurred, darker copy that fills the rest.
  //
  // Both pictures are drawn once per cover into canvases: the side fade is
  // baked into the cover's alpha and the blur into a tiny copy that the
  // compositor stretches. So nothing here runs a CSS mask or filter, and the
  // layers stay plain textures even when a parent moves or scales them.
  // A new cover fades in over the old one.
  import { fade } from "svelte/transition";

  let {
    src,
    dim = 1,
  }: {
    src: string | null;
    /** Brightness of the sharp cover (1 = as is). */
    dim?: number;
  } = $props();

  type Layer = { id: number; fill: HTMLCanvasElement; fit: HTMLCanvasElement };
  let layers: Layer[] = $state([]);
  let made = 0;

  /** Safari's engine (macOS) has no canvas filters: darken by painting black
   *  over what's drawn (its see-through parts stay see-through). */
  function darken(c: CanvasRenderingContext2D, w: number, h: number, bright: number) {
    if (bright >= 1) return;
    c.save();
    c.globalCompositeOperation = "source-atop";
    c.fillStyle = `rgba(0,0,0,${1 - bright})`;
    c.fillRect(0, 0, w, h);
    c.restore();
  }

  async function bake(url: string, bright: number): Promise<Omit<Layer, "id">> {
    const img = new Image();
    img.decoding = "async";
    img.src = url;
    await img.decode();
    const w = img.naturalWidth,
      h = img.naturalHeight;
    if (!w || !h) throw new Error("empty cover");

    // The sharp cover, no taller than the screen's pixels, its sides faded.
    const most = Math.min(2160, Math.max(256, Math.round(window.innerHeight * (window.devicePixelRatio || 1))));
    const k = Math.min(1, most / h);
    const fit = document.createElement("canvas");
    fit.width = Math.max(1, Math.round(w * k));
    fit.height = Math.max(1, Math.round(h * k));
    const f = fit.getContext("2d")!;
    const filters = Reflect.has(f, "filter");
    if (bright !== 1 && filters) f.filter = `brightness(${bright})`;
    f.drawImage(img, 0, 0, fit.width, fit.height);
    if (filters) f.filter = "none";
    else darken(f, fit.width, fit.height, bright);
    f.globalCompositeOperation = "destination-in";
    const g = f.createLinearGradient(0, 0, fit.width, 0);
    g.addColorStop(0, "rgba(0,0,0,0)");
    g.addColorStop(0.14, "#000");
    g.addColorStop(0.86, "#000");
    g.addColorStop(1, "rgba(0,0,0,0)");
    f.fillStyle = g;
    f.fillRect(0, 0, fit.width, fit.height);

    // The soft copy: the middle of the cover blurred until it is only colour
    // (no faces or shapes left, so the screen never shows the picture twice,
    // one sharp and one blocky), at 128 px, then the inner 96 px kept so the
    // blur's see-through rim is cut away.
    const big = document.createElement("canvas");
    big.width = big.height = 128;
    const b = big.getContext("2d")!;
    const side = Math.min(w, h);
    if (filters) {
      b.filter = "blur(11px) saturate(1.3) brightness(0.55)";
      b.drawImage(img, (w - side) / 2, (h - side) / 2, side, side, 0, 0, 128, 128);
    } else {
      // No filters: blur by way of a tiny copy stretched back smoothly.
      const tiny = document.createElement("canvas");
      tiny.width = tiny.height = 8;
      const t = tiny.getContext("2d")!;
      t.imageSmoothingQuality = "high";
      t.drawImage(img, (w - side) / 2, (h - side) / 2, side, side, 0, 0, 8, 8);
      b.imageSmoothingQuality = "high";
      b.drawImage(tiny, 0, 0, 128, 128);
      darken(b, 128, 128, 0.55);
    }
    const fill = document.createElement("canvas");
    fill.width = fill.height = 96;
    fill.getContext("2d")!.drawImage(big, 16, 16, 96, 96, 0, 0, 96, 96);

    fill.className = "fill";
    fit.className = "fit";
    return { fill, fit };
  }

  $effect(() => {
    const url = src;
    const bright = dim;
    if (!url) {
      layers = [];
      return;
    }
    const id = ++made;
    bake(url, bright)
      .then((l) => {
        if (id === made) layers = [{ id, ...l }];
      })
      .catch(() => {});
  });

  function put(node: HTMLElement, el: HTMLCanvasElement) {
    node.append(el);
  }
</script>

<div class="fitted">
  {#each layers as l (l.id)}
    <div class="layer" transition:fade={{ duration: 1400 }}>
      <div class="slot" use:put={l.fill}></div>
      <div class="slot" use:put={l.fit}></div>
    </div>
  {/each}
</div>

<style>
  .fitted,
  .layer,
  .slot {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }
  .fitted {
    background: #050407;
  }
  .slot :global(canvas.fill) {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .slot :global(canvas.fit) {
    position: absolute;
    left: 50%;
    top: 50%;
    height: 100%;
    width: auto;
    max-width: 100%;
    object-fit: contain;
    translate: -50% -50%;
  }
</style>
