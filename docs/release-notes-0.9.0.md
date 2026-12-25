# Glowtune 0.9.0

> **Early build.** Glowtune is new and still has bugs. If something breaks, please tell us (see *Found a bug?* below).

## What's new

**Four new lyric styles.** **Chrome** shows the line in polished metal, **Editor** types the song like code, **Spiral** winds it along one long line, and **Graph** lets each line grow out of the last. That makes 24.

**Five new edge glows.** **Roses**, a chrome vine that grows around your screen, **Christmas** lights, **Halloween** pumpkins, **Infinity** and **Flames**. **Rain** and **Petals** are new particles.

**New Reminders.** Give each one an icon, a color or your own picture, and roll the time in. You can also start a countdown. When the time is up, it plays its own sound and lights your screen in its color.

**New Focus.** It works the same way: pick an icon, a color and how long, for the focus and for the break. A ring counts down on the notch, and the light and sound tell you when to stop.

**A Files tab in the notch.** Drop files, pictures, links or text on it and drag them out when you need them. Pick a few and ask your AI about them together.

**Light from the notch.** It glows and sends a wave across the screen when a reminder is up or an AI agent starts, needs you or is done. While music plays, timers and agents sit in small circles beside the notch.

**Liquid glass.** For the open notch (**Settings › Notch › When open**) and for Glowtune's windows (**Settings › Themes › Window look**).

**A fresher desktop scene.**
- **Shuffle** picks a new look for one part or for everything.
- New clocks (Flip, Dial, Ring), docks (Orb, Ticker, Wave) and album art (Cassette, CD, Polaroid, Stack), and the Caustics background.
- The wallpaper and the scene keep their own looks, on every screen, and the wallpaper can be turned on or off per screen.
- Background **None** shows only the lyrics and the clock on your own Windows wallpaper.

**We're on Instagram:** @glowtune.glow. The link is in **Settings › Feedback**. A small card on start also asks if you'd like to support Glowtune; "Don't show this again" turns it off for good.

## Fixes

- Glowtune no longer freezes when you switch the notch to another screen.
- A crash inside Windows' own media controls no longer closes Glowtune.
- Windows' media pop-up says "Glowtune" for music playing in Glowtune, not "Unknown app".
- The notch and the edge glow reliably step aside for full-screen games, also when you click on another screen.
- Less processor use, most of all while nothing plays.
- The big cover is used instead of the small one, and never shows twice.

## Known issues

- **Roses, Christmas and Halloween are for looks.** They cover the edges of your windows a little. For working, pick a lighter shape like Ambient or Still.
- **Liquid glass uses a little more graphics power** while it's on screen. In games the notch is plain black.
- Glowtune installed from the Microsoft Store may show a plain blur instead of liquid glass.
- If you use Glowtune without installing it, Windows' media pop-up still says *Unknown app*.
- **Codex needs one more step.** After you press Connect, trust the new hooks in the Codex app (**Settings › Hooks**), then start a new chat.
- **Gemini CLI, Copilot CLI and Cursor** are less tested than Claude Code, Codex and Antigravity.
- **The desktop scene still uses some CPU while it's on screen**, and most of the memory goes to WebView2, the engine that draws Glowtune's windows.
- The installer isn't code-signed yet, so Windows SmartScreen shows a warning. Choose *More info › Run anyway*, or get Glowtune from the Microsoft Store.

## Found a bug?

Please tell us what happened and what you were playing. A screenshot helps.

- In Glowtune: **Settings › Feedback**
- Ask on [our Discord](https://discord.gg/j6sxamF2ds)
- [Open an issue on GitHub](https://github.com/glowtune/glowtune/issues/new)
- Follow [@glowtune.glow](https://www.instagram.com/glowtune.glow) on Instagram
- Email **Preet.saini.0@outlook.com**
