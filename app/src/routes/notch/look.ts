// How reminders look and read: their colors, the badge, times and lengths.
import { ICONS, type Icon } from "./icons";

export const COLORS = ["#ff7d70", "#ffb547", "#f3dc62", "#74dd97", "#4fd3d6", "#74acff", "#ad92ff", "#ff8dc7"];
export const COLOR_NAMES = ["Coral", "Amber", "Yellow", "Green", "Teal", "Blue", "Violet", "Pink"];

export const MIN = 60_000;
/** Reminders from before icons and colors have neither. */
export const colorFor = (r: { color?: string } | null | undefined) => r?.color || COLORS[0];
export const iconFor = (name?: string): Icon => ICONS.find((i) => i.name === name) ?? ICONS[0];

/** The break after a focus stretch (its color is planner.rs' BREAK_COLOR). */
export const BREAK_LOOK = { icon: "Cup", color: "#7ee2a8" };

/** The icon the words ask for ("pizza" → Food), or the bell. */
export function guess(text: string): Icon {
  for (const w of text.toLowerCase().split(/[^a-z]+/)) {
    const hit = w && ICONS.find((i) => i.words.includes(w));
    if (hit) return hit;
  }
  return ICONS[0];
}

type Timed = { atMs: number; totalMs?: number; pausedMs?: number };
/** What's left of it, in ms. */
export const remain = (r: Timed, now: number) => r.pausedMs ?? Math.max(0, r.atMs - now);
/** ...as a share of the countdown, 1 → 0. */
export const share = (r: Timed, now: number) => (r.totalMs ? Math.min(1, remain(r, now) / r.totalMs) : 0);

const two = (n: number) => String(n).padStart(2, "0");
/** "4:05", "1:20:00" */
export function left(ms: number): string {
  const s = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor(s / 60) % 60;
  return h ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`;
}
/** Minutes in words: "2 h 5 min", "3 days". */
export function span(min: number): string {
  const d = Math.floor(min / 1440);
  const h = Math.floor(min / 60) % 24;
  const m = min % 60;
  if (d) return `${d} day${d > 1 ? "s" : ""}${h ? ` ${h} h` : ""}`;
  return [h && `${h} h`, m && `${m} min`].filter(Boolean).join(" ") || "under a minute";
}

export const day0 = (t: number) => new Date(t).setHours(0, 0, 0, 0);
export function plusDays(t: number, n: number): number {
  const d = new Date(t);
  d.setDate(d.getDate() + n);
  return d.getTime();
}
/** "Today", "Tomorrow" or "Tue, Dec 29". */
export function dayName(t: number, now: number): string {
  if (day0(t) === day0(now)) return "Today";
  if (day0(t) === plusDays(day0(now), 1)) return "Tomorrow";
  return new Date(t).toLocaleDateString([], { weekday: "short", month: "short", day: "numeric" });
}
/** Whether this PC writes 18:00 (not 6:00 PM). */
export const H24 = !new Intl.DateTimeFormat([], { hour: "numeric" }).resolvedOptions().hour12;
