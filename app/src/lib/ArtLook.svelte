<script lang="ts">
  import { onDestroy } from "svelte";
  // The newer album art looks for the desktop scene, drawn with plain CSS and
  // the browser's own animations (no libraries, nothing per frame):
  //
  //   cassette  the cover is the tape's label; the reels turn while it plays
  //   cd        a jewel case with the disc sliding out
  //   polaroid  a snapshot with tape and the title written under it
  //   stack     this cover on top of the last three
  //
  // On a new song each look changes in its own way: the tape slides out left
  // and the next slides in from the right; the disc goes back in its case and
  // the next case brings its disc out; the photo fades and the next one
  // develops slowly; the top page flips over like a notepad page. If the
  // cover only changes size or sharpness for the same song, it is swapped
  // quietly. The last covers the Stack shows are kept in memory for this run
  // only (nothing is saved).
  let {
    kind,
    src,
    songKey,
    coverKey = "",
    title,
    playing,
  }: {
    kind: "cassette" | "cd" | "polaroid" | "stack";
    /** The cover. */
    src: string | null;
    /** Changes when the song does (not when only the cover's size does). */
    songKey: string;
    /** Names the cover itself (its small, first version): changes only when the picture really is another one, not when a sharper copy of it arrives. */
    coverKey?: string;
    title: string;
    playing: boolean;
  } = $props();

  let root: HTMLDivElement | undefined = $state();
  let hist: (string | null)[] = []; // the covers before this one, newest first
  let shownKind = "";
  let shownKey: string | null = null;
  let shownSrc: string | null | undefined;
  let busy = false;
  // A song change reaches us in pieces: the title first, the new cover a
  // moment later (Automix and web players are slow at this). So a change
  // waits a beat (SETTLE_MS) for the rest to arrive, and a new title with the
  // old cover waits up to COVER_WAIT_MS for the cover, so the new photo is
  // never developed with the old song's picture. The cover is also decoded
  // before the swap starts, so nothing blinks in half-loaded.
  const SETTLE_MS = 260;
  const COVER_WAIT_MS = 1600;
  let shownCover = "";
  let pendingId = "";
  let pendingAt = 0;
  let coverSwapAt = 0; // a cover came in alone just now (before its title)
  let waitTimer: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => clearTimeout(waitTimer));
  const ready = (url: string | null | undefined) =>
    url
      ? Promise.race([
          new Promise<void>((res) => {
            const i = new Image();
            i.src = url;
            i.decode().then(() => res(), () => res());
          }),
          new Promise<void>((res) => setTimeout(res, 2000)),
        ])
      : Promise.resolve();

  const reduce = matchMedia("(prefers-reduced-motion: reduce)");
  const u = (n: number) => "calc(" + n + " * var(--u))";
  const cssCover = (url: string | null | undefined) =>
    url ? "url(\"" + url.replace(/["\\\n\r]/g, (c) => encodeURIComponent(c)) + "\") center / cover no-repeat" : "linear-gradient(135deg, var(--c1), var(--c2))";

  const HTML = {
    cassette:
      '<div class="sq"><div class="cas"><i class="sc a"></i><i class="sc b"></i><i class="sc c"></i><i class="sc d"></i><div class="lab"><em></em></div><div class="win"></div><i class="reel l"></i><i class="reel r"></i><div class="foot"></div></div></div>',
    cd: '<div class="sq cd"><div class="disc"></div><div class="case"><div class="hinge"></div><div class="cvr"></div><div class="shine"></div></div></div>',
    polaroid: '<div class="sq"><div class="pol"><div class="tape"></div><div class="ph"><div class="dev"></div></div><div class="hand"></div></div></div>',
  };
  function build(k: typeof kind, cover: string | null, name: string): HTMLElement {
    const d = document.createElement("div");
    if (k === "stack") {
      d.innerHTML = '<div class="sq"><div class="stk"></div></div>';
      const stk = d.querySelector(".stk")!;
      [3, 2, 1, 0].forEach((n) => {
        const c = document.createElement("div");
        c.className = "sc2 sl" + (n + 1);
        c.style.zIndex = String(4 - n);
        c.style.background = cssCover(n === 0 ? cover : (hist[n - 1] ?? null));
        stk.appendChild(c);
      });
    } else {
      d.innerHTML = HTML[k];
      const em = d.querySelector(".lab em, .hand");
      if (em) em.textContent = name;
    }
    const sq = d.firstElementChild as HTMLElement;
    sq.style.setProperty("--cover", cssCover(cover));
    return sq;
  }

  const anim = (el: Element, kf: Keyframe[], o: KeyframeAnimationOptions) =>
    reduce.matches ? Promise.resolve() : el.animate(kf, { fill: "forwards", easing: "cubic-bezier(.45,0,.2,1)", ...o }).finished;
  const absolute = (el: HTMLElement) => {
    el.style.position = "absolute";
    el.style.left = "0";
    el.style.top = "0";
    return el;
  };
  function settle(z: HTMLElement, old: Element, nw: HTMLElement) {
    old.remove();
    nw.style.position = "relative";
    nw.style.left = nw.style.top = "";
    nw.getAnimations().forEach((a) => {
      a.commitStyles();
      a.cancel();
    });
    void z;
  }

  const SWAP = {
    // The tape slides off to the left; the next one slides in from the right.
    async cassette(z: HTMLElement, cover: string | null, name: string) {
      const old = z.querySelector(".sq") as HTMLElement;
      const nw = absolute(build("cassette", cover, name));
      z.insertBefore(nw, old.nextSibling);
      await Promise.all([
        anim(old, [{ translate: "0 0", opacity: 1 }, { translate: u(-62) + " 0", opacity: 0 }], { duration: 760 }),
        anim(nw, [{ translate: u(62) + " 0", opacity: 0 }, { translate: "0 0", opacity: 1 }], { duration: 820, delay: 140 }),
      ]);
      settle(z, old, nw);
    },
    // The disc slides back into its case, the case moves off, the next one arrives and slides its disc out.
    async cd(z: HTMLElement, cover: string | null, name: string) {
      const old = z.querySelector(".sq") as HTMLElement;
      const nw = absolute(build("cd", cover, name));
      z.insertBefore(nw, old.nextSibling);
      const od = old.querySelector(".disc")!;
      const nd = nw.querySelector(".disc") as HTMLElement;
      nd.style.translate = u(-12) + " 0";
      nw.style.opacity = "0";
      await anim(od, [{ translate: "0 0" }, { translate: u(-12) + " 0" }], { duration: 480 });
      await Promise.all([
        anim(old, [{ translate: "0 0", opacity: 1 }, { translate: u(-40) + " 0", opacity: 0 }], { duration: 560 }),
        anim(nw, [{ translate: u(40) + " 0", opacity: 0 }, { translate: "0 0", opacity: 1 }], { duration: 600, delay: 80 }),
      ]);
      await anim(nd, [{ translate: u(-12) + " 0" }, { translate: "0 0" }], { duration: 520 });
      nd.style.translate = "";
      settle(z, old, nw);
    },
    // The old photo fades; the new one comes up blank and develops slowly.
    async polaroid(z: HTMLElement, cover: string | null, name: string) {
      const old = z.querySelector(".sq") as HTMLElement;
      const nw = absolute(build("polaroid", cover, name));
      z.insertBefore(nw, old.nextSibling);
      const dev = nw.querySelector(".dev") as HTMLElement;
      const hand = nw.querySelector(".hand") as HTMLElement;
      nw.style.opacity = "0";
      dev.style.opacity = "0";
      hand.style.opacity = "0";
      await anim(old, [{ opacity: 1, translate: "0 0" }, { opacity: 0, translate: "0 " + u(1.2) }], { duration: 520 });
      await anim(nw, [{ opacity: 0, translate: "0 " + u(-1.4) }, { opacity: 1, translate: "0 0" }], { duration: 420 });
      await Promise.all([
        anim(
          dev,
          [
            { opacity: 0, filter: "brightness(2.4) saturate(0) blur(7px)" },
            { opacity: 0.75, filter: "brightness(1.5) saturate(.35) blur(3px)", offset: 0.55 },
            { opacity: 1, filter: "brightness(1) saturate(1) blur(0)" },
          ],
          { duration: 3400, easing: "cubic-bezier(.35,.1,.55,1)" },
        ),
        anim(hand, [{ opacity: 0 }, { opacity: 0, offset: 0.8 }, { opacity: 1 }], { duration: 3400 }),
      ]);
      settle(z, old, nw);
      dev.style.opacity = "";
      hand.style.opacity = "";
    },
    // The top page flips up like a notepad page; the next cover is already underneath.
    async stack(z: HTMLElement, cover: string | null) {
      const stk = z.querySelector(".stk") as HTMLElement;
      const q = (c: string) => stk.querySelector("." + c) as HTMLElement;
      const c1 = q("sl1"), c2 = q("sl2"), c3 = q("sl3"), c4 = q("sl4");
      const make = (cls: string, bg: string, zi: number) => {
        const d = document.createElement("div");
        d.className = "sc2 " + cls;
        d.style.zIndex = String(zi);
        d.style.background = bg;
        stk.appendChild(d);
        return d;
      };
      const fresh = make("sl1 enter", cssCover(cover), 5); // the next cover, under the page that is leaving
      make("sl2", c1.style.background, 4); // the cover that is leaving joins the pile
      c1.style.zIndex = "7";
      c2.style.zIndex = "3";
      c3.style.zIndex = "2";
      c4.style.zIndex = "1";
      void stk.offsetWidth;
      fresh.classList.remove("enter");
      c2.className = "sc2 sl3";
      c3.className = "sc2 sl4";
      c4.classList.add("leave");
      // The page lifts off its top edge, swings out toward you and over, and lands face down behind.
      c1.style.transformOrigin = "50% 0";
      c1.style.transformStyle = "preserve-3d";
      c1.style.backfaceVisibility = "hidden";
      const back = document.createElement("div");
      back.className = "back";
      c1.appendChild(back);
      const t = (y: number, rx: number) => "translate(" + u(0.5) + "," + u(y) + ") rotate(1.5deg) rotateX(" + rx + "deg)";
      await anim(
        c1,
        [
          { transform: t(1.4, 0), opacity: 1 },
          { transform: t(0.6, 62), opacity: 1, offset: 0.38 },
          { transform: t(-0.8, 118), opacity: 1, offset: 0.72 },
          { transform: t(-2, 176), opacity: 0 },
        ],
        { duration: 950, easing: "cubic-bezier(.42,0,.35,1)" },
      );
      c1.remove();
      c4.remove();
    },
  };

  function rebuild() {
    if (!root) return;
    root.replaceChildren(build(kind, src, title));
    shownKind = kind;
    shownKey = songKey;
    shownCover = coverKey;
    shownSrc = src;
  }
  /** The title changed after its cover already came in: just rewrite the written title. */
  function retitle() {
    const el = root?.querySelector(".lab em, .hand");
    if (el) el.textContent = title;
  }
  /** The same song's cover got sharper or bigger: change it in place. */
  function recolour() {
    if (!root) return;
    const sq = root.querySelector(".sq") as HTMLElement | null;
    if (!sq) return rebuild();
    sq.style.setProperty("--cover", cssCover(src));
    const top = sq.querySelector(".sl1") as HTMLElement | null;
    if (top) top.style.background = cssCover(src);
    shownSrc = src;
  }
  async function sync() {
    if (!root || busy) return;
    busy = true;
    try {
      for (let guard = 0; guard < 6; guard++) {
        if (shownKind !== kind) {
          hist = [];
          rebuild();
        } else if (shownKey !== songKey || shownCover !== coverKey) {
          const now = Date.now();
          const songOnly = shownCover === coverKey; // the title moved, the picture has not
          if (songOnly && shownKey !== null && now - coverSwapAt < 3000) {
            // Its cover already had its swap: no second animation, only the written title.
            shownKey = songKey;
            retitle();
            continue;
          }
          if (shownKey !== null && !reduce.matches) {
            const settle = SETTLE_MS - (now - pendingAt);
            const coverWait = songOnly && coverKey !== "" ? COVER_WAIT_MS - (now - pendingAt) : 0;
            const left = Math.max(settle, coverWait);
            if (left > 0) {
              clearTimeout(waitTimer);
              waitTimer = setTimeout(() => void sync(), left + 20);
              break;
            }
          }
          const key = songKey, cv = coverKey, name = title;
          if (reduce.matches) {
            if (shownKey !== null) hist = [shownSrc ?? null, ...hist].slice(0, 3);
            rebuild();
          } else {
            await ready(src);
            const cover = src; // read after the wait: the cover may have been sharpened meanwhile
            if (shownKey !== null) hist = [shownSrc ?? null, ...hist].slice(0, 3);
            if (kind === "stack") await SWAP.stack(root, cover);
            else await SWAP[kind](root, cover, name);
            if (songOnly === false && shownKey === key) coverSwapAt = Date.now();
            shownKey = key;
            shownCover = cv;
            shownSrc = cover;
          }
        } else if (shownSrc !== src) {
          await ready(src);
          recolour();
        } else break;
      }
    } finally {
      busy = false;
    }
  }
  $effect(() => {
    void kind;
    void src;
    const id = songKey + "\u0001" + coverKey;
    if (id !== pendingId) {
      pendingId = id;
      pendingAt = Date.now();
    }
    void songKey;
    void title;
    void root;
    void sync();
  });
</script>

<div class="alook" class:paused={!playing} bind:this={root} role="img" aria-label={"Album art for " + title}></div>

<style>
  .alook {
    --u: calc(100cqw / 30);
    position: relative;
    width: 100%;
    aspect-ratio: 1;
    container-type: inline-size;
  }
  .alook :global(.sq) {
    position: relative;
    width: 100%;
    aspect-ratio: 1;
  }
  .alook.paused :global(.reel),
  .alook.paused :global(.disc) {
    animation-play-state: paused;
  }
  @keyframes -global-alspin {
    to {
      rotate: 360deg;
    }
  }
  .alook :global(.cas) {
    position: absolute;
    left: calc(-5 * var(--u));
    top: calc(3 * var(--u));
    width: calc(40 * var(--u));
    height: calc(25.3 * var(--u));
    border-radius: calc(1.8 * var(--u));
    background: linear-gradient(160deg, #2a2633, #17141d);
    border: calc(.15 * var(--u)) solid rgba(255,255,255,.12);
    box-shadow: 0 calc(3 * var(--u)) calc(6 * var(--u)) calc(-2 * var(--u)) rgba(0,0,0,.75), inset 0 calc(.15 * var(--u)) 0 rgba(255,255,255,.1);
  }
  .alook :global(.cas .lab) {
    position: absolute;
    left: calc(3 * var(--u));
    right: calc(3 * var(--u));
    top: calc(2.6 * var(--u));
    height: calc(13 * var(--u));
    border-radius: calc(.9 * var(--u));
    background: var(--cover);
    overflow: hidden;
    box-shadow: 0 0 0 calc(.15 * var(--u)) rgba(0,0,0,.4);
  }
  .alook :global(.cas .lab::before) {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, rgba(255,255,255,.2), transparent 40%, rgba(0,0,0,.25));
  }
  .alook :global(.cas .lab em) {
    position: absolute;
    left: calc(1.6 * var(--u));
    top: calc(1.1 * var(--u));
    font-style: normal;
    font-size: calc(1.7 * var(--u));
    font-weight: 700;
    letter-spacing: .02em;
    color: #fff;
    text-shadow: 0 0 calc(1 * var(--u)) rgba(0,0,0,.7);
  }
  .alook :global(.cas .win) {
    position: absolute;
    left: calc(11 * var(--u));
    right: calc(11 * var(--u));
    top: calc(8.2 * var(--u));
    height: calc(5.6 * var(--u));
    border-radius: calc(3 * var(--u));
    background: #0c0a10;
    box-shadow: inset 0 0 0 calc(.2 * var(--u)) rgba(255,255,255,.18);
  }
  .alook :global(.reel) {
    position: absolute;
    top: calc(8.7 * var(--u));
    width: calc(4.6 * var(--u));
    height: calc(4.6 * var(--u));
    border-radius: 50%;
    background: radial-gradient(circle, #0c0a10 0 28%, transparent 30%), conic-gradient(#e9e5ef 0 12%, #5d576a 12% 25%, #e9e5ef 25% 37%, #5d576a 37% 50%, #e9e5ef 50% 62%, #5d576a 62% 75%, #e9e5ef 75% 87%, #5d576a 87%);
    animation: alspin 2.4s linear infinite;
    z-index: 2;
  }
  .alook :global(.reel.l) {
    left: calc(11.9 * var(--u));
  }
  .alook :global(.reel.r) {
    right: calc(11.9 * var(--u));
  }
  .alook :global(.cas .foot) {
    position: absolute;
    left: calc(8 * var(--u));
    right: calc(8 * var(--u));
    bottom: 0;
    height: calc(6.2 * var(--u));
    clip-path: polygon(6% 0, 94% 0, 100% 100%, 0 100%);
    background: linear-gradient(180deg, #0e0c13, #1d1a25);
  }
  .alook :global(.cas .foot::before),
  .alook :global(.cas .foot::after) {
    content: "";
    position: absolute;
    top: calc(2.4 * var(--u));
    width: calc(1.7 * var(--u));
    height: calc(1.7 * var(--u));
    border-radius: 50%;
    background: #05040a;
    box-shadow: inset 0 0 0 calc(.2 * var(--u)) rgba(255,255,255,.18);
  }
  .alook :global(.cas .foot::before) {
    left: 22%;
  }
  .alook :global(.cas .foot::after) {
    right: 22%;
  }
  .alook :global(.cas .sc) {
    position: absolute;
    width: calc(1.1 * var(--u));
    height: calc(1.1 * var(--u));
    border-radius: 50%;
    background: radial-gradient(circle at 35% 35%, #8f899c, #3a3545);
  }
  .alook :global(.cas .sc.a) {
    left: calc(1.2 * var(--u));
    top: calc(1.2 * var(--u));
  }
  .alook :global(.cas .sc.b) {
    right: calc(1.2 * var(--u));
    top: calc(1.2 * var(--u));
  }
  .alook :global(.cas .sc.c) {
    left: calc(1.2 * var(--u));
    bottom: calc(1.2 * var(--u));
  }
  .alook :global(.cas .sc.d) {
    right: calc(1.2 * var(--u));
    bottom: calc(1.2 * var(--u));
  }
  .alook :global(.cd .disc) {
    position: absolute;
    left: calc(14 * var(--u));
    top: calc(1.6 * var(--u));
    width: calc(26.8 * var(--u));
    height: calc(26.8 * var(--u));
    border-radius: 50%;
    background: radial-gradient(circle, transparent 0 11%, rgba(255,255,255,.5) 11.5% 12.2%, transparent 12.6%), radial-gradient(circle, #0c0a10 0 5%, transparent 5.4%), conic-gradient(from 20deg, #e9e6f0, #9d8fd0, #8fe0d6, #f0e4a8, #e9e6f0, #d9a0c9, #9fc6f0, #e9e6f0);
    box-shadow: 0 calc(1.6 * var(--u)) calc(3.6 * var(--u)) calc(-1.2 * var(--u)) rgba(0,0,0,.6);
    animation: alspin 5s linear infinite;
  }
  .alook :global(.cd .case) {
    position: absolute;
    left: 0;
    top: 0;
    width: calc(30 * var(--u));
    height: calc(30 * var(--u));
    border-radius: calc(.7 * var(--u));
    border: calc(.15 * var(--u)) solid rgba(255,255,255,.4);
    background: rgba(255,255,255,.07);
    box-shadow: 0 calc(2.6 * var(--u)) calc(5 * var(--u)) calc(-2 * var(--u)) rgba(0,0,0,.7), inset 0 0 calc(3 * var(--u)) rgba(255,255,255,.06);
    overflow: hidden;
    z-index: 2;
  }
  .alook :global(.cd .case .hinge) {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: calc(2.6 * var(--u));
    background: linear-gradient(90deg, rgba(0,0,0,.45), rgba(255,255,255,.08) 60%, rgba(0,0,0,.2));
  }
  .alook :global(.cd .case .cvr) {
    position: absolute;
    left: calc(3 * var(--u));
    top: calc(1.2 * var(--u));
    right: calc(1.2 * var(--u));
    bottom: calc(1.2 * var(--u));
    background: var(--cover);
    box-shadow: 0 0 0 calc(.1 * var(--u)) rgba(0,0,0,.5);
  }
  .alook :global(.cd .case .shine) {
    position: absolute;
    inset: 0;
    background: linear-gradient(118deg, rgba(255,255,255,.3) 0 14%, transparent 15% 22%, rgba(255,255,255,.12) 23% 30%, transparent 31%);
  }
  .alook :global(.pol) {
    position: absolute;
    left: calc(2 * var(--u));
    top: 0;
    width: calc(27 * var(--u));
    padding: calc(2 * var(--u)) calc(2 * var(--u)) calc(7.6 * var(--u));
    background: linear-gradient(170deg, #fbf9f4, #ebe7df);
    transform: rotate(-4deg);
    box-shadow: 0 calc(2.6 * var(--u)) calc(5 * var(--u)) calc(-1.6 * var(--u)) rgba(0,0,0,.7);
    border-radius: calc(.4 * var(--u));
  }
  .alook :global(.pol .ph) {
    aspect-ratio: 1;
    box-shadow: inset 0 0 calc(1.6 * var(--u)) rgba(0,0,0,.35);
  }
  .alook :global(.pol .hand) {
    position: absolute;
    left: calc(2 * var(--u));
    right: calc(2 * var(--u));
    bottom: calc(1.8 * var(--u));
    text-align: center;
    font-family: "Segoe Print", "Bradley Hand", "Comic Sans MS", cursive;
    font-size: calc(2.1 * var(--u));
    color: #2b2733;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .alook :global(.pol .tape) {
    position: absolute;
    left: 50%;
    top: calc(-1.6 * var(--u));
    width: calc(9 * var(--u));
    height: calc(3 * var(--u));
    translate: -50% 0;
    rotate: 2deg;
    background: rgba(255,255,255,.34);
    backdrop-filter: blur(2px);
    box-shadow: 0 calc(.1 * var(--u)) calc(.6 * var(--u)) rgba(0,0,0,.2);
  }
  .alook :global(.stk) {
    position: absolute;
    inset: 0;
  }
  .alook :global(.stk .sc2) {
    position: absolute;
    left: calc(1.5 * var(--u));
    top: calc(1.5 * var(--u));
    width: calc(27 * var(--u));
    height: calc(27 * var(--u));
    border-radius: calc(1.8 * var(--u));
    box-shadow: 0 calc(2 * var(--u)) calc(4 * var(--u)) calc(-1.6 * var(--u)) rgba(0,0,0,.7);
  }
  .alook :global(.stk) {
    perspective: calc(90 * var(--u));
  }
  .alook :global(.stk .sc2) {
    transition: transform .65s cubic-bezier(.3,.8,.2,1), filter .65s ease, opacity .5s ease;
    background-size: cover;
  }
  .alook :global(.stk .sl1) {
    transform: translate(calc(.5 * var(--u)), calc(1.4 * var(--u))) rotate(1.5deg);
  }
  .alook :global(.stk .sl2) {
    transform: translate(calc(-1 * var(--u)), calc(.8 * var(--u))) rotate(-4deg) scale(.96);
    filter: brightness(.85);
  }
  .alook :global(.stk .sl3) {
    transform: translate(calc(3.4 * var(--u)), calc(-.8 * var(--u))) rotate(10deg) scale(.93);
    filter: brightness(.72);
  }
  .alook :global(.stk .sl4) {
    transform: translate(calc(-3.6 * var(--u)), calc(-.4 * var(--u))) rotate(-13deg) scale(.9);
    filter: brightness(.62);
  }
  .alook :global(.stk .sc2.enter) {
    filter: brightness(.5);
  }
  .alook :global(.stk .sc2.sl1::after) {
    backface-visibility: hidden;
  }
  .alook :global(.stk .back) {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    transform: rotateX(180deg);
    backface-visibility: hidden;
    background: repeating-linear-gradient(180deg, transparent 0 calc(1.9 * var(--u)), rgba(60,70,110,.16) calc(1.9 * var(--u)) calc(2 * var(--u))), linear-gradient(160deg, #f4f1ea, #dcd8cf);
    box-shadow: inset 0 0 calc(3 * var(--u)) rgba(0,0,0,.18);
  }
  .alook :global(.stk .back::before) {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: calc(2.2 * var(--u));
    background: repeating-linear-gradient(90deg, #8c867a 0 calc(.25 * var(--u)), transparent calc(.25 * var(--u)) calc(1.4 * var(--u)));
    opacity: .5;
  }
  .alook :global(.stk .sc2.leave) {
    opacity: 0;
  }
  .alook :global(.stk .sc2.sl1::after) {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: linear-gradient(115deg, rgba(255,255,255,.22), transparent 40%);
  }
  .alook :global(.pol .ph) {
    position: relative;
    background: #cdd0c3;
    overflow: hidden;
  }
  .alook :global(.pol .ph .dev) {
    position: absolute;
    inset: 0;
    background: var(--cover);
  }
  @media (prefers-reduced-motion: reduce) {
    .alook :global(.reel),
    .alook :global(.disc) {
      animation: none;
    }
  }
</style>
