# Glowtune 0.7.3

> **Early build.** Glowtune is new and still has bugs. If something breaks, please tell us (see *Found a bug?* below).

## Fixes

**The music video background finds the real video more often.** Many songs now get their actual music video where they used to get an audio-only upload with a still picture, or nothing at all. This helps most with songs from big labels, whose video titles often shorten the artists' names.

**No more "Video unavailable".** Some uploaders don't let their videos play outside YouTube. Glowtune now skips those and tries the next video for the song. If none of them can play, you see the scene's normal background instead of YouTube's error screen.

Missed 0.7.2? It brought resizing from any edge or corner in Edit layout, the lyrics view's own layout on every screen, Reset layout in the scene menu, album art on or off, and a scene menu you can move.

## Known issues

- **Your colours** on a screen tint the lyrics, the clock, the dock, the glow and the Dots, Living cover, Aurora and Silk backgrounds. The other backgrounds take their colours from the cover.
- The **lighter desktop scene** (preview) uses one look for every screen.
- **As your wallpaper** can't be clicked (that's how a wallpaper works): use the mini player, the tray or the hotkeys.
- **The desktop scene still uses some CPU while it's on screen**, and most of the memory goes to WebView2, the engine that draws Glowtune's windows.
- **Apple Music** is barely tested.
- **The service's own volume slider and Glowtune's volume aren't linked** while Automix, Crossfade or the Equalizer is on.
- The installer isn't code-signed yet, so Windows SmartScreen shows a warning. Choose *More info › Run anyway*, or get Glowtune from the Microsoft Store.

## Found a bug?

Please tell us what happened and what you were playing. A screenshot helps.

- In Glowtune: **Settings › Feedback**
- Ask on [our Discord](https://discord.gg/j6sxamF2ds)
- [Open an issue on GitHub](https://github.com/glowtune/glowtune/issues/new)
- Email **Preet.saini.0@outlook.com**
