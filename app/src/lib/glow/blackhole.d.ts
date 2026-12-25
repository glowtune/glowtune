// Types for blackhole.js (Drop on Glow).

/** The notch as drawn: size, corner radius, top, and where Glow sits (window px). */
export type Look = { w: number; h: number; r: number; y?: number; gx: number; gy: number; R: number };
/** A file being pulled in: its name and the tag on its little page. */
export type ChipFile = { name: string; tag: string; col: string };
export type DropShape = Look & {
  y: number;
  a: { catch: number; box: number };
  bh: number;
  mode: "rest" | "catch" | "swallow" | "box";
};

export function setDropPalette(c1: string, c2: string, c3: string): void;

export class Drop {
  constructor(cv: HTMLCanvasElement, hooks?: { box?: () => void; rest?: () => void; kept?: () => void });
  readonly mode: "off" | "rest" | "catch" | "swallow" | "box";
  /** The box's size and where Glow sits in it (gxOff from the centre). */
  box: { w: number; h: number; r: number; R: number; gxOff: number; gy: number };
  /** Where the notch springs to after a swallow, instead of the box. */
  to: Look | null;
  begin(rest: Look, files: ChipFile[]): void;
  over(x: number, y: number): void;
  leave(): void;
  drop(x: number, y: number, files?: ChipFile[]): void;
  close(): void;
  pose(state: string): void;
  frame(now: number): boolean;
  shape(): DropShape | null;
}
