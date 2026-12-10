# Glowtune 0.7.2

> **Early build.** Glowtune is new and still has bugs. If something breaks, please tell us (see *Found a bug?* below).

## What's new

**Resize from any edge.** In **Edit layout**, grab any side or corner of the clock, the album card, the lyrics, the lists or the dock to resize it. The side you didn't grab stays where it is.

**The lyrics view has its own layout.** Changes you make in the lyrics view stay there, and the desktop scene keeps its own layout. In the lyrics view the lyrics sit on the left, in the middle or on the right: pick a side with the buttons, then drag an edge to change the size. The side buttons keep your size.

**The lyrics view on every screen.** When each screen has its own look, every screen now shows the lyrics view's buttons and the corner player, so you can change it or leave it from any monitor. Each screen remembers whether its lyrics view is on, and its own side and size.

**Reset layout in the scene menu.** Click **Reset layout** twice to put the clock, album art, lyrics, recently played, up next and the dock back where they started. In the lyrics view it resets the lyrics size.

**Album art on or off.** Show or hide the album card from the scene menu or **Settings › Desktop scene › Show**. Presets remember it.

**Move the scene menu.** Drag the scene menu by its title to put it anywhere. Double-click the title to put it back.

**Easier wallpaper editing.** While you arrange the wallpaper, its look panel stays on top and fades while you move or resize things, so you can see what's under it. Drag the panel by its title. **Back to default** resets the wallpaper's layout and its own look.

New to 0.7? It also brought a look for each screen, seven new lyric styles (Garden, Stack, Lens, Focus, Poster, Messages and Spark), three new backgrounds (Living cover, Aurora and ASCII cover), the wallpaper's own switches, Layered Automix (beta), a second key for any hotkey, seek and Resume in every mini player look, and Show on Discord.

## Fixes

- Edit layout in the lyrics view no longer moves the desktop scene's lyrics out of sight.
- Anything dragged or resized past the edge of the screen comes back onto it. Layouts saved off screen by older versions are fixed when the scene opens.
- With one look on all screens, a layout change on the main screen now reaches the other screens straight away.
- The wallpaper's look panel no longer slips under the block you're moving.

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
