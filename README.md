<div align="center">

<img src="docs/media/logo.png" width="72" height="72" alt="" />

<h1>Glowtune</h1>

### Your music, all over your screen

Glowtune follows whatever you play and puts it on your desktop: the album's colors around the edges of your screen, lyrics in time with the song, and a live wallpaper for the song that's on.

[Download for Windows](../../releases/latest) · [Microsoft Store](https://apps.microsoft.com/detail/9NGDWTHP2QGW) · [What's new](#new-in-07) · [Privacy](PRIVACY.md) · [Report a bug](#report-a-problem)

[![Latest release](https://img.shields.io/github/v/release/glowtune/glowtune?style=flat-square&label=release)](../../releases/latest)
[![Downloads](https://img.shields.io/github/downloads/glowtune/glowtune/total?style=flat-square)](../../releases)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?style=flat-square)](#install)
[![GPL-3.0 license](https://img.shields.io/github/license/glowtune/glowtune?style=flat-square)](LICENSE)

</div>

<table>
  <tr>
    <td colspan="2"><a href="#new-in-07"><img src="docs/media/wallpaper.webp" alt="Glowtune as the wallpaper: the clock and synced lyrics over a music video, under the desktop icons" /></a></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/media/glow.webp" alt="Screen edges glowing in the album's colors" /></td>
    <td width="50%"><img src="docs/media/lyrics.webp" alt="Synced lyrics filling the screen in the Lyrics view" /></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/media/scene.webp" alt="The desktop scene with the clock, the cover, recently played and up next" /></td>
    <td width="50%"><img src="docs/media/beat-walls.webp" alt="Water, Frost and Halftone wallpapers moving with the beat" /></td>
  </tr>
</table>

<sub>▶ The 75-second launch film is on the <a href="../../releases/tag/v0.2.0">0.2 release</a>.</sub>

> [!NOTE]
> Glowtune is an early build. Things will break now and then; when they do, please [tell us](#report-a-problem).

## What it does

**Edge glow.** The edges of your screens light up in the album's colors and pulse with the beat. Eleven shapes, from a soft ambient light to an equalizer, with particles if you like. It turns itself off when a game or video goes full screen.

**Lyrics in time.** Word by word, in 20 styles, from a quiet line floating over your desktop to the whole screen. If a song is off, press Sync near its start to line the lyrics up with the singer, or nudge them with Ctrl+Alt+, and . from any app.

**A desktop for the song.** A big clock, the cover, the lyrics, recently played and up next, over the album's colors, a moving wallpaper or the song's music video. Drag and resize anything, give every monitor its own look, and save the looks you like as presets.

**As your wallpaper.** Or put the scene under your desktop icons, like a real wallpaper: just the background, the clock and the lyrics, with their own layout and styles. Your own wallpaper is untouched and comes back when you turn it off.

**Your services in one place.** Spotify, Apple Music, YouTube Music and SoundCloud open in their own Glowtune windows. Sign in once and stay signed in, without the ads. Music playing anywhere else on your PC works too: the Spotify app, a browser tab, any player.

**Stays out of the way.** Start a full-screen game and Glowtune goes light by itself. Cover the scene with a window and it sleeps. Pause the music and it does nothing at all.

## New in 0.8.1

- **Your own model shows on the notch.** While a model on your PC writes a reply (the Ollama app, `ollama run`, llama.cpp), the notch shows it, with nothing to set up. Glowtune only watches how busy the model's process is; it never sees your chat.
- **Allow / Deny on a server too.** Claude Code and Antigravity on a server you watch over your own SSH can now ask on the notch, after a one-time setup command you paste on that server.
- **Antigravity** questions are answered on the card, and its permission cards can be turned on in Settings.
- **The closed notch lets clicks through** to the page behind it, and opens after a short pause (or on a click, if you prefer).

## New in 0.8

- **The notch.** A small black notch at the top of your screen: the cover and beat, a peek with the song's name, and a little player when you rest the cursor on it (drag to seek, volume, the line being sung). On by default; Ctrl+Alt+I hides it.
- **Your AI coding tools on the notch.** Claude Code, Codex and Antigravity (and Gemini CLI, Copilot CLI and Cursor) show what they're doing as moons around Glow, and Allow / Deny cards appear right on the notch. Open terminal brings a session's window forward. Your own AI, and one on a server over your own SSH, can show up too.
- **Drop a file on Glow** and ask a quick question: Claude Code, Codex, Antigravity or a model on your PC answers. Continue in… carries on in a terminal chat.
- **To-do, Reminders and Focus** in the notch, with Windows Do not disturb while you focus.
- **Glow on the desktop (off by default):** drag it, throw it, pet it, and send it back into the notch.

## New in 0.7

- **Each screen its own look.** With more than one monitor, every screen can have its own background, lyric style, clock, album card, dock, colours and glow. Settings › Desktop scene › Your screens.
- **Seven new lyric styles:** Garden, Stack, Lens, Focus, Poster, Messages and Spark.
- **Three new backgrounds:** Living cover, Aurora and ASCII cover.
- **The wallpaper's own switches** for the lyrics, emoji, clock, moving background and beat.
- **Layered Automix (beta):** when the next song fits, both play together for a few bars, like a DJ set.
- **A second key of your own** for any hotkey, and every mini player look can now seek and resume.
- **Show on Discord is now on**, with the cover and a Get Glowtune button. Turn it off in Settings › Services.
- **0.7.2:** resize anything from any edge or corner, the lyrics view keeps its own layout on every screen, and Reset layout is in the scene menu.
- **0.7.3:** the music video background finds the real video more often and skips videos that can't play outside YouTube.

Older versions are on the [releases page](../../releases).

## Install

**From GitHub:** download `Glowtune_x.y.z_x64-setup.exe` from the [latest release](../../releases/latest) and run it. It installs for your user only, no admin rights needed, and updates itself: a small card tells you when there's a new version.

**From the Microsoft Store:** [get it here](https://apps.microsoft.com/detail/9NGDWTHP2QGW). The Store keeps it updated, though new versions reach it a little after GitHub. If your PC has Smart App Control on, use the Store version: it blocks the GitHub installer.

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

## Hotkeys

They work from any app. Settings › Hotkeys has the full list.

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

## Good to know

- **Volume:** with Automix, Crossfade or the Equalizer on, keep the music service at full volume and use Glowtune's volume (the dock, the mini player or Ctrl+Alt+↑/↓). The two sliders aren't linked while those are on.
- **Apple Music and SoundCloud** are less tested than Spotify and YouTube Music. Reports with a screenshot help a lot.
- **Google sign-in** is sometimes refused inside apps. Sign in with your email instead.
- **Music videos with a long intro** run the lyrics early, because lyrics are timed to the album version.

<details>
<summary><b>How much does it use?</b></summary>

<br />

Glowtune's own engine is small: about 50 MB and close to 0% CPU. Most of the memory Task Manager shows belongs to WebView2, the Edge engine that draws Glowtune's windows, so it grows with what's on screen. With the glow on and no service window open, expect a few hundred MB. A Spotify window inside Glowtune costs about what Spotify costs in a browser tab, and a music video wallpaper is the most expensive thing you can turn on.

To keep it light: close the service window while it plays (the music keeps going), use a still wallpaper instead of the music video, and leave game mode on.

If you know how to make a WebView2 app lighter, an issue or pull request is very welcome.

</details>

## Privacy

No account, no analytics, no Glowtune server. Your settings, listening stats and lyric cards stay on your PC. What does go online (the services you open, lyrics lookups, cover art, and Discord unless you turn it off) is listed in [PRIVACY.md](PRIVACY.md).

## Report a problem

[Open an issue](../../issues/new/choose), send it from the app (Settings › Feedback), or email [Preet.saini.0@outlook.com](mailto:Preet.saini.0@outlook.com). Say what you did, what happened and what was playing; a screenshot helps. Security problems: [SECURITY.md](SECURITY.md).

## Build from source

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 20+, [pnpm](https://pnpm.io), and the Visual Studio C++ build tools.

```sh
cd app
pnpm install
pnpm tauri dev      # run with hot reload
pnpm tauri build    # build the installer
```

Run `./scripts/check.sh` (format, lint, tests and the front-end build) before sending changes. How the code is laid out: [docs/architecture.md](docs/architecture.md). How to help: [CONTRIBUTING.md](CONTRIBUTING.md).

## Thanks

These projects showed what music on a screen can feel like. Glowtune's code, designs and artwork are its own, but the sparks came from here:

- [iBaila](https://aestheticmac.com/ibaila): an edge light in the album's colors, and a living desktop for your music.
- [Needle](https://needlemac.com/): constellation lyrics, which became our Stars style.
- [Spicy Lyrics](https://github.com/Spikerko/spicy-lyrics): word-by-word lyrics over slowly moving album art.
- [Lyricscape](https://github.com/NIKSHITH-G/lyricscape): a playground of lyric styles that led to Rain, Orbit and Depth.
- [musikariV2](https://github.com/Hoshi-hikarin2208/musikariV2): the dreamy particles.
- [lyrcing](https://github.com/yuvraj0011/lyrcing): emoji bursting out of the lyrics.
- [type-garden](https://type-garden.vercel.app): letters that grow plants, which became our Garden style.
- [JIZURA](https://github.com/852wa/JIZURA): lyric-video motion, behind Shards, Code, Melt and Tags.
- Spotify's full-screen lyrics, which set the bar.

The notch is built on code from [Coucou](https://github.com/Louis-CFM/coucou) by Louis Raillé (MIT): its never-focused notch window, the bridge that lets the notch see and answer AI coding agents, and the animation engine behind Glow. Thank you for making it open source. Only the code is used; Glow, its sounds and Glowtune's look are our own, and Glowtune isn't made or endorsed by Coucou's author. The full notice is in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

Built with [Tauri](https://tauri.app), [Svelte](https://svelte.dev) and [wgpu](https://wgpu.rs). Lyrics from [LRCLIB](https://lrclib.net), NetEase and KuGou; artwork from the [iTunes Search API](https://performance-partners.apple.com/search-api). Ad blocking by Brave's [adblock-rust](https://github.com/brave/adblock-rust) with the [EasyList](https://easylist.to) and [uBlock Origin](https://github.com/uBlockOrigin/uAssets) lists, under their own licenses. Automix stretches tempo with [Signalsmith Stretch](https://github.com/Signalsmith-Audio/signalsmith-stretch).

Demo footage: "Green" written and performed by Robin Skinner (Cavetown), piano by Rachel Lyon; official music video by Guy Larsen and Taha Khan, a Penny4 production. Excerpts were trimmed, reframed and edited. [Source](https://commons.wikimedia.org/wiki/File:Cavetown_-_Green.webm), [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). The videos were made with [Remotion](https://www.remotion.dev); their source is in [`video/`](video/).

## License

[GPL-3.0](LICENSE): you can use, change and share Glowtune, but anything you build from its code and share must also be open source under GPL-3.0. Glowtune is an independent project, not affiliated with or endorsed by Spotify, Apple, Google / YouTube, SoundCloud, or the makers of the AI tools the notch works with (Anthropic, OpenAI, Google, GitHub, Cursor and others). Their names and logos belong to them and are used only to show which tool is which. You need your own account for each service and must follow its terms.
