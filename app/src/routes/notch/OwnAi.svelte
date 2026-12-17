<script lang="ts">
  // "Your own AI": a name, the one line its agent runs to show up on the
  // notch, and the local model servers on this PC (checked only while this is open).
  // Or a server: Glowtune watches one file there over your own SSH.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { TOOLS } from "./agents.svelte";
  import { AGY_SERVER_SETUP } from "./agyServer";
  import { CLAUDE_SERVER_SETUP } from "./claudeServer";
  import ServiceMark from "./ServiceMark.svelte";

  type LocalAi = { name: string; running: boolean; models: string[] };
  type Server = { host: string; on: boolean; state: string; error: string; lastAt: number };

  let name = $state("my-helper");
  let cmd = $state("");
  let copied = $state(false);
  let local = $state<LocalAi[]>([]);
  let where = $state<"pc" | "server">("pc");
  let server = $state<Server>({ host: "", on: false, state: "off", error: "", lastAt: 0 });
  let host = $state("");
  let hostError = $state("");
  let copiedWhat = $state("");
  let now = $state(Date.now());

  const clean = $derived(name.trim());
  // The program's folder is long: show its name only (the copy has it all).
  const shown = $derived(cmd.replace(/^"[^"]*\\([^\\"]+)"/, "$1"));
  const valid = $derived(/^[\p{L}\p{N} _.-]{1,32}$/u.test(clean) && !(clean.toLowerCase() in TOOLS));

  $effect(() => {
    const n = clean;
    if (!valid) {
      cmd = "";
      return;
    }
    invoke<string>("agent_own_command", { name: n })
      .then((c) => (cmd = c))
      .catch(() => {});
  });

  // The line your agent on the server adds (single quotes: the name has none).
  const example = $derived(
    `echo '{"agent":"${clean}","event":"working","what":"Reading data.csv"}' >> ~/.glowtune/events.jsonl`,
  );
  const ago = $derived(server.lastAt ? Math.max(0, Math.round((now - server.lastAt) / 1000)) : -1);

  onMount(() => {
    invoke<Server>("agent_server_status")
      .then((v) => {
        server = v;
        host = v.host;
        if (v.on) where = "server";
      })
      .catch(() => {});
    const un = listen<Server>("agent-server", (e) => (server = e.payload));
    const tick = setInterval(() => (now = Date.now()), 1000);
    return () => {
      un.then((f) => f());
      clearInterval(tick);
    };
  });

  async function watchServer(on: boolean) {
    hostError = "";
    try {
      server = await invoke<Server>("agent_server_set", { host, on });
    } catch (e) {
      hostError = String(e);
    }
  }

  async function copyLine(text: string, what: string) {
    await invoke("copy_text", { text }).catch(() => {});
    copiedWhat = what;
    setTimeout(() => (copiedWhat = ""), 1500);
  }

  onMount(() => {
    const check = () =>
      invoke<LocalAi[]>("local_ai_status")
        .then((v) => (local = v))
        .catch(() => {});
    check();
    const id = setInterval(check, 5000);
    return () => clearInterval(id);
  });

  let copyTimer: ReturnType<typeof setTimeout> | undefined;
  async function copy() {
    if (!cmd) return;
    await invoke("copy_text", { text: cmd }).catch(() => {});
    copied = true;
    clearTimeout(copyTimer);
    copyTimer = setTimeout(() => (copied = false), 1500);
  }
</script>

<div class="own">
  <div class="ah">
    <ServiceMark agent={clean || "?"} color="#d9a7ff" /><b>Your own AI</b>
    <div class="seg" role="group" aria-label="Where it runs">
      <button aria-pressed={where === "pc"} onclick={() => (where = "pc")}>On this PC</button>
      <button aria-pressed={where === "server"} onclick={() => (where = "server")}>On a server</button>
    </div>
  </div>
  <div class="pair" class:two={where === "server"}>
  <label class="field">
    Its name on the notch
    <input bind:value={name} maxlength="32" spellcheck="false" aria-invalid={!valid} />
  </label>
  {#if where === "server"}
    <label class="field">
      Server, as you reach it with ssh
      <div class="cmdrow">
        <input bind:value={host} placeholder="ubuntu@my-vps" spellcheck="false" aria-invalid={!!hostError} />
        {#if server.on}
          <button class="copy" onclick={() => watchServer(false)}>Stop</button>
        {:else}
          <button class="copy go" disabled={!host.trim()} onclick={() => watchServer(true)}>Watch</button>
        {/if}
      </div>
    </label>
  {/if}
  </div>
  {#if where === "server"}
    {#if hostError}<span class="bad">{hostError}</span>{/if}
    <div class="field">
      {#if valid}
        Your own agent adds a line like this (end with "event":"done")
        <div class="cmdrow">
          <span class="cmd" title={example}>{example}</span>
          <button class="copy" onclick={() => copyLine(example, "ex")}>{copiedWhat === "ex" ? "Copied" : "Copy"}</button>
        </div>
        <small
          >Set up the server (needs python3):
          <button class="link" title="Run it once on the server, then start a new claude session there. Allow and Deny then show on the notch." onclick={() => copyLine(CLAUDE_SERVER_SETUP, "cc")}
            >{copiedWhat === "cc" ? "Copied" : "Claude Code"}</button
          >
          ·
          <button class="link" title="Run it once on the server, then start a new Antigravity conversation there. Allow and Deny show on the notch if you turned that on in Settings." onclick={() => copyLine(AGY_SERVER_SETUP, "agy")}
            >{copiedWhat === "agy" ? "Copied" : "Antigravity"}</button
          ></small
        >
      {:else}
        <span class="bad">Letters, numbers, spaces, - _ or . (up to 32), and not the name of a tool above.</span>
      {/if}
    </div>
    <div class="found">
      {#if server.on && server.state === "watching"}
        <span><i></i>Watching over SSH{#if ago >= 0}&nbsp;· last news {ago < 60 ? `${ago} s` : `${Math.round(ago / 60)} min`} ago{/if}</span>
      {:else if server.on && server.state === "connecting"}
        <span><i class="wait"></i>Connecting{#if server.error} · {server.error}{/if}</span>
      {:else if server.state === "error"}
        <span class="bad">{server.error}</span>
      {:else}
        <span>Needs an SSH key already set up for this server: it can't type a password. Check that <b>ssh {host.trim() || "user@server"}</b> logs in without asking for one.</span>
      {/if}
    </div>
  {:else}
  <div class="field">
    {#if valid}
      Have your agent run this when it starts, works and finishes
      <div class="cmdrow">
        <span class="cmd" title={cmd}>{shown}</span>
        <button class="copy" onclick={copy}>{copied ? "Copied" : "Copy"}</button>
      </div>
      <small>--event start, working (with --what), ask, done or end</small>
    {:else}
      <span class="bad">Letters, numbers, spaces, - _ or . (up to 32), and not the name of a tool above.</span>
    {/if}
  </div>
  {#if local.length}
    <div class="found">
      {#each local as l (l.name)}
        <span title={l.models.join(", ")}>
          <i class:off={!l.running}></i>{#if l.running}<b>{l.name}</b> running{#if l.models.length}, {l.models.length} model{l.models.length === 1 ? "" : "s"} loaded{/if}{:else}{l.name} not running{/if}
        </span>
      {/each}
    </div>
    <small>While a model writes a reply, it shows on the notch by itself.</small>
  {/if}
  {/if}
</div>

<style>
  .own {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    /* The notch is only so tall: what doesn't fit scrolls inside it. */
    max-height: 200px;
    overflow-y: auto;
    overflow-x: hidden;
    scrollbar-width: thin;
  }
  .ah {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13.5px;
  }
  .field {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    font-size: 12px;
    color: var(--mute);
  }
  input {
    font: inherit;
    font-size: 13px;
    color: var(--ink);
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 8px;
    padding: 5px 9px;
    outline: none;
  }
  input:focus-visible {
    border-color: rgba(255, 255, 255, 0.4);
  }
  input[aria-invalid="true"] {
    border-color: color-mix(in oklab, var(--warn) 60%, transparent);
  }
  .cmdrow {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .cmd {
    flex: 1;
    min-width: 0;
    padding: 6px 10px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.07);
    color: var(--ink);
    font:
      12px/1.35 "Cascadia Code",
      Consolas,
      monospace;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pair {
    display: grid;
    gap: 10px;
  }
  .pair.two {
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
  }
  .seg {
    margin-left: auto;
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.06);
  }
  .seg button {
    padding: 3px 10px;
    border-radius: 99px;
    font-size: 11.5px;
    color: var(--mute);
  }
  .seg button[aria-pressed="true"] {
    background: rgba(255, 255, 255, 0.12);
    color: var(--ink);
  }
  .cmdrow input {
    flex: 1;
    min-width: 0;
  }
  .copy.go:not(:disabled) {
    background: rgba(255, 255, 255, 0.85);
    color: #111;
  }
  .copy:disabled {
    opacity: 0.4;
  }
  .link {
    padding: 0;
    font-size: inherit;
    color: var(--ink);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .copy {
    border-radius: 99px;
    padding: 5px 12px;
    background: rgba(255, 255, 255, 0.1);
    font-size: 12px;
    flex: none;
  }
  small {
    font-size: 11px;
  }
  .bad {
    color: #ffd9a0;
  }
  .found {
    display: flex;
    gap: 14px;
    font-size: 12px;
    color: var(--mute);
    flex-wrap: wrap;
  }
  .found b {
    color: var(--ink);
    font-weight: 600;
  }
  .found i {
    display: inline-block;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ok);
    margin-right: 5px;
    vertical-align: 1px;
  }
  .found i.wait {
    background: var(--warn);
  }
  .found i.off {
    background: rgba(255, 255, 255, 0.25);
  }
</style>
