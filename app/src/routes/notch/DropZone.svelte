<script lang="ts">
  // Drop on Glow: drag a file up to the notch and it opens wide; Glow hangs
  // under it and pulls the file in like a little black hole. Let go and Glow
  // swallows it, then the notch asks what to do with it and an AI already on
  // this PC answers right here. While this runs, it draws the notch itself
  // (the page hides its own).
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onFileDrag } from "$lib/fileDrop";
  import { Drop, setDropPalette, type ChipFile, type DropShape, type Look } from "$lib/glow/blackhole";
  import { planner } from "./planner.svelte";

  type Rect = { x: number; y: number; w: number; h: number };
  let {
    notchEl,
    restR,
    blocked,
    palette,
    onactive,
    onrect,
  }: {
    notchEl: HTMLElement | undefined;
    restR: number;
    /** An alert or a question is showing: drops wait. */
    blocked: boolean;
    palette: string[];
    onactive: (on: boolean) => void;
    onrect: (r: Rect | null) => void;
  } = $props();

  type Kind = "pdf" | "doc" | "txt" | "img" | "code" | "zip" | "folder" | "other";
  type File = { name: string; path: string; size: number; folder: boolean; kind: Kind };
  type Answerer = { id: string; name: string; goes: string; text_only: boolean };

  const KINDS: Record<Kind, { col: string; acts: string[] }> = {
    pdf: { col: "#e5484d", acts: ["Summarize", "Explain it simply", "Make a to-do list", "Quiz me"] },
    doc: { col: "#3e7bfa", acts: ["Summarize", "Explain it simply", "Make a to-do list", "Quiz me"] },
    txt: { col: "#6b6f80", acts: ["Summarize", "Explain it simply", "Make a to-do list"] },
    img: { col: "#2f9e7a", acts: ["Describe it", "Pull out the text"] },
    code: { col: "#c06b2c", acts: ["Explain this code", "Find bugs"] },
    zip: { col: "#a37a1d", acts: [] },
    folder: { col: "#a37a1d", acts: ["What's inside?", "Summarize"] },
    other: { col: "#565a6b", acts: [] },
  };
  const PROMPTS: Record<string, string> = {
    Summarize: "Summarize it in a few short points.",
    "Explain it simply": "Explain it simply, as if to a friend.",
    "Make a to-do list": "Make a to-do list from it.",
    "Quiz me": "Quiz me on it: three short questions, with the answers at the end.",
    "Describe it": "Describe what this image shows.",
    "Pull out the text": "Pull out all the text in this image.",
    "Explain this code": "Explain what this code does.",
    "Find bugs": "Find bugs or risky spots in this code.",
    "What's inside?": "Say what's inside it, briefly.",
    "Summarize all": "Summarize them together in a few short points.",
    "Compare them": "Compare them: what's the same and what differs.",
  };
  const COLORS: Record<string, string> = { claude: "#e8a07a", codex: "#a9b8ff", antigravity: "#7fe0c1", local: "#cfc9dc" };

  const ext = (n: string) => (n.includes(".") ? n.split(".").pop()!.toLowerCase() : "");
  function kindOf(name: string, folder: boolean): Kind {
    if (folder) return "folder";
    const e = ext(name);
    if (e === "pdf") return "pdf";
    if (/^(docx?|odt|rtf|pptx?|xlsx?)$/.test(e)) return "doc";
    if (/^(png|jpe?g|webp|gif|bmp|heic)$/.test(e)) return "img";
    if (/^(rs|py|js|ts|svelte|jsx|tsx|c|h|cpp|hpp|cs|java|go|kt|swift|rb|php|html|css|sh|ps1|lua|sql)$/.test(e)) return "code";
    if (/^(zip|7z|rar|tar|gz)$/.test(e)) return "zip";
    if (/^(txt|md|csv|json|log|ini|toml|ya?ml|xml|srt)$/.test(e)) return "txt";
    return "other";
  }
  const tagOf = (f: { name: string; folder: boolean }) => (f.folder ? "DIR" : (ext(f.name) || "FILE").toUpperCase().slice(0, 4));
  const chip = (f: File): ChipFile => ({ name: f.name, tag: tagOf(f), col: KINDS[f.kind].col });
  const sizeOf = (b: number) => (b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1e3))} KB`);

  let cv: HTMLCanvasElement | undefined = $state();
  let drop: Drop | undefined;
  let mode = $state<"off" | "rest" | "catch" | "swallow" | "box">("off");
  let files = $state<File[]>([]);
  let shape = $state<DropShape | null>(null);
  let answerers = $state<Answerer[] | null>(null);
  let who = $state(localStorage.getItem("glowtune.dropWho") ?? "claude");
  let question = $state("");
  let answer = $state<{ id: number; text: string; done: boolean; error: string | null; by: string; who: string; prompt: string } | null>(null);
  let note = $state("");
  let raf = 0;
  let askId = 0;

  const one = $derived(files.length === 1 ? files[0] : null);
  const kind = $derived(one ? one.kind : null);
  const acts = $derived(files.length > 1 ? ["Summarize all", "Compare them"] : kind ? KINDS[kind].acts : []);
  const cant = $derived(kind === "other" || kind === "zip");
  const chosen = $derived(answerers?.find((a) => a.id === who) ?? answerers?.[0] ?? null);
  const localOnlyText = $derived(chosen?.text_only && files.some((f) => f.kind !== "txt" && f.kind !== "code"));
  const todos = $derived(
    answer?.done && !answer.error
      ? answer.text
          .split("\n")
          .map((l) => l.match(/^\s*(?:[-*•]|\d+[.)])\s+(.+)/)?.[1]?.trim())
          .filter((l): l is string => Boolean(l))
          .slice(0, 12)
      : [],
  );
  let added = $state(false);

  $effect(() => {
    setDropPalette(palette[0], palette[1] ?? palette[0], palette[2] ?? palette[1] ?? palette[0]);
  });

  /** The notch as it is now, and where Glow sits in it. */
  function restLook(): Look {
    const W = innerWidth;
    const b = notchEl?.getBoundingClientRect();
    const g = notchEl?.querySelector(".glowc")?.getBoundingClientRect();
    if (!b || !b.width) return { w: 200, h: 34, r: 17, y: 0, gx: W / 2 - 78, gy: 17, R: restR };
    const r = parseFloat(getComputedStyle(notchEl!).borderBottomLeftRadius) || 17;
    return {
      w: b.width,
      h: b.height,
      r,
      y: Math.max(0, b.top),
      gx: g && g.width ? g.left + g.width / 2 : b.left + 22,
      gy: g && g.height ? g.top + g.height * 0.55 : b.top + b.height / 2,
      R: restR,
    };
  }

  let drawn = false;
  function loop(now: number) {
    raf = 0;
    if (!drop) return;
    let going = false;
    try {
      going = drop.frame(now);
    } catch (e) {
      note2("draw failed");
      console.error(e);
    }
    if (!drawn && going) {
      drawn = true;
      note2("drawing");
    }
    shape = drop.shape();
    mode = drop.mode;
    sendShape();
    if (going) raf = requestAnimationFrame(loop);
  }
  function run() {
    if (!raf) raf = requestAnimationFrame(loop);
  }

  let lastRect = "";
  function sendShape() {
    const s = shape;
    if (!s) return;
    const cx = innerWidth / 2;
    const h = Math.max(s.h, s.gy + s.R * 1.6);
    const r = { x: cx - s.w / 2 - 14, y: 0, w: s.w + 28, h };
    const key = [r.x, r.w, r.h].map(Math.round).join(",");
    if (key === lastRect) return;
    lastRect = key;
    onrect(r);
  }

  async function filesOf(paths: string[]): Promise<File[]> {
    const got = await invoke<{ name: string; path: string; size: number; folder: boolean }[]>("drop_files", { paths }).catch(() => []);
    return got.map((f) => ({ ...f, kind: kindOf(f.name, f.folder) }));
  }
  function guess(paths: string[]): File[] {
    return paths.slice(0, 6).map((p) => {
      const name = p.split(/[\\/]/).pop() || p;
      return { name, path: p, size: 0, folder: !name.includes("."), kind: kindOf(name, !name.includes(".")) };
    });
  }

  function start() {
    if (mode === "off") {
      onactive(true);
      lastRect = "";
      mode = "rest";
    }
  }

  const note2 = (what: string) => invoke("drop_note", { what }).catch(() => {});

  async function onDrag(p: { type: string; paths?: string[]; count?: number; position?: { x: number; y: number } }) {
    if (!drop) return;
    const dpr = devicePixelRatio || 1;
    const at = p.position ? ([p.position.x / dpr, p.position.y / dpr] as const) : null;
    if (p.type === "enter") {
      // Busy with a box or an alert: let the drag pass.
      if (blocked || (mode !== "off" && mode !== "rest" && mode !== "catch")) {
        note2(blocked ? "enter skipped: notch busy" : `enter skipped: ${mode}`);
        return;
      }
      const paths = p.paths ?? [];
      if (!paths.length && !p.count) {
        note2("enter skipped: no files");
        return;
      }
      note2("enter: catching");
      // The browser hands over names only at the drop; until then, stand-ins.
      files = paths.length
        ? guess(paths)
        : Array.from({ length: Math.min(p.count ?? 1, 6) }, () => ({ name: "File", path: "", size: 0, folder: false, kind: kindOf("x.bin", false) }));
      start();
      drop.begin(restLook(), files.map(chip));
      if (at) drop.over(at[0], at[1]);
      run();
      if (paths.length)
        filesOf(paths).then((f) => {
          if (f.length && (mode === "catch" || mode === "rest")) files = f;
        });
    } else if (p.type === "over" && at && mode === "catch") {
      drop.over(at[0], at[1]);
    } else if (p.type === "leave" && mode === "catch") {
      drop.leave();
    } else if (p.type === "drop" && mode === "box" && p.paths?.length) {
      addFiles(await filesOf(p.paths));
    } else if (p.type === "drop" && at && mode === "catch") {
      const f = await filesOf(p.paths ?? []);
      if (f.length) files = f;
      answer = null;
      question = "";
      added = false;
      note = "";
      drop.drop(at[0], at[1], files.map(chip));
      run();
    }
  }

  // Files dropped on Glow on the desktop: they fly up into the notch.
  async function dropInto(paths: string[]) {
    if (!drop || blocked) return;
    const f = await filesOf(paths);
    if (!f.length) return;
    if (mode === "box") {
      addFiles(f);
      return;
    }
    if (answer && !answer.done) invoke("drop_ask_stop", { id: answer.id }).catch(() => {});
    files = f;
    answer = null;
    question = "";
    added = false;
    note = "";
    start();
    drop.begin(restLook(), files.map(chip));
    drop.drop(innerWidth / 2, 320, files.map(chip));
    run();
  }

  // Another file while the box is open: it joins the ones already there,
  // and the box goes back to asking (the old answer was about fewer files).
  function addFiles(more: File[]) {
    const have = new Set(files.map((x) => x.path));
    const fresh = more.filter((x) => !have.has(x.path));
    if (!fresh.length) {
      note = "Already added";
      setTimeout(() => (note = ""), 1500);
      return;
    }
    if (answer && !answer.done) invoke("drop_ask_stop", { id: answer.id }).catch(() => {});
    files = [...files, ...fresh].slice(0, 12);
    answer = null;
    added = false;
    drop?.pose("happy");
    note = fresh.length > 1 ? `Added ${fresh.length} files` : "Added 1 file";
    setTimeout(() => (note = ""), 1500);
    run();
  }

  function close() {
    if (answer && !answer.done) invoke("drop_ask_stop", { id: answer.id }).catch(() => {});
    drop?.close();
    run();
  }

  async function ask(label: string, custom = false) {
    const a = chosen;
    if (!a || !files.length) return;
    const prompt = custom ? label : (PROMPTS[label] ?? label);
    const id = ++askId;
    answer = { id, text: "", done: false, error: null, by: a.name, who: a.id, prompt };
    added = false;
    drop?.pose("think");
    run();
    try {
      await invoke("drop_ask", { id, who: a.id, prompt, paths: files.map((f) => f.path) });
    } catch (e) {
      if (answer?.id === id) answer = { ...answer, done: true, error: String(e) };
      drop?.pose("confused");
      run();
    }
  }
  // Carry on in the tool's own terminal: a new chat that starts with the files,
  // the question and this answer.
  async function carryOn() {
    if (!answer) return;
    try {
      await invoke("drop_continue", { who: answer.who, prompt: answer.prompt, paths: files.map((f) => f.path), answer: answer.text });
      // The terminal is open: the box folds back into the notch, out of its way.
      close();
    } catch (e) {
      note = String(e);
    }
    setTimeout(() => (note = ""), 3000);
  }
  function pick(id: string) {
    who = id;
    localStorage.setItem("glowtune.dropWho", id);
  }
  function stop() {
    if (answer && !answer.done) invoke("drop_ask_stop", { id: answer.id }).catch(() => {});
  }
  function back() {
    stop();
    answer = null;
    drop?.pose("idle");
    run();
  }
  async function addTodos() {
    for (const t of todos) await planner.addTodo(t).catch(() => {});
    added = true;
    drop?.pose("happy");
    run();
  }
  async function copyAnswer() {
    if (!answer) return;
    await invoke("copy_text", { text: answer.text }).catch(() => {});
    note = "Copied";
    setTimeout(() => (note = ""), 1500);
  }
  function reveal() {
    if (one) invoke("drop_reveal", { path: one.path }).catch(() => {});
  }
  async function copyPath() {
    if (!one) return;
    await invoke("copy_text", { text: one.path }).catch(() => {});
    note = "Path copied";
    setTimeout(() => (note = ""), 1500);
  }

  // The box is open: find who can answer.
  $effect(() => {
    if (mode !== "box" || answerers) return;
    invoke<Answerer[]>("drop_answerers")
      .then((a) => (answerers = a))
      .catch(() => (answerers = []));
  });
  $effect(() => {
    if (mode === "off") answerers = null;
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape" && mode === "box") {
      e.stopPropagation();
      close();
    }
  }

  onMount(() => {
    drop = new Drop(cv!, {
      box: () => {
        mode = "box";
        tick().then(sendShape);
      },
      rest: () => {
        mode = "off";
        shape = null;
        files = [];
        answer = null;
        onrect(null);
        onactive(false);
      },
    });
    drop.box = { w: 610, h: 222, r: 28, R: 15, gxOff: -305 + 56, gy: 54 };
    const offs = [
      // Our own drop handler's events (the browser's own one turns files away).
      onFileDrag((e) => onDrag(e)),
      listen<string[]>("drop-into", (e) => dropInto(e.payload)),
      listen<{ id: number; text: string; done: boolean; error: string | null }>("drop-answer", (e) => {
        const p = e.payload;
        if (!answer || p.id !== answer.id) return;
        answer = { ...answer, text: p.text || answer.text, done: p.done, error: p.error };
        if (p.done) {
          drop?.pose(p.error ? "confused" : "happy");
          run();
        }
      }),
    ];
    return () => {
      cancelAnimationFrame(raf);
      stop();
      offs.forEach((o) => o.then((f) => f()));
    };
  });

  const s = $derived(shape);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="drop" class:on={mode !== "off"} onkeydown={onKey}>
  {#if s}
    <div
      class="shape"
      class:glowing={s.mode === "catch" || s.mode === "swallow"}
      style:width="{s.w}px"
      style:height="{s.h}px"
      style:top="{s.y}px"
      style:border-radius="{s.y > 1 ? `${s.r}px` : `0 0 ${s.r}px ${s.r}px`}"
      style:--bh={s.bh}
      style:--ears={Math.max(0, 1 - s.y / 6)}
    ></div>
  {/if}
  <canvas bind:this={cv} aria-hidden="true"></canvas>
  {#if s}
    <div class="views" style:width="{s.w}px" style:height="{s.h}px">
      <div class="view v-catch" style:opacity={s.a.catch.toFixed(3)} aria-live="polite">
        <div>
          <h2>Drop it on Glow</h2>
          <p>Let go and choose what to do with {files.length > 1 ? "them" : "it"}</p>
        </div>
        {#if files.length}
          <div class="peekfile">
            <span class="page" style:--k={KINDS[files[0].kind].col}><b>{tagOf(files[0])}</b></span>
            <div>
              <strong>{files.length > 1 ? `${files.length} files` : files[0].name}</strong>
              <small>{files.length > 1 ? "Glow takes them all" : files[0].folder ? "Folder" : files[0].size ? sizeOf(files[0].size) : ""}</small>
            </div>
          </div>
        {/if}
      </div>
      {#if mode === "box"}
        <div class="view v-box" style:opacity={s.a.box.toFixed(3)}>
          <div></div>
          <div class="dmain">
            <div class="fchip">
              {#if files.length}<span class="page" style:--k={KINDS[files[0].kind].col}><b>{tagOf(files[0])}</b></span>{/if}
              <div>
                <strong>{files.length > 1 ? `${files.length} files` : (one?.name ?? "")}</strong>
                <small>{files.length > 1 ? files.map((f) => f.name).join(", ") : one?.folder ? "Folder" : one ? sizeOf(one.size) : ""}</small>
              </div>
              <button class="x" onclick={close} aria-label="Close" title="Close (Esc)">×</button>
            </div>
            {#if !answer}
              {#if cant && one}
                <p class="cant">Glow can't read inside a .{ext(one.name)} file, but you can still ask about it.</p>
              {/if}
              <div class="qacts">
                {#each acts as a (a)}<button onclick={() => ask(a)} disabled={!chosen || localOnlyText}>{a}</button>{/each}
                {#if cant && one}
                  <button onclick={reveal}>Show in folder</button>
                  <button onclick={copyPath}>{note === "Path copied" ? "Copied" : "Copy path"}</button>
                {/if}
              </div>
              <form
                class="ask"
                onsubmit={(e) => {
                  e.preventDefault();
                  const v = question.trim();
                  if (v) ask(v, true);
                }}
              >
                <input bind:value={question} placeholder="Ask anything about {files.length > 1 ? 'them' : 'it'}" autocomplete="off" maxlength="2000" />
                <button disabled={!chosen || !question.trim() || localOnlyText}>Ask</button>
              </form>
              {#if answerers === null}
                <p class="who-note">Looking for an AI on this PC…</p>
              {:else if !answerers.length}
                <p class="who-note">No AI found on this PC. Install Claude Code, Codex or Antigravity, or run a model in Ollama, llama.cpp or LM Studio.</p>
              {:else}
                <div class="who" role="group" aria-label="Answer with">
                  Answer with
                  {#each answerers as a (a.id)}
                    <button aria-pressed={chosen?.id === a.id} onclick={() => pick(a.id)} title={a.goes}><i style:--m={COLORS[a.id]}></i>{a.name}</button>
                  {/each}
                </div>
                <p class="who-note">{localOnlyText ? "A model on this PC reads text and code files only." : chosen?.goes}</p>
              {/if}
            {:else}
              <p class="atext" aria-live="polite">
                {#if answer.error}<span class="rd">{answer.error}</span>
                {:else if !answer.text}<span class="rd">{answer.by} is reading {files.length > 1 ? `${files.length} files` : one?.name}…</span>
                {:else}{answer.text}{/if}
              </p>
              <div class="aacts">
                {#if !answer.done}
                  <button onclick={stop}>Stop</button>
                {:else}
                  <button onclick={back}>Ask something else</button>
                  {#if answer.text && !answer.error}<button onclick={copyAnswer}>{note === "Copied" ? "Copied" : "Copy"}</button>{/if}
                  {#if answer.text && !answer.error && answer.who !== "local"}<button onclick={carryOn} title="Opens a new chat in a terminal with the files, your question and this answer">{note === "Opened" ? "Opened" : note ? note : `Continue in ${answer.by}`}</button>{/if}
                  {#if todos.length}<button onclick={addTodos} disabled={added}>{added ? `Added ${todos.length} to your to-do` : `Add ${todos.length} to to-do`}</button>{/if}
                {/if}
              </div>
            {/if}
          </div>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .drop {
    position: absolute;
    inset: 0;
    pointer-events: none;
    display: none;
    z-index: 30;
  }
  .drop.on {
    display: block;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .shape {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    background: var(--black);
    box-shadow:
      0 10px 30px rgba(0, 0, 0, 0.45),
      inset 0 -1px 0 rgba(255, 255, 255, 0.07);
  }
  .shape.glowing {
    box-shadow:
      0 0 0 1.5px color-mix(in oklab, var(--c3) calc(30% + 50% * var(--bh)), transparent),
      0 14px calc(30px + 40px * var(--bh)) color-mix(in oklab, var(--c1) calc(25% + 35% * var(--bh)), transparent);
  }
  .shape::before,
  .shape::after {
    content: "";
    position: absolute;
    top: 0;
    width: 14px;
    height: 14px;
    opacity: var(--ears);
    background: radial-gradient(circle at 0 100%, transparent 13.5px, var(--black) 14px);
  }
  .shape::before {
    left: -14px;
  }
  .shape::after {
    right: -14px;
    transform: scaleX(-1);
  }
  .views {
    position: absolute;
    top: 0;
    left: 50%;
    transform: translateX(-50%);
  }
  .view {
    position: absolute;
    inset: 0;
    opacity: 0;
  }
  .v-catch {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 26px 6px;
  }
  .v-catch h2 {
    margin: 0;
    font: 600 17px/1.2 "Segoe UI Variable Display", "Segoe UI", sans-serif;
  }
  .v-catch p {
    margin: 4px 0 0;
    font-size: 12.5px;
    color: var(--mute);
    max-width: 17ch;
  }
  .peekfile {
    display: flex;
    gap: 10px;
    align-items: center;
    max-width: 178px;
  }
  .peekfile div,
  .fchip > div {
    min-width: 0;
  }
  .peekfile strong,
  .fchip strong {
    display: block;
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .peekfile small,
  .fchip small {
    display: block;
    font-size: 11.5px;
    color: var(--mute);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .page {
    flex: none;
    display: inline-block;
    position: relative;
    width: 30px;
    height: 38px;
    border-radius: 3px 9px 3px 3px;
    background: #f4f2f7;
    box-shadow: 0 3px 10px rgba(0, 0, 0, 0.35);
  }
  .page b {
    position: absolute;
    left: -5px;
    bottom: 6px;
    padding: 0 4px;
    border-radius: 3px;
    font: 800 8.5px/1.3 "Segoe UI", sans-serif;
    color: #fff;
    background: var(--k);
  }
  .v-box {
    display: grid;
    grid-template-columns: 72px minmax(0, 1fr);
    gap: 16px;
    padding: 16px 20px 12px;
    pointer-events: auto;
  }
  .dmain {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .fchip {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 6px 6px 10px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.06);
  }
  .fchip .page {
    width: 26px;
    height: 33px;
  }
  .fchip > div {
    flex: 1;
  }
  .fchip .x {
    font-size: 18px;
    line-height: 1;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    flex: none;
    color: var(--mute);
  }
  .fchip .x:hover {
    background: rgba(255, 255, 255, 0.1);
    color: var(--ink);
  }
  .qacts {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .qacts button {
    border: 1px solid rgba(255, 255, 255, 0.14) !important;
    background: rgba(255, 255, 255, 0.04) !important;
    border-radius: 99px;
    padding: 4px 12px !important;
    font-size: 12.5px;
  }
  .qacts button:hover:not(:disabled) {
    border-color: rgba(255, 255, 255, 0.3) !important;
  }
  button:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .cant {
    margin: 0;
    font-size: 12.5px;
    color: var(--mute);
  }
  form.ask {
    display: flex;
    gap: 6px;
    margin: 0;
  }
  form.ask input {
    flex: 1;
    min-width: 0;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(255, 255, 255, 0.04);
    border-radius: 10px;
    padding: 5px 11px;
    color: var(--ink);
    font: inherit;
    font-size: 13px;
    outline: none;
  }
  form.ask input:focus-visible {
    border-color: color-mix(in oklab, var(--c3) 60%, white);
  }
  form.ask button {
    border-radius: 10px;
    padding: 0 14px !important;
    background: rgba(255, 255, 255, 0.92) !important;
    color: #0b0a10 !important;
    font-weight: 600;
    font-size: 12.5px;
  }
  .who {
    display: flex;
    gap: 4px;
    align-items: center;
    font-size: 11.5px;
    color: var(--mute);
  }
  .who button {
    color: var(--mute) !important;
    border-radius: 99px;
    padding: 2px 9px 2px 6px !important;
    font-size: 11.5px;
    display: inline-flex;
    gap: 5px;
    align-items: center;
  }
  .who button[aria-pressed="true"] {
    background: rgba(255, 255, 255, 0.1) !important;
    color: var(--ink) !important;
  }
  .who i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--m);
  }
  .who-note {
    margin: -4px 0 0;
    font-size: 11px;
    color: var(--mute);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .atext {
    font-size: 13px;
    line-height: 1.5;
    white-space: pre-wrap;
    height: 104px;
    overflow: auto;
    padding: 8px 11px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.045);
    margin: 0;
    user-select: text;
  }
  .atext .rd {
    color: var(--mute);
  }
  .aacts {
    display: flex;
    gap: 6px;
  }
  .aacts button {
    border-radius: 99px;
    padding: 4px 12px !important;
    background: rgba(255, 255, 255, 0.1) !important;
    font-size: 12.5px;
  }
  @media (prefers-reduced-motion: reduce) {
    .shape {
      transition: none;
    }
  }
</style>
