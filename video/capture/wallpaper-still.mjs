// A still of "As your wallpaper" for the README: the desktop scene under a
// few desktop icons, with the licensed "Green" video, the demo lyrics and the
// fixed fictional evening clock. Needs the app's dev server on :15136.
//
//   node capture/wallpaper-still.mjs [lyricsStyle] [clockStyle] [second] [name]
//
// Writes raw/<name>.png (1920×1080 at 2×, scaled down later).
import { mkdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { installFixture, songs, themes, words } from "./fixture.mjs";
import { greenMedia, songStart } from "./green.mjs";

const origin = "http://127.0.0.1:15136";
const [lyricsStyle = "flow", clockStyle = "outline", at = "4", name = "wallpaper-still"] = process.argv.slice(2);
const raw = new URL("../raw/", import.meta.url);
await mkdir(raw, { recursive: true });
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const green = await greenMedia();
const startMs = (songStart + Number(at)) * 1000;
// The demo lyrics, timed so a line is being sung at the still's moment.
const lyrics = {
  status: "synced",
  offsetMs: 0,
  lines: words.map((text, index) => {
    const timeMs = startMs - 2 * 2350 + index * 2350;
    return {
      timeMs,
      text,
      words: text.split(" ").map((word, i) => ({ text: word, timeMs: timeMs + i * 290 })),
    };
  }),
};

const browser = await chromium.launch({ channel: "chrome", headless: true });
try {
  const context = await browser.newContext({
    viewport: { width: 1920, height: 1080 },
    deviceScaleFactor: 2,
    serviceWorkers: "block",
    timezoneId: "UTC",
    locale: "en-US",
  });
  await context.route("**/*", async (route) => {
    const url = new URL(route.request().url());
    if (await green.route(route, url, origin)) return;
    return url.origin === origin ? route.continue() : route.abort();
  });
  await context.addInitScript(installFixture, {
    songs: [green.track, ...songs.slice(1)],
    wallpaper: { startMs, musicStartMs: songStart * 1000, pulse: green.pulse },
    lyrics,
    themes,
    shot: "wallpaper",
    captureSettings: {
      stageLyricsStyle: lyricsStyle,
      stageClockStyle: clockStyle,
      stageWallpaper: "video",
      stageLayer: "wallpaper",
    },
  });
  // Newer commands than the fixture knows: lyrics for the video song, and
  // nothing for the rest.
  await context.addInitScript((lyrics) => {
    const known = window.__TAURI_INTERNALS__;
    if (!known) return;
    const invoke = known.invoke.bind(known);
    known.invoke = async (command, args) => {
      if (command === "get_lyrics") return lyrics;
      try {
        return await invoke(command, args);
      } catch {
        return null;
      }
    };
  }, lyrics);
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(origin + "/stage?wallpaper=1");
  await page.locator(".clock").waitFor();
  await page.evaluate(() => document.fonts.ready);
  const movie = page.frameLocator("iframe.mv").locator("video");
  await movie.waitFor({ timeout: 10000 });
  await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("control", { action: "playPause" }));
  await delay(3200);

  // Desktop icons on top, where Windows puts them: the scene is under them.
  await page.evaluate(() => {
    const folder = (a, b) =>
      `<svg viewBox="0 0 48 48"><path d="M4 12a3 3 0 0 1 3-3h11l4 4h19a3 3 0 0 1 3 3v3H4z" fill="${b}"/><path d="M4 17h40v20a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3z" fill="${a}"/></svg>`;
    const bin =
      '<svg viewBox="0 0 48 48"><path d="M12 14h24l-2.4 27a3 3 0 0 1-3 2.7H17.4a3 3 0 0 1-3-2.7z" fill="#dfe6ee" fill-opacity=".85"/><rect x="9" y="9" width="30" height="5" rx="2" fill="#f4f7fa"/><path d="M20 20v17M24 20v17M28 20v17" stroke="#9aa8b6" stroke-width="2" stroke-linecap="round"/></svg>';
    const pc =
      '<svg viewBox="0 0 48 48"><rect x="5" y="8" width="38" height="25" rx="3" fill="#2f6fd6"/><rect x="8" y="11" width="32" height="19" rx="1.5" fill="#7cc0ff"/><path d="M18 40h12M24 33v7" stroke="#cfd8e3" stroke-width="3" stroke-linecap="round"/></svg>';
    const icons = [
      [pc, "This PC"],
      [bin, "Recycle Bin"],
      [folder("#f6c453", "#e0a72e"), "Projects"],
      [folder("#f6c453", "#e0a72e"), "Screenshots"],
      [folder("#f6c453", "#e0a72e"), "Music"],
    ];
    const grid = document.createElement("div");
    grid.innerHTML = icons
      .map(([svg, name]) => `<figure>${svg}<figcaption>${name}</figcaption></figure>`)
      .join("");
    Object.assign(grid.style, {
      position: "fixed",
      inset: "6px auto auto 4px",
      zIndex: 100000,
      display: "grid",
      gap: "6px",
      pointerEvents: "none",
    });
    const style = document.createElement("style");
    style.textContent = `
      figure { margin: 0; width: 82px; display: grid; justify-items: center; gap: 4px; padding: 6px 0; }
      figure svg { width: 46px; height: 46px; filter: drop-shadow(0 2px 3px #0008); }
      figcaption { font: 12px/1.25 "Segoe UI", system-ui, sans-serif; color: #fff; text-align: center;
        text-shadow: 0 1px 2px #000, 0 0 6px #000a; }`;
    document.head.append(style);
    document.body.append(grid);
  });
  await delay(300);
  const out = fileURLToPath(new URL(name + ".png", raw));
  await page.screenshot({ path: out });
  console.log("saved", out, errors.length ? "page errors: " + errors.join(" | ") : "no page errors");
} finally {
  await browser.close();
}
