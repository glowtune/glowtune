# Glowtune 0.7.1

> **Early build.** Glowtune is new and still has bugs. If something breaks, please tell us (see *Found a bug?* below).

## What's new

**Glowtune has a new home.** Glowtune now lives at [github.com/glowtune/glowtune](https://github.com/glowtune/glowtune). Old links still lead there, and updates keep coming in by themselves.

**Glowtune is now under GPL-3.0.** It's still free and open source. You can use it, change it and share it, but anything built from Glowtune's code and shared must stay open source too.

And in case you skipped 0.7.0, here is everything it brought:

**Each screen its own look.** Got more than one monitor? Give every screen its own scene: its own background, lyric style, clock, album card, dock and colours, its own layout, and a glow in its own colours. Go to **Settings › Desktop scene › Your screens**, choose **Each screen its own**, then click a screen to set it up. **Use this look on every screen** copies one screen to all the others.

**Seven new lyric styles.** **Garden** grows flowers out of the words. **Stack** piles the lines up in depth. **Lens** glides a glass lens over each word as it's sung, and **Focus** is its calm version. **Poster** sets each line like a big print. **Messages** turns the song into a chat. **Spark** sends a spark along a thread of light, and each line forms where it lands.

**Three new backgrounds.** **Living cover** and **Aurora** move slowly over the whole cover. **ASCII cover** types the cover out in text characters.

**The wallpaper's own switches.** As your wallpaper, the scene now has its own Show switches for the lyrics, emoji, the clock, the moving background and the beat, apart from the normal scene.

**Layered Automix (beta).** When a song has a short break near its end and the next one fits, Automix leaves there and plays both together for a few bars, like a DJ set. Turn it off in **Settings › Sound › Automix**.

**A second key for any hotkey.** In **Settings › Hotkeys**, press **Add key** on any action to give it one more key of your own, next to its Ctrl+Alt key.

**Every mini player look does it all.** Disc, Card, Pill, Clear and Lyric now show the time, let you click or drag to jump in the song, and offer Resume when nothing is playing, just like Glass.

**Show on Discord is now on.** Your Discord profile shows what you're playing, with the cover and a Get Glowtune button. It turns on once with this update. If you don't want it, turn it off in **Settings › Services** and it stays off.

**Join our Discord.** Say hi, share your setup or ask for help: **Settings › About › Join the Discord**.

## Fixes

- Music no longer goes quiet or stalls when the music window is minimized or closed while the next song loads.
- A paused video in your browser no longer takes over Now playing for a moment when the song changes.
- The album card no longer stays empty when the big cover can't load.
- Your own glow colours now apply as soon as Glowtune starts, not only after you change a setting.
- Lyrics no longer shift their timing by themselves. They start in time with the song, and **Sync** and the nudge keys still work.
- With game mode on, Settings now says why the desktop lyrics keep the simple look.
- The Get Glowtune button on Discord, Report a bug and the update check now use the new address.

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
