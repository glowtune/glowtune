// The scene's style choices, shared by the scene menu and the wallpaper's
// own style panel (shown while moving its lyrics and clock).
export type Choice = { id: string; name: string };

export const LYRICS: Choice[] = [
  { id: "flow", name: "Flow" },
  { id: "bold", name: "Bold" },
  { id: "karaoke", name: "Karaoke" },
  { id: "outline", name: "Outline" },
  { id: "sticker", name: "Sticker" },
  { id: "stars", name: "Stars" },
  { id: "depth", name: "Depth" },
  { id: "rain", name: "Rain" },
  { id: "orbit", name: "Orbit" },
  { id: "shards", name: "Shards" },
  { id: "code", name: "Code" },
  { id: "melt", name: "Melt" },
  { id: "tags", name: "Tags" },
  { id: "garden", name: "Garden" },
  { id: "stack", name: "Stack" },
  { id: "lens", name: "Lens" },
  { id: "focus", name: "Focus" },
  { id: "poster", name: "Poster" },
  { id: "messages", name: "Messages" },
  { id: "spark", name: "Spark" },
  { id: "graph", name: "Graph" },
  { id: "chrome", name: "Chrome" },
  { id: "editor", name: "Editor" },
  { id: "spiral", name: "Spiral" },
];

export const CLOCKS: Choice[] = [
  { id: "outline", name: "Outline" },
  { id: "solid", name: "Solid" },
  { id: "minimal", name: "Minimal" },
  { id: "flip", name: "Flip" },
  { id: "dial", name: "Dial" },
  { id: "ring", name: "Ring" },
];

/** Only as your wallpaper: nothing of ours behind the lyrics, so your own
 *  Windows wallpaper shows. */
export const NO_WALL: Choice = { id: "none", name: "None" };
export const WALLS: Choice[] = [
  { id: "art", name: "Album art" },
  { id: "video", name: "Music video" },
  { id: "cover", name: "Cover" },
  { id: "water", name: "Water" },
  { id: "frost", name: "Frost" },
  { id: "halftone", name: "Halftone" },
  { id: "mosaic", name: "Mosaic" },
  { id: "silk", name: "Silk" },
  { id: "dots", name: "Dots" },
  { id: "living", name: "Living cover" },
  { id: "aurora", name: "Aurora" },
  { id: "ascii", name: "ASCII cover" },
  { id: "caustics", name: "Caustics" },
];

export const ARTS: Choice[] = [
  { id: "tilt", name: "Tilt" },
  { id: "print", name: "Print" },
  { id: "vinyl", name: "Vinyl" },
  { id: "glow", name: "Glow" },
  { id: "cassette", name: "Cassette" },
  { id: "cd", name: "CD" },
  { id: "polaroid", name: "Polaroid" },
  { id: "stack", name: "Stack" },
];

export const DOCKS: Choice[] = [
  { id: "bar", name: "Bar" },
  { id: "pill", name: "Pill" },
  { id: "islands", name: "Islands" },
  { id: "line", name: "Line" },
  { id: "orb", name: "Orb" },
  { id: "ticker", name: "Ticker" },
  { id: "wave", name: "Wave" },
];
