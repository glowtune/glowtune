// Types for the generated Glow engine (engine.js).

export type GlowState = "idle" | "dance" | "sleep" | "think" | "confused" | "alert" | "ask" | "happy" | "hover" | "pull";

export class Glow {
  constructor(lod: 0 | 1 | 2, seed: number, state?: GlowState);
  /** Seconds of simulated time. */
  T: number;
  /** The current pose; ox/oy = where the body sits (body units). */
  P: { ox: number; oy: number } | undefined;
  /** "drag", "spin", "dizzy", "annoyed"... while a tap story plays; null otherwise. */
  mode: string | null;
  drag: unknown;
  /** Where the cursor is (body units), or null: the eyes follow it. */
  cur: [number, number] | null;
  /** How hard a dropped file pulls (0..1) while the state is "pull". */
  bh?: number;
  /** Walls and floor for a fling (body units from the centre). */
  W: number;
  H: number;
  Hb: number;
  set(state: GlowState): void;
  update(dt: number): void;
  draw(ctx: CanvasRenderingContext2D, pxPerUnit: number): void;
  down(x: number, y: number): boolean;
  move(x: number, y: number): void;
  up(): void;
  tap(x: number, y: number): void;
  behave(b: string): void;
  squash(k: number): void;
  /** The current state. */
  st: string;
  /** Detail: 0 = big, 1 = 56 px, 2 = 24 px. */
  lod: 0 | 1 | 2;
  setEye(shape: string): void;
  /** Particles: "heart", "spark", "note", "z"... at (x, y) in body units. */
  emit(type: string, n?: number, x?: number, y?: number, o?: Record<string, number>): void;
  /** Keyframes for a pose value: [value, ms, easing][]. */
  anim(key: string, keys: [number, number, (t: number) => number][]): void;
  kick(k: number): void;
}

export function setPalette(c1: string, c2: string, c3: string): void;
export function setBPM(bpm: number): void;
export function setReducedMotion(on: boolean): void;
/** Headphones over the body (focus); call after draw() with the same transform. */
export function drawPhones(ctx: CanvasRenderingContext2D, ch: Glow): void;
