# Glowtune 0.8.0

> **Early build.** Glowtune is new and still has bugs. If something breaks, please tell us (see *Found a bug?* below).

> **New to Glowtune 0.7 or older?** This is the biggest update so far: a notch at the top of your screen, Glow, and your AI coding tools in one place. Everything from 0.7.x is still here.

## What's new

**The notch.** A small black notch sits at the top of your main screen. Resting, it shows the cover and the beat. When the song changes it peeks with the song's name for a moment. Rest the cursor on it and it opens into a little player: previous, play and next, **drag the bar to jump in the song**, **a volume slider** that slides out from the speaker, and the line being sung. It's on by default. Turn it off in **Settings › Notch**, hide it with **Ctrl+Alt+I** (a thin strip stays to bring it back), or pick the **Island** shape instead.

**It gets out of your way.** It hides over a full-screen game or video, steps aside while you drag a window to the top of the screen, and shrinks over a maximized window. An alarm still breaks through.

**Glow.** A little companion lives in the notch. It dances to your music, falls asleep when nothing plays, gets curious when you tap it, and cheers when you finish something.

**To-do, Reminders and Focus.** Open the notch and use the tabs. Add tasks, set reminders and alarms (they pop out of the notch and ring), and start a Focus stretch with a countdown. While Focus runs, Windows **Do not disturb** is on, the music rests on the break, and your Discord shows you're focusing. **Focus with this** starts one from the song that's playing.

**Your AI coding tools, on the notch.** Connect **Claude Code**, **Codex** or **Antigravity** in **Settings › Notch** (Gemini CLI, Copilot CLI and Cursor connect the same way, but are less tested). Each session becomes a small moon around Glow: amber when it needs you, green when it's done. Open the notch's **Agents** tab to see what each one is doing, step by step. When a tool asks permission, an **Allow / Deny / Always** card appears on the notch; questions with choices show their choices there too. **Open terminal** brings the session's own window forward. Nothing is ever allowed for you: without a click, the tool asks in its own window as usual.

**Your own AI too.** A program you write can show up with a single command, a model on your PC through Ollama or LM Studio shows whether it's running, and an AI on a **server** (a VPS, a home server, a cloud machine) can be watched over your own SSH. Watching is read-only: nothing is sent back.

**Drop a file on Glow.** Drag a file onto the notch and Glow opens a box: pick a quick question for that kind of file (Summarize, Explain it simply, Make a to-do list, Find bugs…) or type your own, and choose who answers: Claude Code, Codex, Antigravity, or a model on your PC. Drop more files to add them. Turn the answer into a to-do, or press **Continue in…** to carry on in a terminal chat with the tool you chose.

**Glow on the desktop (off by default).** Let Glow out of the notch onto your desktop. Drag it, throw it across your screens, pet it, and it startles if you shake it too hard. It shows your agents as moons and bubbles, knocks when a question is waiting, and drops files into the same box. Glow can float back into the notch whenever you want. With **Typing pace** (also off by default) it counts your key presses, never which keys, and nudges you to rest your eyes.

**A new quick menu.** Right-click the notch or press **⋯** for Lyrics, Game mode, Glow out and Hide as one-tap tiles, plus the scene, sleep timer, notch shape, Settings and Quit. Clicking anywhere else closes it.

## Fixes

- The Settings › Notch page has its own section: the notch, who sits in it, and AI agents.
- The tray has a **Notch** on/off item.

## Known issues

- **Codex needs one more step.** After you press Connect, trust the new hooks in the Codex app (**Settings › Hooks**, or **Review hooks** in the chat box; in the terminal, type `/hooks`), then start a new chat. Without that, Codex shows nothing on the notch.
- AI sessions that were already open when you pressed Connect don't show up. Start a new one.
- **Gemini CLI, Copilot CLI and Cursor** are less tested than Claude Code, Codex and Antigravity.
- Watching **a server** is new. It needs a key that works without a password prompt, and you have to connect once by hand so your PC knows the server.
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
