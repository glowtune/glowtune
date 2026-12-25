// Each screen its own scene look (Rust: screens.rs). The scene page draws
// with the settings plus its screen's look on top; Settings → Desktop scene
// → Your screens changes them through their own commands. The scene's two
// places (behind your windows, as your wallpaper) never share a look.
import { invoke } from "@tauri-apps/api/core";

export type ShuffleKey = "lyrics" | "wallpaper" | "light" | "art" | "clock" | "dock";
export type ShuffleSec = { on: boolean; picks: string[] };
export type Shuffles = Record<ShuffleKey, ShuffleSec>;
const none = (): ShuffleSec => ({ on: false, picks: [] });
export const NO_SHUFFLE: Shuffles = { lyrics: none(), wallpaper: none(), light: none(), art: none(), clock: none(), dock: none() };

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
  /** This screen's own shuffle (the light's is shared: `Settings.shuffle`). */
  shuffle?: Shuffles | null;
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
  const look: Record<string, unknown> = { screen, rect: null, off: false, stageCard: s.stageCard ?? true, shuffle: s.shuffle ?? null };
  for (const k of LOOK_FIELDS) if (k in s) look[k] = s[k];
  return look as ScreenLook;
}

/** The wallpaper's look when every screen shows the same one: its own styles,
 *  in the colours the rest of the app has. */
export function wallLook(s: Record<string, unknown>): ScreenLook {
  const own = (s.wallLook as ScreenLook | null | undefined) ?? lookFromSettings(s, "");
  return { ...own, artworkColors: s.artworkColors as boolean, customColors: s.customColors as string[] };
}

/** Every screen's look in one of the two places. */
export function looksIn(s: Record<string, unknown>, wallpaper: boolean): ScreenLook[] {
  return ((wallpaper ? s.wallLooks : s.screenLooks) as ScreenLook[] | undefined) ?? [];
}

/** The settings with a look on top (its shuffle too, but the light's). */
export function withLook<S extends Record<string, unknown>>(s: S, look: ScreenLook): S {
  const light = (s.shuffle as Shuffles | undefined)?.light ?? none();
  return { ...s, ...look, shuffle: { ...NO_SHUFFLE, ...look.shuffle, light } };
}

/** Splits a settings change into the part for a look and the rest. `shared`:
 *  the shuffle in the settings, which keeps the light's part. */
export function splitPatch(
  patch: Record<string, unknown>,
  shared?: Partial<Shuffles> | null,
): [Partial<ScreenLook>, Record<string, unknown>] {
  const mine: Record<string, unknown> = {};
  const rest: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(patch)) {
    if (k !== "shuffle") {
      (FIELD_SET.has(k) ? mine : rest)[k] = v;
      continue;
    }
    const { light, ...scene } = v as Shuffles;
    mine.shuffle = { ...scene, light: none() };
    if (JSON.stringify(light) !== JSON.stringify(shared?.light ?? none())) rest.shuffle = { ...NO_SHUFFLE, ...shared, light };
  }
  return [mine as Partial<ScreenLook>, rest];
}

export function setScreenLook<S>(look: ScreenLook, wallpaper: boolean) {
  return invoke<S>("set_screen_look", { look, wallpaper });
}

export function setWallLook<S>(look: ScreenLook) {
  return invoke<S>("set_wall_look", { look });
}
