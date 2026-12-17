# Glowtune 0.8.1

> **Early build.** Glowtune is new and still has bugs. If something breaks, please tell us (see *Found a bug?* below).

## What's new

**A model on your PC shows on the notch.** While a model writes a reply, a row like *qwen2.5vl:3b · answering* appears on the notch by itself, and goes away when the reply is done. It works with the **Ollama** app, `ollama run` in a terminal and **llama.cpp**, with nothing to set up. Glowtune only watches how busy the model's process is. It never sees your chat. Turn it off in **Settings › Notch** (*Local models on the notch*).

**Allow / Deny cards for an AI on a server.** If you watch a server over your own SSH, Claude Code and Antigravity on that server can now ask on the notch, with the command or file in front of you. Open **Agents › Add your own AI › On a server**, choose **Claude Code** or **Antigravity** under *Set up the server*, and paste the command on the server once. Nothing is allowed for you: without a click, the tool asks in its own terminal as usual. Only an id and one word (allow or deny, after your click) go back to the server.

**Antigravity, on this PC too.** Its questions are answered on the card, and its permission cards can be turned on in **Settings › Notch** (*Antigravity: ask on the notch*, off by default, because Antigravity can't say which commands it would have asked about).

**The closed notch lets clicks through.** Clicks go to the page behind it. Rest the cursor on it for a moment and it opens; in **Settings › Notch** (*What opens it*) you can pick a click instead.

## Fixes

- **Connect your AI tools** opens Settings at the AI agents card, not the player page.
- The Settings button on the notch works again.
- The **On a server** panel fits inside the notch and scrolls when it has to.
- The notch no longer shows a lyric line.
- Copy buttons no longer cut a long command short.
- When the server watch can't log in, it says you need an SSH key that works without a password.

## Known issues

- **Watching a server needs an SSH key** that works without a password prompt, and the setup commands need `python3` on the server (Linux and macOS servers; not Windows servers). You have to connect once by hand so your PC knows the server.
- **LM Studio** shows whether it's running, but its work isn't shown on the notch yet. Ollama and llama.cpp are.
- A model that is only loading, or running on the processor alone, may show a little late or not at all.
- **Codex needs one more step.** After you press Connect, trust the new hooks in the Codex app (**Settings › Hooks**), then start a new chat.
- AI sessions that were already open when you pressed Connect don't show up. Start a new one.
- **Gemini CLI, Copilot CLI and Cursor** are less tested than Claude Code, Codex and Antigravity.
- **The desktop scene still uses some CPU while it's on screen**, and most of the memory goes to WebView2, the engine that draws Glowtune's windows.
- The installer isn't code-signed yet, so Windows SmartScreen shows a warning. Choose *More info › Run anyway*, or get Glowtune from the Microsoft Store.

## Found a bug?

Please tell us what happened and what you were playing. A screenshot helps.

- In Glowtune: **Settings › Feedback**
- Ask on [our Discord](https://discord.gg/j6sxamF2ds)
- [Open an issue on GitHub](https://github.com/glowtune/glowtune/issues/new)
- Email **Preet.saini.0@outlook.com**
