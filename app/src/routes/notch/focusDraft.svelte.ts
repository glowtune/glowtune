// The focus stretch being set up: what it's for, its icon and color, how long
// and the break after it. Last time's choices come back (Rust keeps them).
import { COLORS, guess } from "./look";
import { LAST, planner, type Last, type Todo } from "./planner.svelte";

export const MAX_FOCUS = 180;
export const MAX_BREAK = 60;

/** The icon and color for a task: what its words ask for, else last time's. */
export function lookFor(text: string, last: Last): { icon: string; color: string } {
  const i = guess(text);
  return i.words.length ? { icon: i.name, color: COLORS[i.color] } : { icon: last.icon, color: last.color };
}

class FocusDraft {
  /** Choosing the icon and color. */
  picking = $state(false);
  text = $state("");
  /** The to-do it's for, if one was picked. */
  todoId = $state<number | null>(null);
  icon = $state(LAST.icon);
  color = $state(LAST.color);
  hue = $state<number | null>(null);
  picture = $state<string | undefined>(undefined);
  /** The words still choose the icon and color. */
  auto = $state(true);
  /** Which of the two the numbers and the dial set. */
  part = $state<"focus" | "break">("focus");
  len = $state(LAST.minutes);
  brk = $state(LAST.breakMin);
  quiet = $state(LAST.quiet);
  #seeded = false;

  /** Last time's choices arrive with the first "planner" data. */
  seed(l: Last) {
    if (this.#seeded) return;
    this.#seeded = true;
    this.len = l.minutes;
    this.brk = l.breakMin;
    this.quiet = l.quiet;
    this.icon = l.icon;
    this.color = l.color;
  }

  type(text: string) {
    this.text = text;
    this.todoId = null;
    if (!this.auto) return;
    const l = lookFor(text, planner.last);
    if (l.icon === this.icon) return;
    this.icon = l.icon;
    this.color = l.color;
  }
  /** One from the to-do list (null: none, just focus). */
  choose(t: Todo | null) {
    this.type(t?.text ?? "");
    this.todoId = t?.id ?? null;
  }

  get mins() {
    return this.part === "focus" ? this.len : this.brk;
  }
  get max() {
    return this.part === "focus" ? MAX_FOCUS : MAX_BREAK;
  }
  set(min: number) {
    const v = Math.max(1, Math.min(this.max, Math.round(min)));
    if (this.part === "focus") this.len = v;
    else this.brk = v;
  }
}

export const focusDraft = new FocusDraft();
