# Privacy

**Short version:** Glowtune runs entirely on your PC. It has no account, no server, no analytics, no ads and no tracking. It never sees your passwords. The only things that go online are listed below, each with the reason.

## What Glowtune keeps on your PC

| What | Where | Why |
|---|---|---|
| Settings and your themes | `%APPDATA%\dev.preet.glowtune\` | Your choices, and themes you made or installed |
| Lyrics cache | `%LOCALAPPDATA%\dev.preet.glowtune\lyrics\` | So a song's lyrics load instantly the next time |
| Ad-block filter lists, Store packs, small diagnostic notes | `%LOCALAPPDATA%\dev.preet.glowtune\` (cache) | Ad blocking; downloaded themes; notes that help fix a service whose website changed. They stay on your PC unless you choose to share them. |
| Your music-service logins | `%LOCALAPPDATA%\dev.preet.glowtune\services\<service>\` | Each service runs in its own web profile, like a separate browser, so you stay signed in |
| Recently played | Memory only | Shown on the desktop scene; forgotten when Glowtune closes |
| Listening history (on by default; switch off or delete it in Settings → Listening) | `%APPDATA%\dev.preet.glowtune\listening.jsonl` | Song title, artist, app and how long it played, for your own stats page. Never sent anywhere. |
| Your to-dos, reminders and focus timer | `%APPDATA%\dev.preet.glowtune\planner.json` | So they're still there after a restart. A picture you pick for a reminder is kept in it as a small copy, which is deleted once you answer the reminder. Never sent anywhere. |
| Where the things in the notch's Files tab are | `%APPDATA%\dev.preet.glowtune\shelf.json` | Only their paths, so the tab can show them. Files of yours are never moved or changed by us; take one off the list and it's forgotten. |
| Pictures, links and text you drop on the notch or on Glow | `%LOCALAPPDATA%\dev.preet.glowtune\kept\` | They aren't files yet, so we save each as a small one, and also a copy of a file another program made only for the drag (a mail's attachment). Nothing is saved unless you drop it. Take one off the list, or clear the list, and it's deleted; so is the oldest once there are more than 24 things. |
| Lyric cards you make (Ctrl+Alt+C) | `Pictures\Glowtune\` | Pictures you asked for |
| Scene presets, each screen's own look, and the wallpaper's own layout and styles | In your settings and Glowtune's local storage | The looks you save |
| What went wrong, if Glowtune crashes | `%LOCALAPPDATA%\dev.preet.glowtune\logs\trouble.txt` | The time, Glowtune's version and the place in our code. No song names, no files of yours. Never sent anywhere. |
| Your last song (for Resume) | `%APPDATA%\dev.preet.glowtune\last-played.json` and its cover | The song, artist, app and where you were, so Play can pick it up again. Never sent anywhere. |

**Your logins:** you sign in on the service's own page (Spotify, Apple, Google / YouTube, SoundCloud), inside Glowtune.
- Glowtune doesn't read, store or send your password. The service's page handles it, as it would in a browser.
- Each service has its own profile, so one service can't see another's cookies.

**Sound:** for the beat-reactive glow, Glowtune listens to your PC's audio output while music plays.
- It measures loudness and rhythm in memory, and nothing else.
- Audio is never recorded, saved or sent anywhere.
- It doesn't use your microphone.

**Sound effects (optional, off by default):** when you turn on the equalizer or song blending, Glowtune takes the sound of its own service window from Windows, changes it, and plays the result.
- This happens live, in memory, on your PC. To blend one song into the next, a few seconds of sound are held in memory and then dropped.
- Nothing is recorded, saved to disk or sent anywhere.
- Only the sound of Glowtune's own service windows is touched, never other apps.
- While effects are on, Windows shows the service window's own volume as almost zero. That is expected: the sound you hear comes from Glowtune. Turning effects off puts it back.

**Liquid glass (the open notch, and Settings → Themes → Window look):** to bend what's behind the glass, Glowtune looks at that part of your screen while the glass is showing.
- It stays in your graphics card's and PC's memory for as long as it's drawn. Nothing is saved, logged or sent anywhere.
- With the notch closed, or set to Black, and the window look on Blur, the screen isn't read at all.

**Lyrics timing:** when a song starts in another app (Spotify, your browser), Glowtune listens to that app's sound for its first few seconds, to hear where the singer comes in and line the lyrics up.
- It measures in memory and stops once it knows.
- Nothing is recorded, saved or sent anywhere, and the app's sound isn't changed.

## What goes online, and why

| Where to | What is sent | Why |
|---|---|---|
| **lrclib.net** | Song title, artist, album and length | To find synced lyrics. LRCLIB is a free, open lyrics database. |
| **music.163.com** (NetEase) and **lyrics.kugou.com** (KuGou), **only when LRCLIB has no synced lyrics** | Song title, artist and length | To find synced lyrics for more songs. |
| **itunes.apple.com** | What you type in search; the playing song’s title and artist; your top songs on the Listening page | Search results, a large copy of the album cover, and covers for your stats |
| The music service you open: **open.spotify.com**, **music.apple.com**, **music.youtube.com**, **soundcloud.com** (and SoundCloud's own API for autoplay suggestions) | Whatever that service's page sends | Same as using the service in a browser. Their own privacy policies apply. |
| **youtube-nocookie.com** | The video being shown | Music-video backgrounds on the desktop scene. YouTube's privacy-enhanced mode. |
| **Discord**, through the Discord app on your PC, **while Show on Discord is on** (on by default since 0.7; turn it off in Settings › Services, and only if Discord is running) | The song's title, artist and cover link, the app it plays in, how far into the song you are, and a Get Glowtune button linking to Glowtune's releases page | So your Discord profile shows what you're listening to. Discord's own privacy policy applies to what it shows. |
| **api.deezer.com**, then **itunes.apple.com**, **only with Show on Discord on** | The playing song's title and artist | To find a cover picture Discord can show (it needs a web link, not the picture on your PC). |
| **easylist.to**, **ublockorigin.github.io** | Nothing about you (a plain file download) | Up-to-date ad-block filter lists |
| **github.com** (Glowtune's own releases page) | Nothing about you (a plain file download). Not in the Microsoft Store copy, which the Store updates. | To see if a new Glowtune version is out: when Glowtune starts and every 6 hours (switch off in Settings → About). If you press **Update now**, the new installer comes from the same place. |
| **api.web3forms.com**, **only when you press Send** in Settings → Feedback | What you wrote (your name or nickname, kind, part of Glowtune, title, message, and for a review whether it may be shown on Glowtune's website), your email if you typed one, and, if "Include app info" is on: Glowtune's version and where it was installed from, your Windows version, which music app is playing, and which features are on (glow, desktop lyrics, scene, sound effects). Settings shows the exact list before you send. | So your message reaches the developer. Web3Forms passes it on by email. Never your songs, history or anything else. |
| A Store catalog address, **only if you add one** in Settings → Store | Nothing about you (a plain file download) | Extra themes |

That's the complete list. Glowtune has no server of its own, and nothing is sent to its developers unless you send feedback yourself.

The source code is public: you can check every network call yourself (`git grep -nE "https?://"`), or watch the app's traffic with any network monitor.

## Ad blocking
Ads are blocked only inside Glowtune's own windows. Glowtune doesn't change your browser, your system or any other app.

## Music from other apps
Glowtune reads what's playing from Windows' media controls: the title, artist, album, cover and position that apps like Spotify or your browser already share with Windows. That information stays on your PC, except the lyrics lookup described above.

## Other apps on your PC
- **Wallpaper Engine and Lively Wallpaper:** while Glowtune's scene is your wallpaper on every screen, Glowtune asks them to pause through their own command-line controls, and to play again when it's done. Their settings aren't changed.
- **Game mode** checks whether the window in front fills the screen. It doesn't look at what's in it.

## AI agents on the notch
When you connect an AI coding tool (for example Claude Code) in Settings, the notch shows what it's doing and lets you answer its questions.
- **Only on your click.** Glowtune adds a few entries to that tool's own settings file, after saving a dated backup next to it. Disconnect removes only Glowtune's entries.
- **It stays on your PC.** The tool hands each event to Glowtune through a private channel on your PC that only your Windows account can open; nothing else on the network can reach it.
- **Memory only.** The commands, file names and questions the notch shows are kept in memory while the agent works, then forgotten. They are never written to disk, logged or sent anywhere.
- **Nothing is allowed for you.** A permission or a question is only answered when you click on the notch. Without a click, the tool asks in its own window as usual.
- **Open terminal.** To bring a session's window forward, Glowtune looks at which program started that session and which window it owns, on your PC. Nothing is read from the window, and nothing is kept after you quit.
- **Your own AI.** A program you write can show up too by running `glowtune.exe --agent <name> --event …`. It talks to Glowtune through the same private channel and nothing else.
- **Local models at work.** Unless you turn off Settings › Notch › Local models on the notch, Glowtune looks at the names of the programs running on your PC every few seconds. If one runs a model (Ollama's or llama.cpp's), it reads how much processor time that program uses, once a second, to tell whether the model is writing a reply. It never reads a chat, a prompt or a reply. When a reply starts, it asks Ollama on your own PC (127.0.0.1) which model is loaded, to name the row. All of it stays on your PC.
- **Ollama and LM Studio.** While the "Add your own AI" panel is open, Glowtune asks Ollama and LM Studio on your own PC (127.0.0.1, every 5 seconds) whether they're running and which models are loaded. Nothing goes beyond your PC, and it stops when you close the panel.
- **A server you watch.** Only if you enter a server and press Watch, Glowtune runs your own `ssh` to that server with your own key and reads new lines of one file there (`~/.glowtune/events.jsonl`). It connects to that server only, opens no port on your PC or the server, and never accepts a server it doesn't already know. Lines from the server are cut short and kept in memory only, and can never answer anything for you. Nothing is sent back unless you also paste the setup command for Claude Code or Antigravity on that server (Glowtune never runs it for you; it adds a small helper file and a few entries to that tool's settings there, after saving a backup). Then a permission request on that server can wait for your Allow or Deny on the notch, and only a random request id and one of four words go back over the same connection: allow or deny (only after your click), pass (no card could be shown) or a short "a card is coming" note. Without a click, the tool asks in its own terminal as usual. Stop ends the connection, and so does quitting Glowtune.

## Things dropped on Glow
- **Only what you drop, only when you ask.** Of a dropped file Glowtune reads the name and size, and Windows makes the small picture on its card. An AI reads nothing until you pick a question.
- **Links.** Glowtune opens a kept link's page only when you ask an AI about it: once per question, without cookies or any sign-in. The website sees a visit from your PC's internet address, as with any browser. Only the page's text goes to the AI you chose, in a temporary file that's deleted with the answer. Addresses on your own PC or home network are never opened.
- **Who reads it is your choice, and the box says where it goes.** Claude Code, Codex or Antigravity read it with your own sign-in, so the file goes to that company, as it would if you asked in its own window. A model on this PC (Ollama, llama.cpp or LM Studio, at 127.0.0.1) reads up to 48 KB of a text or code file, and nothing leaves your PC.
- **Read only.** The tool is asked not to change, move or create files; Codex runs in its read-only sandbox and Claude Code may only read.
- **Continue in…** only when you press it: Glowtune hands your question and the answer to the tool you chose by a short-lived temporary file, which the terminal it opens reads and deletes at once. The chat then belongs to that tool, with your own sign-in, like any chat you start in it.
- **Memory only.** Glowtune shows the question and the answer, then forgets them. It never writes them to disk, logs them or sends them anywhere else. (The AI tool may keep its own history, as it does for any chat in it; Codex is asked not to, and hands its answer over in a temporary file that Glowtune deletes at once.)

## Glow on the desktop
- **Off unless you turn it on.** It shows the same agent events as the notch, held in memory only.
- **Typing pace counts key presses, never keys.** Only if you turn on Typing pace, Windows tells Glowtune each time a key goes down. Glowtune keeps the times of the last few seconds' presses in memory to work out words per minute, and saves only today's best number. Which key it was is never kept, saved or sent; it's looked at for a moment only to skip a key held down. No keyboard hook is installed, and turning it off stops it at once.

## Delete everything
1. Uninstall Glowtune: Windows Settings → Apps → Installed apps → Glowtune.
2. Delete the folders `%APPDATA%\dev.preet.glowtune` and `%LOCALAPPDATA%\dev.preet.glowtune`. This also signs you out of the services inside Glowtune.

## Questions
Open an issue on GitHub. For anything security-related, see [SECURITY.md](SECURITY.md).
