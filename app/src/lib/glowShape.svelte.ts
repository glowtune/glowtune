// The edge glow's shape and particles. They live in the active theme: read it,
// change one field, save it (finer controls stay in Settings → Themes).
import { invoke } from "@tauri-apps/api/core";

export const GLOWS = [
  { id: "ambient", name: "Ambient" },
  { id: "still", name: "Still" },
  { id: "pulse", name: "Pulse" },
  { id: "orbit", name: "Orbit" },
  { id: "distortion", name: "Ribbons" },
  { id: "lava-lamp", name: "Lava" },
  { id: "comet", name: "Comets" },
  { id: "aurora", name: "Aurora" },
  { id: "bars", name: "Equalizer" },
  { id: "neon", name: "Neon" },
  { id: "tide", name: "Tide" },
  { id: "infinity", name: "Infinity" },
  { id: "flames", name: "Flames" },
  { id: "roses", name: "Roses" },
  { id: "christmas", name: "Christmas" },
  { id: "halloween", name: "Halloween" },
];
/** Shown under the shapes while that one is on. */
export const GLOW_NOTES: Record<string, string> = {
  roses: "Roses is just for looks: the vine covers the edges of your windows. For working, pick a lighter shape like Ambient or Still.",
  christmas: "Christmas is just for looks: it keeps its own colors and covers the edges of your windows a little. For working, pick a lighter shape like Ambient or Still.",
  halloween: "Halloween is just for looks: it keeps its own colors and covers the edges of your windows a little. For working, pick a lighter shape like Ambient or Still.",
};
export const PARTICLES = [
  { id: "off", name: "Off" },
  { id: "dots", name: "Dots" },
  { id: "stars", name: "Stars" },
  { id: "dust", name: "Dust" },
  { id: "embers", name: "Embers" },
  { id: "snow", name: "Snow" },
  { id: "fireflies", name: "Fireflies" },
  { id: "bubbles", name: "Bubbles" },
  { id: "rain", name: "Rain" },
  { id: "petals", name: "Petals" },
];
type Glow = { effect: string; particles: string };

export class GlowShape {
  now = $state<Glow | null>(null);
  error = $state("");

  read() {
    invoke<{ glow: Glow }>("get_theme")
      .then((t) => (this.now = { effect: t.glow.effect, particles: t.glow.particles }))
      .catch(() => (this.now = null));
  }

  async set(key: keyof Glow, value: string) {
    if (this.now) this.now = { ...this.now, [key]: value };
    try {
      const t = await invoke<{ glow: Record<string, unknown> }>("get_theme");
      t.glow[key] = value;
      await invoke("save_theme", { theme: t });
      this.error = "";
    } catch (e) {
      this.error = String(e);
    }
  }
}
