// The reminder being written: what the form, the calendar and the dial share.
// It stays when the notch closes halfway, until it's saved or cancelled.
import { planner, type Reminder } from "./planner.svelte";
import { COLORS, MIN, colorFor, day0, guess, iconFor, plusDays, remain } from "./look";

const HALF_HOUR = 30 * MIN;
const QUARTER = 15 * MIN;
export const MAX_MIN = 24 * 60 - 1;

class Draft {
  on = $state(false);
  /** Choosing the icon and color. */
  picking = $state(false);
  id = $state<number | undefined>(undefined);
  text = $state("");
  icon = $state("Bell");
  color = $state(COLORS[0]);
  /** Where the "any color" slider stands; null: one of the eight. */
  hue = $state<number | null>(null);
  picture = $state<string | undefined>(undefined);
  /** The words still choose the icon and color. */
  auto = $state(true);
  mode = $state<"at" | "in">("at");
  /** "Ring until I answer". */
  alarm = $state(false);
  day = $state(0);
  h = $state(0);
  m = $state(0);
  /** The countdown's length, minutes. */
  dur = $state(15);
  error = $state("");
  /** The countdown's length as it came in: untouched, it isn't started over. */
  #was = 0;

  /** A new one on `day`, or `r` to change. */
  start(day: number, r?: Reminder) {
    const now = Date.now();
    const soon = Math.ceil((now + HALF_HOUR) / QUARTER) * QUARTER;
    const at = new Date(r && !r.totalMs ? r.atMs : soon);
    this.id = r?.id;
    this.text = r?.text ?? "";
    this.icon = iconFor(r?.icon).name;
    this.color = colorFor(r);
    this.hue = null;
    this.picture = r?.picture;
    this.auto = !r;
    this.alarm = r?.kind === "alarm";
    if (r) this.mode = r.totalMs ? "in" : "at";
    this.dur = r?.totalMs ? Math.min(MAX_MIN, Math.max(1, Math.round(remain(r, now) / MIN))) : 15;
    this.#was = r?.totalMs ? this.dur : 0;
    this.h = at.getHours();
    this.m = at.getMinutes();
    const today = day0(now);
    this.day = r ? Math.max(today, day0(at.getTime())) : day > today ? day : day0(soon);
    this.error = "";
    this.picking = false;
    this.on = true;
  }

  type(text: string) {
    this.text = text;
    if (!this.auto) return;
    const i = guess(text);
    if (i.name === this.icon) return;
    this.icon = i.name;
    this.color = COLORS[i.color];
  }

  /** When it goes off. A time that's already over today means tomorrow. */
  target(now: number): { at: number; rolled: boolean } {
    if (this.mode === "in") return { at: now + this.dur * MIN, rolled: false };
    const on = (day: number) => new Date(day).setHours(this.h, this.m, 0, 0);
    const at = on(this.day);
    return at > now ? { at, rolled: false } : { at: on(plusDays(day0(now), 1)), rolled: true };
  }

  setDur(min: number) {
    this.dur = Math.max(1, Math.min(MAX_MIN, Math.round(min)));
  }

  async save(): Promise<number | null> {
    if (!this.text.trim()) return null;
    const { at } = this.target(Date.now());
    try {
      await planner.saveReminder({
        id: this.id,
        atMs: at,
        text: this.text,
        kind: this.alarm ? "alarm" : "reminder",
        icon: this.icon,
        color: this.color,
        picture: this.picture,
        totalMs: this.mode === "in" ? this.dur * MIN : 0,
        keepTime: this.mode === "in" && this.dur === this.#was,
      });
      this.on = false;
      return at;
    } catch (e) {
      this.error = String(e);
      return null;
    }
  }
}

export const draft = new Draft();
