<div align="center">

<img src="docs/media/logo.png" width="84" height="84" alt="" />

# Glowtune

### Your music, all over your screen

Album-colored glow around your screen edges · lyrics in time with the song · a live wallpaper for whatever's playing.

<br />

<!--
  HERO VIDEO: the best thing you can do for this page.
  1. Edit this file on github.com, drag your launch .mp4 into the editor.
  2. GitHub uploads it and pastes a link like
     https://github.com/user-attachments/assets/xxxxxxxx
  3. Put that link ALONE on its own line right here. GitHub turns it into a player.
  Then delete the clickable image below.
-->
<a href="../../releases/tag/v0.2.0">
  <img src="docs/media/wallpaper.webp" alt="Glowtune as the wallpaper: the clock and synced lyrics over a music video, under the desktop icons" width="860" />
</a>
<br />
<sub>▶ Click for the 75-second launch film</sub>

<br /><br />

**[⬇️ Download for Windows](../../releases/latest)** &nbsp;·&nbsp; **[🛍️ Microsoft Store](https://apps.microsoft.com/detail/9NGDWTHP2QGW)** &nbsp;·&nbsp; [🆕 What's new](#-new-in-09) &nbsp;·&nbsp; [🔒 Privacy](PRIVACY.md) &nbsp;·&nbsp; [🐞 Report a bug](#-report-a-problem) &nbsp;·&nbsp; **[☕ Support us](https://ko-fi.com/glowtune)**

[![Latest release](https://img.shields.io/github/v/release/glowtune/glowtune?style=flat-square&label=release)](../../releases/latest)
[![Downloads](https://img.shields.io/github/downloads/glowtune/glowtune/total?style=flat-square)](../../releases)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?style=flat-square)](#-install)
[![GPL-3.0 license](https://img.shields.io/github/license/glowtune/glowtune?style=flat-square)](LICENSE)

</div>

> [!NOTE]
> Glowtune is an early build. Things will break now and then; when they do, please [tell us](#-report-a-problem).

<p align="center">
  <b>Jump to:</b>
  <a href="#-see-it">See it</a> ·
  <a href="#-new-the-notch">The notch</a> ·
  <a href="#-what-it-does">Features</a> ·
  <a href="#-install">Install</a> ·
  <a href="#%EF%B8%8F-hotkeys">Hotkeys</a> ·
  <a href="#-new-in-09">What's new</a> ·
  <a href="#-faq">FAQ</a> ·
  <a href="#%EF%B8%8F-build-from-source">Build</a>
</p>

---

## 👀 See it

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/media/glow.webp" alt="Screen edges glowing in the album's colors" /><br />
      <b>Edge glow</b><br /><sub>The album's colors, pulsing with the beat</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/media/lyrics.webp" alt="Synced lyrics filling the screen in the Lyrics view" /><br />
      <b>Lyrics</b><br /><sub>Word by word, in 24 styles</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/media/scene.webp" alt="The desktop scene with the clock, the cover, recently played and up next" /><br />
      <b>Desktop scene</b><br /><sub>Clock, cover, lyrics, up next</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/media/beat-walls.webp" alt="Water, Frost and Halftone wallpapers moving with the beat" /><br />
      <b>Beat wallpapers</b><br /><sub>Water, Frost, Halftone and more</sub>
    </td>
  </tr>
</table>

## 🔔 New: the notch

<table>
  <tr>
    <td width="42%" align="center" valign="top">

https://github.com/user-attachments/assets/bbf7b696-b509-463b-b482-4fcc90815510

<sub>▶ 50-second tour</sub>

</td>
    <td width="58%" valign="top">

A small black notch at the top of your screen, and the home of everything below.

- 🎵 **Just hover.** Cover and beat, a peek with the song's name, and a little player when you rest the cursor on it.
- 🤖 **Your AI coding tools, live.** Claude Code, Codex and Antigravity (plus Gemini CLI, Copilot CLI and Cursor) show what they're doing, and **Allow / Deny** cards appear right on the notch.
- 🖥️ **Models on your PC too.** Ollama and llama.cpp show up while they write a reply, with nothing to set up.
- 🌐 **Servers over SSH.** Allow or deny Claude Code and Antigravity running on a server you watch.
- 📎 **Drop a file on Glow** and ask a quick question.
- ✅ **To-do, Reminders and Focus**, with countdowns, a sound and a light when the time is up, and Windows Do not disturb while you focus.
- 🗂️ **A Files tab.** Drop files, pictures, links or text on it and drag them out later.

<sub><kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>I</kbd> hides it. <a href="#-new-in-09">What's new in 0.9 →</a></sub>

</td>
  </tr>
</table>

## ✨ What it does

Click a feature to open it.

<details open>
<summary><b>🌈 Edge glow</b> &nbsp;<sub>the edges of your screens light up</sub></summary>

<br />

The edges of your screens light up in the album's colors and pulse with the beat. Sixteen shapes, from a soft ambient light to a chrome rose vine, with particles if you like. It turns itself off when a game or video goes full screen.

<table>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/glow-ambient.webp" alt="Ambient" width="100%" /><br /><sub><b>Ambient</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/glow-still.webp" alt="Still" width="100%" /><br /><sub><b>Still</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/glow-corner-pulse.webp" alt="Corner pulse" width="100%" /><br /><sub><b>Corner pulse</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/glow-travelling-swell.webp" alt="Travelling swell" width="100%" /><br /><sub><b>Travelling swell</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/glow-distortion.webp" alt="Distortion" width="100%" /><br /><sub><b>Distortion</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/glow-lava-lamp.webp" alt="Lava lamp" width="100%" /><br /><sub><b>Lava lamp</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/glow-comets.webp" alt="Comets" width="100%" /><br /><sub><b>Comets</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/glow-aurora.webp" alt="Aurora" width="100%" /><br /><sub><b>Aurora</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/glow-equalizer.webp" alt="Equalizer" width="100%" /><br /><sub><b>Equalizer</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/glow-neon.webp" alt="Neon" width="100%" /><br /><sub><b>Neon</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/glow-tide.webp" alt="Tide" width="100%" /><br /><sub><b>Tide</b></sub></td>
    <td width="33%"></td>
  </tr>
</table>

<details>
<summary><sub>✨ See seven of the nine particle styles</sub></summary>

<table>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/particles-dots.webp" alt="Dots" width="100%" /><br /><sub><b>Dots</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/particles-stars.webp" alt="Stars" width="100%" /><br /><sub><b>Stars</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/particles-dust.webp" alt="Dust" width="100%" /><br /><sub><b>Dust</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/particles-embers.webp" alt="Embers" width="100%" /><br /><sub><b>Embers</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/particles-snow.webp" alt="Snow" width="100%" /><br /><sub><b>Snow</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/particles-fireflies.webp" alt="Fireflies" width="100%" /><br /><sub><b>Fireflies</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/particles-bubbles.webp" alt="Bubbles" width="100%" /><br /><sub><b>Bubbles</b></sub></td>
    <td width="33%"></td>
    <td width="33%"></td>
  </tr>
</table>

</details>

</details>

<details>
<summary><b>🎤 Lyrics in time</b> &nbsp;<sub>word by word, 24 styles</sub></summary>

<br />

Word by word, in 24 styles, from a quiet line floating over your desktop to the whole screen. If a song is off, press **Sync** near its start to line the lyrics up with the singer, or nudge them with <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>,</kbd> and <kbd>.</kbd> from any app.

<table>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-flow.webp" alt="Flow" width="100%" /><br /><sub><b>Flow</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-bold.webp" alt="Bold" width="100%" /><br /><sub><b>Bold</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-karaoke.webp" alt="Karaoke" width="100%" /><br /><sub><b>Karaoke</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-outline.webp" alt="Outline" width="100%" /><br /><sub><b>Outline</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-sticker.webp" alt="Sticker" width="100%" /><br /><sub><b>Sticker</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-stars.webp" alt="Stars" width="100%" /><br /><sub><b>Stars</b></sub></td>
  </tr>
</table>

<details>
<summary><sub>🎤 See 14 more styles</sub></summary>

<table>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-depth.webp" alt="Depth" width="100%" /><br /><sub><b>Depth</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-rain.webp" alt="Rain" width="100%" /><br /><sub><b>Rain</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-orbit.webp" alt="Orbit" width="100%" /><br /><sub><b>Orbit</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-shards.webp" alt="Shards" width="100%" /><br /><sub><b>Shards</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-code.webp" alt="Code" width="100%" /><br /><sub><b>Code</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-melt.webp" alt="Melt" width="100%" /><br /><sub><b>Melt</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-tags.webp" alt="Tags" width="100%" /><br /><sub><b>Tags</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-garden.webp" alt="Garden" width="100%" /><br /><sub><b>Garden</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-stack.webp" alt="Stack" width="100%" /><br /><sub><b>Stack</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-lens.webp" alt="Lens" width="100%" /><br /><sub><b>Lens</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-focus.webp" alt="Focus" width="100%" /><br /><sub><b>Focus</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-poster.webp" alt="Poster" width="100%" /><br /><sub><b>Poster</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-messages.webp" alt="Messages" width="100%" /><br /><sub><b>Messages</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/lyrics-spark.webp" alt="Spark" width="100%" /><br /><sub><b>Spark</b></sub></td>
    <td width="33%"></td>
  </tr>
</table>

</details>

</details>

<details>
<summary><b>🎨 Wallpapers that move</b> &nbsp;<sub>12 looks, all on the beat</sub></summary>

<br />

A moving wallpaper for whatever's playing, in twelve looks. They all move with the beat.

<table>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/wall-album-art.webp" alt="Album art" width="100%" /><br /><sub><b>Album art</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/wall-cover.webp" alt="Cover" width="100%" /><br /><sub><b>Cover</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/wall-water.webp" alt="Water" width="100%" /><br /><sub><b>Water</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/wall-frost.webp" alt="Frost" width="100%" /><br /><sub><b>Frost</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/wall-halftone.webp" alt="Halftone" width="100%" /><br /><sub><b>Halftone</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/wall-mosaic.webp" alt="Mosaic" width="100%" /><br /><sub><b>Mosaic</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/wall-silk.webp" alt="Silk" width="100%" /><br /><sub><b>Silk</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/wall-dots.webp" alt="Dots" width="100%" /><br /><sub><b>Dots</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/wall-living-cover.webp" alt="Living cover" width="100%" /><br /><sub><b>Living cover</b></sub></td>
  </tr>
  <tr>
    <td width="33%" align="center"><img src="docs/media/clips/wall-aurora.webp" alt="Aurora" width="100%" /><br /><sub><b>Aurora</b></sub></td>
    <td width="33%" align="center"><img src="docs/media/clips/wall-ascii-cover.webp" alt="ASCII cover" width="100%" /><br /><sub><b>ASCII cover</b></sub></td>
    <td width="33%"></td>
  </tr>
</table>

</details>

<details>
<summary><b>🖥️ A desktop for the song</b> &nbsp;<sub>drag, resize, save as presets</sub></summary>

<br />

A big clock, the cover, the lyrics, recently played and up next, over the album's colors, a moving wallpaper or the song's music video. Drag and resize anything, give every monitor its own look, and save the looks you like as presets.

</details>

<details>
<summary><b>🪟 As your wallpaper</b> &nbsp;<sub>under your desktop icons</sub></summary>

<br />

Put the scene under your desktop icons, like a real wallpaper: just the background, the clock and the lyrics, with their own layout and styles. Your own wallpaper is untouched and comes back when you turn it off.

</details>

<details>
<summary><b>🎧 Your services in one place</b> &nbsp;<sub>Spotify · Apple Music · YouTube Music · SoundCloud</sub></summary>

<br />

Spotify, Apple Music, YouTube Music and SoundCloud open in their own Glowtune windows. Sign in once and stay signed in, without the ads. Music playing anywhere else on your PC works too: the Spotify app, a browser tab, any player.

</details>

<details>
<summary><b>😴 Stays out of the way</b> &nbsp;<sub>games, windows, paused music</sub></summary>

<br />

Start a full-screen game and Glowtune goes light by itself. Cover the scene with a window and it sleeps. Pause the music and it does nothing at all.

</details>

## 📥 Install

<table>
  <tr>
    <td width="50%" valign="top">

### From GitHub

Download `Glowtune_x.y.z_x64-setup.exe` from the [latest release](../../releases/latest) and run it. It installs for your user only, no admin rights needed, and updates itself: a small card tells you when there's a new version.

**[⬇️ Latest release](../../releases/latest)**

</td>
    <td width="50%" valign="top">

### From the Microsoft Store

The Store keeps it updated, though new versions reach it a little after GitHub. If your PC has Smart App Control on, use the Store version: it blocks the GitHub installer.

**[🛍️ Get it on the Store](https://apps.microsoft.com/detail/9NGDWTHP2QGW)**

</td>
  </tr>
</table>

Needs Windows 10 or 11 (64-bit). The installer fetches Microsoft's WebView2 runtime if your PC doesn't have it.

<details>
<summary><b>Windows says "Windows protected your PC"?</b></summary>

<br />

Windows shows this for new downloads it hasn't seen often yet. It isn't a virus warning. To check the file is the one we published, compare its fingerprint with `SHA256SUMS.txt` on the release page:

```powershell
Get-FileHash .\Glowtune_x.y.z_x64-setup.exe
```

If they match, choose **More info**, then **Run anyway**. Never turn off Microsoft Defender for any app.

</details>

## ⌨️ Hotkeys

They work from any app. Settings › Hotkeys has the full list.

<details>
<summary><b>Show all hotkeys</b> &nbsp;<sub>everything starts with Ctrl+Alt</sub></summary>

<br />

| Ctrl+Alt + | Does | Ctrl+Alt + | Does |
|---|---|---|---|
| Space | Play / pause | L | Desktop lyrics on / off |
| ← / → | Previous / next song | D | Desktop scene on / off |
| ↑ / ↓ | Volume | W | Scene as your wallpaper / behind your windows |
| , / . | Lyrics later / earlier | E | Edit the wallpaper's lyrics and clock |
| T | Lyrics timing back to 0 s | G | Game mode on / off |
| C | Lyric card of the line being sung | S | Sleep timer |
| P | Mini player | O | Settings |
| 1–9 | Your saved presets | N | Next preset |

</details>

## 🆕 New in 0.9

- **Four new lyric styles:** Chrome, Editor, Spiral and Graph.
- **Five new edge glows:** Roses, Christmas, Halloween, Infinity and Flames, and two new particles, Rain and Petals.
- **New Reminders and Focus on the notch:** icons, colors, countdowns, a time you roll in, and a sound and light when the time is up.
- **A Files tab in the notch:** drop files, pictures, links or text on it, drag them out later, or ask your AI about a few of them together.
- **Light from the notch** when a reminder is up or an AI agent starts, needs you or is done.
- **Liquid glass** for the open notch and for Glowtune's windows.
- **Shuffle, new clocks, docks and album art** in the desktop scene. The wallpaper and the scene keep their own looks on every screen, and the background can be your own Windows wallpaper.
- **Steadier and lighter:** a freeze and a crash are fixed, and it uses less CPU.

<details>
<summary><b>New in 0.8.1</b> &nbsp;<sub>local models, AI on a server</sub></summary>

<br />

- **Your own model shows on the notch.** While a model on your PC writes a reply (the Ollama app, `ollama run`, llama.cpp), the notch shows it, with nothing to set up. Glowtune only watches how busy the model's process is; it never sees your chat.
- **Allow / Deny on a server too.** Claude Code and Antigravity on a server you watch over your own SSH can now ask on the notch, after a one-time setup command you paste on that server.
- **Antigravity** questions are answered on the card, and its permission cards can be turned on in Settings.
- **The closed notch lets clicks through** to the page behind it, and opens after a short pause (or on a click, if you prefer).

<details>
<summary><b>0.8.1 setup tips and known issues</b></summary>

<br />

- **Local models:** turn it off in Settings › Notch (*Local models on the notch*). LM Studio shows whether it's running, but its work isn't shown yet.
- **AI on a server:** Agents › Add your own AI › On a server. You need an SSH key that works without a password, and `python3` on the server (Linux and macOS servers).
- **Antigravity** permission cards are off by default: Settings › Notch › *Antigravity: ask on the notch*.
- **Codex needs one more step.** After you press Connect, trust the new hooks in the Codex app (Settings › Hooks), then start a new chat. AI sessions that were already open when you pressed Connect don't show up.
- **Gemini CLI, Copilot CLI and Cursor** are less tested than Claude Code, Codex and Antigravity.
- The installer isn't code-signed yet, so SmartScreen shows a warning. Choose *More info › Run anyway*, or use the Microsoft Store.

</details>

</details>

<details>
<summary><b>New in 0.8</b> &nbsp;<sub>the notch, AI coding tools, Glow</sub></summary>

<br />

- **The notch.** A small black notch at the top of your screen: the cover and beat, a peek with the song's name, and a little player when you rest the cursor on it (drag to seek, volume, the line being sung). On by default; <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>I</kbd> hides it.
- **Your AI coding tools on the notch.** Claude Code, Codex and Antigravity (and Gemini CLI, Copilot CLI and Cursor) show what they're doing as moons around Glow, and Allow / Deny cards appear right on the notch. Open terminal brings a session's window forward. Your own AI, and one on a server over your own SSH, can show up too.
- **Drop a file on Glow** and ask a quick question: Claude Code, Codex, Antigravity or a model on your PC answers. Continue in… carries on in a terminal chat.
- **To-do, Reminders and Focus** in the notch, with Windows Do not disturb while you focus.
- **Glow on the desktop (off by default):** drag it, throw it, pet it, and send it back into the notch.

</details>

<details>
<summary><b>New in 0.7</b> &nbsp;<sub>per-screen looks, new lyric styles, Automix</sub></summary>

<br />

- **Each screen its own look.** With more than one monitor, every screen can have its own background, lyric style, clock, album card, dock, colours and glow. Settings › Desktop scene › Your screens.
- **Seven new lyric styles:** Garden, Stack, Lens, Focus, Poster, Messages and Spark.
- **Three new backgrounds:** Living cover, Aurora and ASCII cover.
- **The wallpaper's own switches** for the lyrics, emoji, clock, moving background and beat.
- **Layered Automix (beta):** when the next song fits, both play together for a few bars, like a DJ set.
- **A second key of your own** for any hotkey, and every mini player look can now seek and resume.
- **Show on Discord is now on**, with the cover and a Get Glowtune button. Turn it off in Settings › Services.
- **0.7.2:** resize anything from any edge or corner, the lyrics view keeps its own layout on every screen, and Reset layout is in the scene menu.
- **0.7.3:** the music video background finds the real video more often and skips videos that can't play outside YouTube.

</details>

Older versions are on the [releases page](../../releases).

## ❓ FAQ

<details>
<summary><b>The volume sliders don't match</b></summary>

<br />

With Automix, Crossfade or the Equalizer on, keep the music service at full volume and use Glowtune's volume (the dock, the mini player or <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>↑</kbd>/<kbd>↓</kbd>). The two sliders aren't linked while those are on.

</details>

<details>
<summary><b>Which services are best tested?</b></summary>

<br />

Spotify and YouTube Music. Apple Music and SoundCloud are less tested, so reports with a screenshot help a lot.

</details>

<details>
<summary><b>Google sign-in is refused</b></summary>

<br />

Google sometimes refuses sign-in inside apps. Sign in with your email instead.

</details>

<details>
<summary><b>Lyrics run early on a music video</b></summary>

<br />

Music videos with a long intro run the lyrics early, because lyrics are timed to the album version.

</details>

<details>
<summary><b>How much does it use?</b></summary>

<br />

Glowtune's own engine is small: about 50 MB and close to 0% CPU. Most of the memory Task Manager shows belongs to WebView2, the Edge engine that draws Glowtune's windows, so it grows with what's on screen. With the glow on and no service window open, expect a few hundred MB. A Spotify window inside Glowtune costs about what Spotify costs in a browser tab, and a music video wallpaper is the most expensive thing you can turn on.

To keep it light: close the service window while it plays (the music keeps going), use a still wallpaper instead of the music video, and leave game mode on.

If you know how to make a WebView2 app lighter, an issue or pull request is very welcome.

</details>

## 🔒 Privacy

No account, no analytics, no Glowtune server. Your settings, listening stats and lyric cards stay on your PC. What does go online (the services you open, lyrics lookups, cover art, and Discord unless you turn it off) is listed in [PRIVACY.md](PRIVACY.md).

## 🐞 Report a problem

[Open an issue](../../issues/new/choose), send it from the app (Settings › Feedback), ask on [our Discord](https://discord.gg/j6sxamF2ds), write to us on [Instagram](https://www.instagram.com/glowtune.glow), or email [Preet.saini.0@outlook.com](mailto:Preet.saini.0@outlook.com). Say what you did, what happened and what was playing; a screenshot helps. Security problems: [SECURITY.md](SECURITY.md).

## ☕ Support Glowtune

Glowtune is free and open source. If you enjoy it, you can [buy us a coffee on Ko-fi](https://ko-fi.com/glowtune). Tips are optional, and they help us keep building it.

## 🛠️ Build from source

<details>
<summary><b>Show build steps</b></summary>

<br />

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 20+, [pnpm](https://pnpm.io), and the Visual Studio C++ build tools.

```sh
cd app
pnpm install
pnpm tauri dev      # run with hot reload
pnpm tauri build    # build the installer
```

Run `./scripts/check.sh` (format, lint, tests and the front-end build) before sending changes. How the code is laid out: [docs/architecture.md](docs/architecture.md). How to help: [CONTRIBUTING.md](CONTRIBUTING.md).

</details>

## 💛 Thanks

<details>
<summary><b>Inspiration, credits and demo footage</b></summary>

<br />

These projects showed what music on a screen can feel like. Glowtune's code, designs and artwork are its own, but the sparks came from here:

- [iBaila](https://aestheticmac.com/ibaila): an edge light in the album's colors, and a living desktop for your music.
- [Needle](https://needlemac.com/): constellation lyrics, which became our Stars style.
- [Spicy Lyrics](https://github.com/Spikerko/spicy-lyrics): word-by-word lyrics over slowly moving album art.
- [Lyricscape](https://github.com/NIKSHITH-G/lyricscape): a playground of lyric styles that led to Rain, Orbit and Depth.
- [musikariV2](https://github.com/Hoshi-hikarin2208/musikariV2): the dreamy particles.
- [lyrcing](https://github.com/yuvraj0011/lyrcing): emoji bursting out of the lyrics.
- [type-garden](https://type-garden.vercel.app): letters that grow plants, which became our Garden style.
- [JIZURA](https://github.com/852wa/JIZURA): lyric-video motion, behind Shards, Code, Melt and Tags.
- [LyricalStudio](https://github.com/arijit-debug/LyricalStudio): the lyric graph, which became our Graph style.
- [Lyricod](https://github.com/Indarkdust/Lyricod-App): real liquid glass on Windows, which became our Liquid glass window look.
- Spotify's full-screen lyrics, which set the bar.

The notch is built on code from [Coucou](https://github.com/Louis-CFM/coucou) by Louis Raillé (MIT): its never-focused notch window, the bridge that lets the notch see and answer AI coding agents, and the animation engine behind Glow. Thank you for making it open source. Only the code is used; Glow, its sounds and Glowtune's look are our own, and Glowtune isn't made or endorsed by Coucou's author. The full notice is in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

Built with [Tauri](https://tauri.app), [Svelte](https://svelte.dev) and [wgpu](https://wgpu.rs). Lyrics from [LRCLIB](https://lrclib.net), NetEase and KuGou; artwork from the [iTunes Search API](https://performance-partners.apple.com/search-api). Ad blocking by Brave's [adblock-rust](https://github.com/brave/adblock-rust) with the [EasyList](https://easylist.to) and [uBlock Origin](https://github.com/uBlockOrigin/uAssets) lists, under their own licenses. Automix stretches tempo with [Signalsmith Stretch](https://github.com/Signalsmith-Audio/signalsmith-stretch).

Demo footage: "Green" written and performed by Robin Skinner (Cavetown), piano by Rachel Lyon; official music video by Guy Larsen and Taha Khan, a Penny4 production. Excerpts were trimmed, reframed and edited. [Source](https://commons.wikimedia.org/wiki/File:Cavetown_-_Green.webm), [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). The videos were made with [Remotion](https://www.remotion.dev); their source is in [`video/`](video/).

</details>

## 📄 License

[GPL-3.0](LICENSE): you can use, change and share Glowtune, but anything you build from its code and share must also be open source under GPL-3.0. Glowtune is an independent project, not affiliated with or endorsed by Spotify, Apple, Google / YouTube, SoundCloud, or the makers of the AI tools the notch works with (Anthropic, OpenAI, Google, GitHub, Cursor and others). Their names and logos belong to them and are used only to show which tool is which. You need your own account for each service and must follow its terms.

<p align="right"><a href="#glowtune">↑ Back to top</a></p>
