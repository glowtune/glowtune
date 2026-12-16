// Draws Glow into canvases and keeps them moving.
//
//   GlowView  one canvas: size, pose (want/hold), pointer play
//   GlowLoop  one timer for all views: fixed 1/120 s steps, 60 fps while
//             something is being played with or is open, 30 fps for the
//             resting notch, 4 fps while nothing moves (asleep, paused).
//             The browser stops it by itself while the window is hidden.

import { Glow, drawPhones, type GlowState } from "./engine";

const DT = 1 / 120;
const TAU = Math.PI * 2;

/** An AI agent at work, circling Glow. */
export type Moon = {
  color: string;
  /** "working" circles; "ask" stops in front, amber and bigger; "done" stops, green. */
  kind: "working" | "idle" | "ask" | "done";
};

export class GlowView {
  readonly ch: Glow;
  readonly c: CanvasRenderingContext2D;
  w = 0;
  h = 0;
  dpr = 1;
  want: GlowState | "" = "";
  /** Until this time (s, loop clock) the pose isn't changed by want(). */
  hold = 0;
  /** Pixels per body unit; the body is about 2 units wide. */
  R: number;
  /** Where the centre sits, as a share of the height. */
  cy: number;
  /** Wears headphones (focus). */
  phones = false;
  /** Agents around Glow, one moon each. */
  moons: Moon[] = [];

  constructor(
    readonly cv: HTMLCanvasElement,
    lod: 0 | 1 | 2,
    R: number,
    cy: number,
    seed: number,
  ) {
    this.R = R;
    this.cy = cy;
    this.c = cv.getContext("2d")!;
    this.ch = new Glow(lod, seed, "idle");
  }

  /** Busy with a tap story or a drag: leave the pose alone. */
  get playing(): boolean {
    return Boolean(this.ch.mode || this.ch.drag);
  }

  pose(state: GlowState, now: number) {
    if (now < this.hold || this.playing || state === this.want) return;
    this.want = state;
    this.ch.set(state);
  }

  /** Shows `state` for `secs`, whatever want() says meanwhile. */
  cheer(state: GlowState, now: number, secs = 2.4) {
    this.ch.set(state);
    this.want = state;
    this.hold = now + secs;
  }

  private size(): boolean {
    const w = this.cv.clientWidth;
    const h = this.cv.clientHeight;
    if (!w || !h) return false;
    const dpr = devicePixelRatio || 1;
    if (w !== this.w || h !== this.h || dpr !== this.dpr) {
      this.w = w;
      this.h = h;
      this.dpr = dpr;
      this.cv.width = Math.round(w * dpr);
      this.cv.height = Math.round(h * dpr);
    }
    this.ch.W = w / 2 / this.R;
    this.ch.H = (h * this.cy) / this.R;
    this.ch.Hb = (h * (1 - this.cy)) / this.R - 1.05;
    return true;
  }

  render() {
    if (!this.size()) return;
    const c = this.c;
    c.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    c.clearRect(0, 0, this.w, this.h);
    c.translate(this.w / 2, this.h * this.cy);
    c.scale(this.R, this.R);
    if (this.moons.length) this.drawMoons(c, false);
    c.save();
    this.ch.draw(c, this.R);
    c.restore();
    if (this.phones) drawPhones(c, this.ch);
    if (this.moons.length) this.drawMoons(c, true);
  }

  /** One half of the moons: behind Glow first, then in front of it. */
  private drawMoons(c: CanvasRenderingContext2D, front: boolean) {
    const P = this.ch.P;
    const cx = P?.ox ?? 0;
    const cy = (P?.oy ?? 0) + 0.1;
    const T = this.ch.T;
    const n = this.moons.length;
    const rx = 1.9;
    const ry = 0.55;
    const at = (a: number): [number, number, number] => [cx + Math.cos(a) * rx, cy + Math.sin(a) * ry, Math.sin(a)];
    this.moons.forEach((m, i) => {
      // Spread out, each at its own pace; a stopped one stays where it was put.
      const still = m.kind === "ask" || m.kind === "done";
      const a = still ? 0.55 + i * 0.5 : (i / n) * TAU + T * (0.9 + (i % 3) * 0.14) * (m.kind === "idle" ? 0.35 : 1);
      const [x, y, z] = at(a);
      if (z >= 0 !== front) return;
      const ask = m.kind === "ask";
      const col = ask ? "#ffb547" : m.kind === "done" ? "#7ee2a8" : m.color;
      const near = 0.85 + 0.25 * (z + 1) / 2;
      const r = (ask ? 0.36 + 0.06 * Math.sin(T * 5) : 0.26) * near;
      // A short fading trail behind a moon at work.
      if (m.kind === "working") {
        for (let k = 1; k <= 4; k++) {
          const [tx, ty] = at(a - k * 0.16);
          c.globalAlpha = 0.22 - k * 0.045;
          c.fillStyle = col;
          c.beginPath();
          c.arc(tx, ty, r * (1 - k * 0.15), 0, TAU);
          c.fill();
        }
      }
      c.globalAlpha = 1;
      const g = c.createRadialGradient(x, y, 0, x, y, r * 2.4);
      g.addColorStop(0, col + "99");
      g.addColorStop(1, col + "00");
      c.fillStyle = g;
      c.fillRect(x - r * 2.4, y - r * 2.4, r * 4.8, r * 4.8);
      c.fillStyle = col;
      c.beginPath();
      c.arc(x, y, r, 0, TAU);
      c.fill();
    });
    c.globalAlpha = 1;
  }

  units(e: PointerEvent): [number, number] {
    const r = this.cv.getBoundingClientRect();
    return [(e.clientX - r.left - r.width / 2) / this.R, (e.clientY - r.top - r.height * this.cy) / this.R];
  }

  /** Tap and drag Glow inside its canvas. Returns the cleanup. */
  bindPointer(onPlay?: () => void): () => void {
    const cv = this.cv;
    const down = (e: PointerEvent) => {
      const [x, y] = this.units(e);
      if (this.ch.down(x, y)) {
        e.stopPropagation();
        cv.setPointerCapture(e.pointerId);
        onPlay?.();
      }
    };
    const move = (e: PointerEvent) => {
      const [x, y] = this.units(e);
      this.ch.move(x, y);
    };
    const up = () => this.ch.up();
    const leave = () => {
      if (!this.ch.drag) this.ch.cur = null;
    };
    cv.addEventListener("pointerdown", down);
    cv.addEventListener("pointermove", move);
    cv.addEventListener("pointerup", up);
    cv.addEventListener("pointercancel", up);
    cv.addEventListener("pointerleave", leave);
    return () => {
      cv.removeEventListener("pointerdown", down);
      cv.removeEventListener("pointermove", move);
      cv.removeEventListener("pointerup", up);
      cv.removeEventListener("pointercancel", up);
      cv.removeEventListener("pointerleave", leave);
    };
  }
}

export type LoopHooks = {
  /** Called every frame before stepping: set poses here. */
  plan: (now: number) => void;
  /** Which views are on screen (only those are drawn). */
  shown: (v: GlowView) => boolean;
  /** 60 fps wanted (open, alerts, someone playing with Glow). */
  lively: () => boolean;
  /** Nothing moves much (asleep): 4 fps is enough. */
  lazy: () => boolean;
};

export class GlowLoop {
  private last = 0;
  private acc = 0;
  private raf = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private running = false;
  /** Loop clock, seconds. */
  now = 0;

  constructor(
    readonly views: GlowView[],
    readonly hooks: LoopHooks,
  ) {}

  start() {
    if (this.running) return;
    this.running = true;
    this.last = performance.now();
    this.raf = requestAnimationFrame(this.frame);
  }

  stop() {
    this.running = false;
    cancelAnimationFrame(this.raf);
    clearTimeout(this.timer);
  }

  private frame = (ms: number) => {
    if (!this.running) return;
    const d = Math.min(0.25, (ms - this.last) / 1000);
    this.last = ms;
    this.acc += d;
    this.now += d;
    this.hooks.plan(this.now);
    let steps = 0;
    while (this.acc >= DT && steps < 60) {
      this.acc -= DT;
      steps++;
      for (const v of this.views) v.ch.update(DT);
    }
    if (steps === 60) this.acc = 0;
    for (const v of this.views) if (this.hooks.shown(v)) v.render();
    const playing = this.views.some((v) => v.playing);
    if (playing || this.hooks.lively()) {
      this.raf = requestAnimationFrame(this.frame);
    } else {
      const wait = this.hooks.lazy() ? 250 : 28;
      this.timer = setTimeout(() => (this.raf = requestAnimationFrame(this.frame)), wait);
    }
  };
}
