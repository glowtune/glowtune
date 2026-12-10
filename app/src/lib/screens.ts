// Each screen its own scene look (Rust: screens.rs). The scene page draws
// with the settings plus its screen's look on top; Settings → Desktop scene
// → Your screens changes them through their own commands.
import { invoke } from "@tauri-apps/api/core";

export type ScreenLook = {
  /** The look's id: the screen it was made for (e.g. `\\.\DISPLAY1`). */
  screen: string;
  /** Where that screen was (physical px: x, y, width, height). */
  rect: [number, number, number, number] | null;
  off: boolean;
  stageClock: boolean;
  stageLyrics: boolean;
  stageCard: boolean;
  stageDock: boolean;
  stageMotion: boolean;
  stageEmoji: boolean;
  stageBeat: boolean;
  stageLyricsStyle: string;
  stageClockStyle: string;
  stageWallpaper: string;
  stageArtStyle: string;
  stageDockStyle: string;
  artworkColors: boolean;
  customColors: string[];
};

/** The settings a screen's look holds (the rest stay shared). */
export const LOOK_FIELDS = [
  "stageClock",
  "stageLyrics",
  "stageCard",
  "stageDock",
  "stageMotion",
  "stageEmoji",
  "stageBeat",
  "stageLyricsStyle",
  "stageClockStyle",
  "stageWallpaper",
  "stageArtStyle",
  "stageDockStyle",
  "artworkColors",
  "customColors",
] as const;
export type LookField = (typeof LOOK_FIELDS)[number];
const FIELD_SET = new Set<string>(LOOK_FIELDS);

/** A look for `screen` made from the shared scene settings. */
export function lookFromSettings(s: Record<string, unknown>, screen: string): ScreenLook {
  const look: Record<string, unknown> = { screen, rect: null, off: false, stageCard: s.stageCard ?? true };
  for (const k of LOOK_FIELDS) if (k in s) look[k] = s[k];
  return look as ScreenLook;
}

/** Splits a settings change into the part for a screen's look and the rest. */
export function splitPatch(patch: Record<string, unknown>): [Partial<ScreenLook>, Record<string, unknown>] {
  const mine: Record<string, unknown> = {};
  const rest: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(patch)) (FIELD_SET.has(k) ? mine : rest)[k] = v;
  return [mine as Partial<ScreenLook>, rest];
}

export function setScreenLook<S>(look: ScreenLook) {
  return invoke<S>("set_screen_look", { look });
}
