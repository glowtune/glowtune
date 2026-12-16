// The notch's to-do list, reminders and focus timer, kept by Rust
// (planner.rs). This mirrors it: "planner" events carry the whole state.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Todo = { id: number; text: string; done: boolean };
export type Reminder = { id: number; atMs: number; text: string; kind: "reminder" | "alarm"; fired: boolean };
export type Focus = {
  task: string;
  todoId: number | null;
  minutes: number;
  phase: "focus" | "break";
  endsMs: number;
  totalMs: number;
  quiet: boolean;
  breakMin: number;
};
/** The focus choices used last time. */
export type Last = { minutes: number; breakMin: number; quiet: boolean };
export type Alert = { kind: "reminder" | "alarm" | "focus"; id: number | null; text: string; atMs: number; minutes: number };
export type PlannerData = { todos: Todo[]; reminders: Reminder[]; focus: Focus | null; alerts: Alert[]; last?: Last };
export const LAST: Last = { minutes: 25, breakMin: 5, quiet: true };

class Planner {
  data = $state<PlannerData>({ todos: [], reminders: [], focus: null, alerts: [] });

  get last(): Last {
    return this.data.last ?? LAST;
  }

  get open() {
    return this.data.todos.filter((t) => !t.done);
  }

  /** The alert to show now (quiet focus holds plain reminders back). */
  get alert(): Alert | null {
    const f = this.data.focus;
    const quiet = Boolean(f && f.quiet && f.phase === "focus");
    return this.data.alerts.find((a) => !(quiet && a.kind === "reminder")) ?? null;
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
  addReminder = (atMs: number, text: string, kind: string) => invoke("reminder_add", { atMs, text, kind });
  removeReminder = (id: number) => invoke("reminder_remove", { id });
  answer = (a: Alert, snoozeMin = 0, markDone = false) =>
    invoke("alert_answer", { kind: a.kind, id: a.id, snoozeMin, markDone });
  startFocus = (minutes: number, breakMin: number, task: string, todoId: number | null, quiet: boolean) =>
    invoke("focus_start", { minutes, breakMin, task, todoId, quiet });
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

/** Our own sounds, made on the spot (no files). The page may not play sound
 *  before it's been clicked once; then Windows plays its reminder instead. */
let ctx: AudioContext | null = null;
let out: AudioNode | null = null;
let rest = 0;

/** A running context, or null if the page isn't allowed to play yet. */
async function audio(): Promise<AudioContext | null> {
  await level();
  ctx ??= new AudioContext();
  if (ctx.state !== "running") {
    // Allowed once the page has been clicked: give it a moment to wake.
    await Promise.race([ctx.resume().catch(() => {}), new Promise((r) => setTimeout(r, 200))]);
    if ((ctx.state as string) !== "running") return null;
  }
  if (!out) {
    // Softened: the top end is rounded off, and a gentle limiter keeps the
    // peaks even (heard over music thanks to the dip, not by being loud).
    const soft = ctx.createBiquadFilter();
    soft.type = "lowpass";
    soft.frequency.value = 3200;
    soft.Q.value = 0.5;
    const limit = ctx.createDynamicsCompressor();
    limit.threshold.value = -12;
    limit.knee.value = 8;
    limit.ratio.value = 4;
    limit.attack.value = 0.003;
    limit.release.value = 0.2;
    soft.connect(limit).connect(ctx.destination);
    out = soft;
  }
  // Sleeps again once quiet, so it costs nothing between sounds.
  clearTimeout(rest);
  rest = window.setTimeout(() => void ctx?.suspend().catch(() => {}), 4000);
  return ctx;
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

/** One soft note: a round sine with a few quiet overtones `[ratio, level,
 *  decay s]`, a slow-ish attack so nothing clicks. */
function note(c: AudioContext, f: number, at: number, peak: number, parts: number[][]) {
  for (const [ratio, level, decay] of parts) {
    const o = c.createOscillator();
    const g = c.createGain();
    o.type = "sine";
    o.frequency.value = f * ratio;
    g.gain.setValueAtTime(0, at);
    g.gain.linearRampToValueAtTime(peak * level, at + 0.012);
    g.gain.exponentialRampToValueAtTime(0.0001, at + decay);
    o.connect(g).connect(out!);
    o.start(at);
    o.stop(at + decay + 0.05);
  }
}

/** An agent finished its work: one low, woody note (like a soft marimba). */
export function ding() {
  overMusic(() => void bell());
}
async function bell() {
  const c = await audio().catch(() => null);
  if (!c || !out) {
    invoke("notch_sound", { alarm: false }).catch(() => {});
    return;
  }
  // E5, its octave faint, and a short soft "tock" of the mallet (4×).
  note(c, 659.25, c.currentTime + 0.02, 0.32, [[1, 1, 1.4], [2, 0.12, 0.5], [4, 0.08, 0.1]]);
}

/** A reminder or a question: two soft notes going up. An alarm: four. */
export function chime(strong = false) {
  // An alarm rings every few seconds: no dip (it would pump the music).
  if (strong) void notes(true);
  else overMusic(() => void notes(false));
}
async function notes(strong: boolean) {
  const c = await audio().catch(() => null);
  if (!c || !out) {
    invoke("notch_sound", { alarm: strong }).catch(() => {});
    return;
  }
  const t0 = c.currentTime + 0.02;
  const tones = strong ? [784, 987.8, 1174.7, 1568] : [880, 1174.7];
  tones.forEach((f, i) => {
    note(c, f, t0 + i * (strong ? 0.13 : 0.16), strong ? 0.26 : 0.22, [[1, 1, strong ? 0.8 : 1.0], [2, 0.08, 0.3]]);
  });
}
