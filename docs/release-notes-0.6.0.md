# Glowtune 0.6.0

> **Early build.** Glowtune is new and still has bugs. If something breaks, please tell us (see *Found a bug?* below).

> **🔊 Volume tip.** Turn the volume **all the way up inside Spotify, YouTube Music or SoundCloud**, then set how loud you want it with **Glowtune's** volume. With Automix, Crossfade or the Equalizer on, the two aren't linked.

## What's new

**As your wallpaper.** The desktop scene can now sit under your desktop icons, like a real wallpaper: just the background, the clock and the lyrics. Pick it in **Settings › Desktop scene › Where it sits**, or press **Ctrl+Alt+W** to switch between the wallpaper and the normal scene. **Ctrl+Alt+E** lets you move the wallpaper's lyrics and clock and choose their style and the background. The wallpaper keeps its own layout and styles, apart from the normal scene. Your own Windows wallpaper isn't changed and comes back when you turn it off.

**Game mode.** While a full-screen game is in front, the glow and the lyrics get lighter, so the game keeps the power. It can turn on by itself when a game starts; **Ctrl+Alt+G** or the tray turns it on or off.

**Pick up where you left off.** Glowtune remembers your last song and where you were in it. With nothing playing, press Play (or **Resume** in the player) to carry on, even days later.

**Lyrics for more songs.** When LRCLIB doesn't have a song, Glowtune also asks NetEase and KuGou, which have synced lyrics for many more songs.

**Listening on Discord.** Your Discord profile can show what you're playing, with the cover, the app and a moving progress bar. Off until you turn it on in **Settings › Services**.

**A welcome tour.** New users get a short intro, then a hands-on tour of the tray, the scene, the glow, lyrics and themes.

**Disc player.** The Disc mini player has **Change look** and **Hide** right inside the circle.

## Fixes

- Turning off **Lyrics on desktop** now always closes the floating lyrics, even after moving them or switching the lighter lyrics off.

## Known issues

- **As your wallpaper** can't be clicked (that's how a wallpaper works): use the mini player, the tray or the hotkeys. With desktop icons hidden it looks its best.
- **The desktop scene still uses some CPU while it's on screen**, and most of the memory goes to WebView2, the Edge engine that draws Glowtune's windows.
- **Apple Music** is barely tested.
- **The service's own volume slider and Glowtune's volume aren't linked** while Automix, Crossfade or the Equalizer is on.
- The installer isn't code-signed yet, so Windows SmartScreen shows a warning. Choose *More info › Run anyway*, or get Glowtune from the Microsoft Store.

## Found a bug?

Please tell us what happened and what you were playing. A screenshot helps.

- In Glowtune: **Settings › Feedback**
- [Open an issue on GitHub](https://github.com/preetsaini2004/glowtune/issues/new)
- Email **Preet.saini.0@outlook.com**
