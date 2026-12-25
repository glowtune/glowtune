// The notch's to-do list, reminders and focus timer, kept by Rust
// (planner.rs). This mirrors it: "planner" events carry the whole state.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Todo = { id: number; text: string; done: boolean };
export type Reminder = {
  id: number;
  atMs: number;
  text: string;
  /** "alarm": it rings until you answer. */
  kind: "reminder" | "alarm";
  fired: boolean;
  /** One of our icons by name, "#rrggbb", or a picture of yours instead. */
  icon?: string;
  color?: string;
  picture?: string;
  /** A countdown this long; 0: it's set to a time. */
  totalMs?: number;
  /** The countdown is paused with this much left. */
  pausedMs?: number;
};
/** What the form saves (`id`: the one it changes). */
export type ReminderForm = Pick<Reminder, "atMs" | "text" | "kind" | "icon" | "color" | "picture" | "totalMs"> & { id?: number; keepTime?: boolean };
export type Focus = {
  task: string;
  todoId: number | null;
  minutes: number;
  phase: "focus" | "break";
  endsMs: number;
  totalMs: number;
  quiet: boolean;
  breakMin: number;
  /** "Take the break now" was pressed. */
  byHand?: boolean;
};
/** The focus choices used last time; its icon and color are the running one's. */
export type Last = { minutes: number; breakMin: number; quiet: boolean; icon: string; color: string };
/** What Start sends. */
export type FocusForm = Last & { task: string; todoId: number | null };
export type Alert = { kind: "reminder" | "alarm" | "focus"; id: number | null; text: string; atMs: number; minutes: number; totalMs?: number };
export type PlannerData = { todos: Todo[]; reminders: Reminder[]; focus: Focus | null; alerts: Alert[]; last?: Last };
export const LAST: Last = { minutes: 25, breakMin: 5, quiet: true, icon: "Clock", color: "#ffb547" };

class Planner {
  data = $state<PlannerData>({ todos: [], reminders: [], focus: null, alerts: [] });

  get last(): Last {
    return { ...LAST, ...this.data.last };
  }

  get open() {
    return this.data.todos.filter((t) => !t.done);
  }

  /** The countdown that ends first (not a paused one). */
  get counting(): Reminder | null {
    const run = this.data.reminders.filter((r) => !r.fired && r.totalMs && r.pausedMs === undefined);
    return run.reduce<Reminder | null>((a, r) => (a && a.atMs <= r.atMs ? a : r), null);
  }

  /** The alert to show now (quiet focus holds plain reminders back, as in planner.rs). */
  get alert(): Alert | null {
    const f = this.data.focus;
    const quiet = Boolean(f && f.quiet && f.phase === "focus");
    return this.data.alerts.find((a) => !(quiet && a.kind === "reminder" && !a.totalMs)) ?? null;
  }

  start(): () => void {
    const off = listen<PlannerData>("planner", (e) => (this.data = e.payload));
    invoke<PlannerData>("planner_get")
      .then((d) => (this.data = d))
      .catch(() => {});
    return () => {
      off.then((f) => f());
    };
  }

  addTodo = (text: string) => invoke("todo_add", { text });
  setTodo = (id: number, done: boolean) => invoke("todo_set", { id, done });
  removeTodo = (id: number) => invoke("todo_remove", { id });
  clearDone = () => invoke("todo_clear_done");
  saveReminder = (item: ReminderForm) => invoke("reminder_save", { item });
  pauseReminder = (id: number) => invoke("reminder_pause", { id });
  moreReminder = (id: number, minutes: number) => invoke("reminder_more", { id, minutes });
  removeReminder = (id: number) => invoke("reminder_remove", { id });
  answer = (a: Alert, snoozeMin = 0, markDone = false) =>
    invoke("alert_answer", { kind: a.kind, id: a.id, snoozeMin, markDone });
  startFocus = (f: FocusForm) => invoke("focus_start", { ...f });
  /** More time for the stretch or the break that runs. */
  moreFocus = (minutes: number) => invoke("focus_more", { minutes });
  stopFocus = () => invoke("focus_stop");
  breakNow = () => invoke("focus_break_now");
  backToFocus = () => invoke("focus_back");
}

export const planner = new Planner();

/** "25:00" */
export function clock(ms: number): string {
  const s = Math.max(0, Math.ceil(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** "6:00 PM" in the user's own format. */
export function timeOf(ms: number): string {
  return new Date(ms).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
}

/** Our own sounds, made on the spot (no files), written down as notes:
 *  [frequency, starts at s, level, [ratio, level, decay s][]] */
type Note = [number, number, number, number[][]];
type Score = Note[];

/** An agent finished: one low, woody note (like a soft marimba). E5, its octave
 *  faint, and a short soft "tock" of the mallet (4×). */
const DING: Score = [[659.25, 0, 0.32, [[1, 1, 1.4], [2, 0.12, 0.5], [4, 0.08, 0.1]]]];
/** A question: two soft notes going up. */
const CHIME: Score = [880, 1174.7].map((f, i) => [f, i * 0.16, 0.22, [[1, 1, 1], [2, 0.08, 0.3]]]);

/** A reminder's time is up: three to choose from (Settings → Notch). `every`:
 *  how often it repeats while it rings until answered. */
export const SOUNDS: Record<string, { name: string; every: number; notes: Score }> = {
  rise: {
    name: "Rise",
    every: 3000,
    notes: [
      [293.66, 0, 0.15, [[1, 1, 2.6], [2, 0.2, 1.6]]],
      [587.33, 0, 0.24, [[1, 1, 1.5], [2, 0.12, 0.6]]],
      [739.99, 0.15, 0.24, [[1, 1, 1.5], [2, 0.12, 0.6]]],
      [880, 0.3, 0.26, [[1, 1, 1.6], [2, 0.12, 0.6]]],
      [1174.66, 0.45, 0.3, [[1, 1, 2.2], [2, 0.1, 0.8]]],
      // ...and its echo.
      [880, 1.05, 0.13, [[1, 1, 1.4]]],
      [1174.66, 1.2, 0.16, [[1, 1, 1.8]]],
    ],
  },
  woody: {
    name: "Woody",
    every: 2600,
    notes: [[0, 0.32], [0.95, 0.24]].flatMap(([t, level]) =>
      [659.25, 987.77, 1318.51].map((f, i): Note => [f, t + i * 0.13, level, [[1, 1, 0.75], [2, 0.14, 0.3], [4, 0.1, 0.08]]]),
    ),
  },
  bowl: {
    name: "Bowl",
    every: 3400,
    // Two tones a hair apart beat slowly, like a singing bowl.
    notes: [[392, 0, 0.32, 2.9], [587.33, 0.8, 0.26, 2.5]].map(
      ([f, t, level, d]): Note => [f, t, level, [[1, 0.7, d], [1.004, 0.5, d], [2.01, 0.26, d * 0.6], [2.98, 0.12, d * 0.35], [4.2, 0.05, 0.25]]],
    ),
  },
};

let ctx: AudioContext | null = null;
let out: AudioNode | null = null;
let rest = 0;

/** A running context, or null: a page may not play sound before it's been
 *  clicked once (then Rust plays the same notes, see `play`). */
async function audio(): Promise<AudioContext | null> {
  await level();
  ctx ??= new AudioContext();
  if (ctx.state !== "running") {
    // Allowed once the page has been clicked: give it a moment to wake.
    await Promise.race([ctx.resume().catch(() => {}), new Promise((r) => setTimeout(r, 200))]);
    if ((ctx.state as string) !== "running") return null;
  }
  out ??= wayOut(ctx);
  // Sleeps again once quiet, so it costs nothing between sounds.
  clearTimeout(rest);
  rest = window.setTimeout(() => void ctx?.suspend().catch(() => {}), 4000);
  return ctx;
}

/** Softened: the top end is rounded off, and a gentle limiter keeps the peaks
 *  even (heard over music thanks to the dip, not by being loud). */
function wayOut(c: BaseAudioContext): AudioNode {
  const soft = c.createBiquadFilter();
  soft.type = "lowpass";
  soft.frequency.value = 3200;
  soft.Q.value = 0.5;
  const limit = c.createDynamicsCompressor();
  limit.threshold.value = -12;
  limit.knee.value = 8;
  limit.ratio.value = 4;
  limit.attack.value = 0.003;
  limit.release.value = 0.2;
  soft.connect(limit).connect(c.destination);
  return soft;
}

/** The music dips for a moment so a sound is heard over it (Rust decides
 *  whether anything plays); the sound starts once it's down. */
function overMusic(play: () => void) {
  invoke("notch_duck").catch(() => {});
  setTimeout(play, 160);
}

/** Our sound can be left near silent by Windows (see `notch_sound_level`):
 *  put it back first; waits at most a moment. */
function level(): Promise<unknown> {
  return Promise.race([invoke("notch_sound_level").catch(() => {}), new Promise((r) => setTimeout(r, 300))]);
}

/** Soft notes: round sines with a few quiet overtones, a slow-ish attack so
 *  nothing clicks. */
function notes(c: BaseAudioContext, to: AudioNode, score: Score, t0: number) {
  for (const [f, start, peak, parts] of score) {
    const at = t0 + start;
    for (const [ratio, level, decay] of parts) {
      const o = c.createOscillator();
      const g = c.createGain();
      o.type = "sine";
      o.frequency.value = f * ratio;
      g.gain.setValueAtTime(0, at);
      g.gain.linearRampToValueAtTime(peak * level, at + 0.012);
      g.gain.exponentialRampToValueAtTime(0.0001, at + decay);
      o.connect(g).connect(to);
      o.start(at);
      o.stop(at + decay + 0.05);
    }
  }
}

/** The same sound as a WAV (16 bit, one channel): drawing it up needs no
 *  permission, only playing does. */
export async function wav(score: Score): Promise<Uint8Array> {
  const rate = 44100;
  const secs = Math.max(...score.map(([, start, , parts]) => start + Math.max(...parts.map((p) => p[2])))) + 0.1;
  const c = new OfflineAudioContext(1, Math.ceil(secs * rate), rate);
  notes(c, wayOut(c), score, 0.02);
  const pcm = (await c.startRendering()).getChannelData(0);
  const b = new DataView(new ArrayBuffer(44 + pcm.length * 2));
  const word = (at: number, s: string) => [...s].forEach((ch, i) => b.setUint8(at + i, ch.charCodeAt(0)));
  word(0, "RIFF");
  b.setUint32(4, 36 + pcm.length * 2, true);
  word(8, "WAVEfmt ");
  b.setUint32(16, 16, true);
  b.setUint16(20, 1, true);
  b.setUint16(22, 1, true);
  b.setUint32(24, rate, true);
  b.setUint32(28, rate * 2, true);
  b.setUint16(32, 2, true);
  b.setUint16(34, 16, true);
  word(36, "data");
  b.setUint32(40, pcm.length * 2, true);
  pcm.forEach((v, i) => b.setInt16(44 + i * 2, Math.max(-1, Math.min(1, v)) * 32767, true));
  return new Uint8Array(b.buffer);
}

/** Plays it. `wanted` is asked once more right before (it may have been
 *  answered meanwhile); `to` makes what it goes through, if not the way out. */
async function play(score: Score, wanted = () => true, to = (_: AudioContext, end: AudioNode) => end) {
  const c = await audio().catch(() => null);
  if (!wanted()) return;
  if (c && out) {
    notes(c, to(c, out), score, c.currentTime + 0.02);
    return;
  }
  // Not clicked yet: Rust plays it, and Windows' own sound is the last resort.
  try {
    const bytes = await wav(score);
    if (wanted()) await invoke("notch_play", bytes);
  } catch {
    invoke("notch_sound", { alarm: false }).catch(() => {});
  }
}

/** An agent finished its work. */
export function ding() {
  overMusic(() => void play(DING));
}

/** An agent's question. */
export function chime() {
  overMusic(() => void play(CHIME));
}

let ring: ReturnType<typeof setInterval> | undefined;
/** What the reminder's sound goes through, to fade it; and which one is on. */
let bell: GainNode | null = null;
let turn = 0;

/** Time's up: a reminder, a focus stretch or its break. `ringing`: again and again until `hush` (10 min at most). */
export function timeUp(which = "rise", ringing = false) {
  const s = SOUNDS[which] ?? SOUNDS.rise;
  hush();
  const mine = turn;
  const once = () =>
    play(s.notes, () => mine === turn, (c, end) => {
      bell = c.createGain();
      bell.connect(end);
      return bell;
    });
  overMusic(() => void once());
  if (!ringing) return;
  const until = Date.now() + 10 * 60_000;
  // No dip for these: it would pump the music.
  ring = setInterval(() => (Date.now() > until ? clearInterval(ring) : void once()), s.every);
}

/** Answered: the ringing ends, and what still sounds fades. */
export function hush() {
  clearInterval(ring);
  turn++;
  if (ctx && bell) bell.gain.setTargetAtTime(0, ctx.currentTime, 0.05);
  bell = null;
}
