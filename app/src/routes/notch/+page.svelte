<script lang="ts">
  // The notch: a black shape at the top centre of the main screen. Resting it
  // shows the cover and beat bars, peeks with the song name for 3 s when the
  // song changes, and opens into a small player while the cursor rests on it.
  // Rust (notch.rs) owns the window: it tells us when the cursor is on the
  // shape ("notch-hover") and when to step aside ("notch-state"); we tell it
  // where the shape is (notch_rect) so only the shape takes the mouse.
  import { onMount, tick, untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { np, formatTime } from "$lib/nowPlaying.svelte";
  import { Volume } from "$lib/volume.svelte";
  import { setPalette } from "$lib/glow/engine";
  import { GlowLoop, GlowView } from "$lib/glow/view";
  import QuickMenu from "./QuickMenu.svelte";
  import TodoPane from "./TodoPane.svelte";
  import RemindersPane from "./RemindersPane.svelte";
  import FocusPane from "./FocusPane.svelte";
  import AgentsPane from "./AgentsPane.svelte";
  import DropZone from "./DropZone.svelte";
  import FilesPane from "./FilesPane.svelte";
  import { shelf } from "./shelf.svelte";
  import { ask } from "./ask.svelte";
  import Slider from "./Slider.svelte";
  import { agents, VERB, colorOf, toolName, type Session } from "./agents.svelte";
  import { planner, timeOf, chime, ding, timeUp, hush, type FocusForm, type Todo } from "./planner.svelte";
  import Badge from "./Badge.svelte";
  import { draft } from "./draft.svelte";
  import { lookFor } from "./focusDraft.svelte";
  import { BREAK_LOOK, MIN, colorFor, left, remain, share, span } from "./look";
  import type { GlowState } from "$lib/glow/engine";

  type View = { hidden: boolean; away: string | null; small: boolean; shape: string; buddy?: string; openOn?: string; finish?: string; sound?: string };

  let view = $state<View>({ hidden: false, away: null, small: false, shape: "notch", buddy: "glow" });
  // Glow, a vinyl record with a face, or just the cover (Settings → Player).
  const buddy = $derived(view.buddy === "vinyl" || view.buddy === "none" ? view.buddy : "glow");
  let hovering = $state(false);
  let open = $state(false);
  let peek = $state(false);
  let now = $state(Date.now());
  let notchEl: HTMLDivElement | undefined = $state();
  let wakeEl: HTMLDivElement | undefined = $state();
  let cvRest: HTMLCanvasElement | undefined = $state();
  let ringEl: HTMLElement | undefined = $state();
  let cvTab: HTMLCanvasElement | undefined = $state();
  let menu = $state<{ x: number; y: number; flip: boolean } | null>(null);
  let menuEl: HTMLDivElement | undefined = $state();
  let cvAlert: HTMLCanvasElement | undefined = $state();
  let cvFocus: HTMLCanvasElement | undefined = $state();
  type Tab = "music" | "todo" | "rem" | "focus" | "agents" | "files";
  let tabName = $state<Tab>("music");
  /** A text box has the keyboard: stay open. */
  let typing = $state(false);
  // A file being dropped on Glow: DropZone draws the notch meanwhile.
  let dropping = $state(false);
  /** Glow is out on the desktop: the notch keeps a small dot. */
  let deskOut = $state(false);
  /** Something is held over the open notch. */
  let over = $state(false);
  /** What was just dropped (its cards pop in). */
  let fresh = $state<string[]>([]);
  let freshTimer: ReturnType<typeof setTimeout> | undefined;
  let dropRect = $state<{ x: number; y: number; w: number; h: number } | null>(null);

  const track = $derived(np.track);
  const palette = $derived(np.palette);
  const duration = $derived(track?.durationMs ?? null);
  const position = $derived(np.positionAt(now));
  const progress = $derived(duration ? Math.min(1, position / duration) : 0);
  // The song position being dragged (0..1), shown in the time label meanwhile.
  let scrub = $state<number | null>(null);
  // The playing app's volume (null = Windows doesn't let us read it: no control).
  const vol = new Volume();
  let lastLevel = 0.6;
  $effect(() => {
    if (vol.level) lastLevel = vol.level;
  });
  // Read it when the notch opens and when the song (or its app) changes.
  $effect(() => {
    if (open && track) {
      void track.title;
      void track.source;
      untrack(() => vol.read());
    }
  });
  // A hotkey changed the volume: the closed notch shows it for a moment.
  let volNote = $state<number | null>(null);
  let volTimer: ReturnType<typeof setTimeout> | undefined;
  // Kept while the view fades out.
  let lastNote = $state(0);
  $effect(() => {
    if (volNote !== null) lastNote = volNote;
  });
  const away = $derived(view.away !== null);
  const island = $derived(view.shape === "island");
  const alert = $derived(planner.alert);
  // An AI agent's permission request (only while no reminder is showing).
  const card = $derived(alert ? null : agents.card);
  const alerting = $derived(Boolean(alert) || Boolean(card));
  /** The reminder (or focus) that's up: its icon and color. */
  const rung = $derived(!alert ? null : alert.kind === "focus" ? planner.last : (planner.data.reminders.find((r) => r.id === alert.id) ?? {}));
  const focus = $derived(planner.data.focus);
  /** A countdown and a focus stretch share one place: whichever ends first. */
  const count = $derived.by(() => {
    const c = planner.counting;
    return c && focus && focus.endsMs <= c.atMs ? null : c;
  });
  const showOpen = $derived(open && !alerting);
  const volOn = $derived(volNote !== null && !open && !alerting);
  const working = $derived(agents.working);
  // While music plays, a focus timer and the agents at work sit in small
  // pills beside the notch, so the song keeps the middle. Each first shows
  // in the notch itself for a moment, then drops into its pill.
  const INTRO = 4000;
  /** Music is on (a short gap between songs doesn't count as off). */
  let music = $state(false);
  let intro = $state({ focus: false, agent: false });
  $effect(() => {
    const on = Boolean(track) && np.playing;
    const id = setTimeout(() => (music = on), on ? 0 : 1500);
    return () => clearTimeout(id);
  });
  /** `on` just began (not when the page has only just loaded): show it wide first. */
  function introduce(which: "focus" | "agent", on: boolean) {
    if (!on || !loaded) return;
    intro[which] = true;
    const id = setTimeout(() => (intro[which] = false), INTRO);
    return () => {
      clearTimeout(id);
      intro[which] = false;
    };
  }
  let loaded = false;
  // An agent just finished: "project done, your turn" in the closed notch for a while.
  let finished = $state<string | null>(null);
  const hasTimer = $derived(Boolean(focus) || Boolean(count));
  const hasWork = $derived(working.length > 0);
  $effect(() => introduce("focus", hasTimer));
  $effect(() => introduce("agent", hasWork));
  // A countdown makes room for the agents too: it can run for hours.
  const makeRoom = $derived(music || (Boolean(count) && (hasWork || Boolean(agents.waiting) || finished !== null)));
  const timerPill = $derived(hasTimer && makeRoom && !intro.focus && !open && !alerting);
  const agentPill = $derived(hasWork && music && !intro.agent && !open && !alerting);
  // The closed notch counts down while a focus stretch runs.
  const focusing = $derived(hasTimer && !timerPill && !open && !alerting && !peek);
  // ...or says what the agents are doing: one that needs you (in its own
  // terminal) first, then one that just finished, then those at work (taking
  // turns every 3 s when there are several).
  const resting = $derived(!focusing && !open && !alerting && !peek);
  const waiting = $derived(resting ? agents.waiting : null);
  let doneTimer: ReturnType<typeof setTimeout> | undefined;
  const doneNote = $derived(resting && !waiting ? finished : null);
  let turn = $state(0);
  const busy = $derived(resting && !waiting && doneNote === null && !agentPill && working.length ? working[turn % working.length] : null);
  // One dot per agent while more than one is around (or one needs you).
  const dots = $derived(
    (busy || waiting || doneNote !== null) && (agents.list.length > 1 || waiting) ? agents.list.slice(0, 6) : [],
  );
  const anyWorking = $derived(agents.list.some((s) => s.state === "working"));
  // Moons around Glow: one per agent (a finished one only while its note shows).
  const moons = $derived(
    buddy === "glow"
      ? agents.list
          .filter((s) => s.state !== "done" || finished !== null)
          .slice(0, 6)
          .map((s) => ({ color: colorOf(s), kind: s.state }))
      : [],
  );
  const stepLine = (s: Session) => {
    const st = s.steps[0];
    return st ? `${VERB[st.verb] ?? st.verb.toLowerCase()} ${st.what}`.trim() : "working";
  };
  // Open, the notch can be glass (Settings → Notch → When open). It grows in
  // black; Rust puts the glass under it meanwhile and says when it's there
  // ("notch-glass"), then the black melts away. Closing turns it black first.
  const finish = $derived(view.finish === "melt" || view.finish === "liquid" ? view.finish : "black");
  const glassy = $derived(finish !== "black" && (showOpen || alerting) && !dropping && !view.hidden && !away);
  /** Black until the notch has about its full size, ms. */
  const GROWS = 260;
  let clear = $state(false);
  /** Counts the openings, so a late "it's there" isn't taken for this one's. */
  let showing = $state(0);
  let grown = 0;
  let clearTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    clearTimeout(clearTimer);
    if (glassy) {
      untrack(() => showing++);
      grown = performance.now() + GROWS;
    }
    clear = false;
  });
  function onGlass(there: number | null) {
    if (there === null) clear = false;
    if (there !== showing || !glassy) return;
    clearTimeout(clearTimer);
    clearTimer = setTimeout(() => (clear = glassy), Math.max(0, grown - performance.now()));
  }
  /** Where the glass goes: never past the notch, which may still be growing or
   *  already be on its way to a smaller size. */
  function glassRect() {
    if (!glassy || !notchEl) return null;
    const b = notchEl.getBoundingClientRect();
    let { width: w, height: h } = b;
    for (const a of notchEl.getAnimations()) {
      const to = (a.effect as KeyframeEffect | null)?.getKeyframes().at(-1);
      if (to?.width) w = Math.min(w, parseFloat(String(to.width)));
      if (to?.height) h = Math.min(h, parseFloat(String(to.height)));
    }
    const r = parseFloat(getComputedStyle(notchEl).borderBottomLeftRadius) || 0;
    return { x: b.left + (b.width - w) / 2, y: Math.max(0, b.top), w, h, r, turn: showing };
  }
  // The question card: which question, and what's picked so far.
  let qi = $state(0);
  let picks = $state<(string | string[])[]>([]);
  const q = $derived(card?.questions[qi] ?? null);
  // Smaller over a maximized window, until it's hovered or peeking.
  const small = $derived(view.small && !open && !peek && !volOn && !alerting && !focusing && !busy && !waiting && doneNote === null);
  const openCount = $derived(planner.open.length);

  // The pills: how big, and how far their centres sit from the notch's.
  const wideRest = $derived(!volOn && (peek || Boolean(busy) || Boolean(waiting) || doneNote !== null));
  const pillSize = $derived(small ? 26 : 34);
  const pillOff = $derived((wideRest ? 390 : focusing || volOn ? 330 : small ? 120 : 200) / 2 + (small ? 21 : 27));
  // Drawn only while one is out, or on its way back in. They start under the
  // notch (`pillsOut` a moment later) so there is something to split off from.
  let pillsOn = $state(false);
  let pillsOut = $state(false);
  $effect(() => {
    const any = timerPill || agentPill;
    if (any) pillsOn = true;
    const id = any ? setTimeout(() => (pillsOut = true), 50) : setTimeout(() => (pillsOn = pillsOut = false), 800);
    return () => clearTimeout(id);
  });
  const timerX = $derived(timerPill && pillsOut ? -pillOff : 0);
  const agentX = $derived(agentPill && pillsOut ? pillOff : 0);
  /** How much of the focus stretch (or break) is left, 1 → 0. */
  const focusLeft = $derived(focus ? Math.min(1, Math.max(0, (focus.endsMs - now) / focus.totalMs)) : 0);
  /** The countdown or focus stretch the closed notch shows. */
  const timer = $derived.by(() => {
    if (count) return { look: count, name: count.text, part: share(count, now), time: left(remain(count, now)) };
    if (!focus) return null;
    const rest = focus.phase === "break";
    return { look: rest ? BREAK_LOOK : planner.last, name: rest ? "Break" : focus.task || "Focus", part: focusLeft, time: left(focus.endsMs - now) };
  });
  /** The tab to go back to after a pill opened its own (null: none did). */
  let ownTab: Tab | null = null;
  function openFrom(pill: Tab | null) {
    if (pill) {
      ownTab ??= tabName;
      tabName = pill;
    } else if (ownTab) {
      tabName = ownTab;
      ownTab = null;
    }
  }
  /** The pill at window x, if any: opening the notch from it shows its tab. */
  function pillAt(x: number): Tab | null {
    const d = x - innerWidth / 2;
    if (Math.abs(Math.abs(d) - pillOff) > pillSize / 2 + 4) return null;
    return d < 0 ? (timerPill ? (count ? "rem" : "focus") : null) : agentPill ? "agents" : null;
  }

  let openTimer: ReturnType<typeof setTimeout> | undefined;
  let closeTimer: ReturnType<typeof setTimeout> | undefined;
  let peekTimer: ReturnType<typeof setTimeout> | undefined;

  /** How long the cursor rests on the closed notch before it opens (ms). */
  const OPEN_PAUSE = 400;

  function hover(on: boolean) {
    hovering = on;
    clearTimeout(openTimer);
    clearTimeout(closeTimer);
    if (view.hidden) {
      // The wake strip: touching it brings the notch back.
      if (on) invoke("notch_hide", { hidden: false }).catch(() => {});
      return;
    }
    if (on) {
      // "Open on a click": resting on it does nothing (see onpointerdowncapture).
      if (view.openOn === "click") return;
      // Open on a pause: moving across it, or to click something behind it, doesn't.
      openTimer = setTimeout(async () => {
        // On a pill: its own tab. (The page gets no pointer events yet.)
        const at = timerPill || agentPill ? await invoke<[number, number] | null>("notch_cursor").catch(() => null) : null;
        if (hovering) {
          if (!open) openFrom(at && pillAt(at[0]));
          open = true;
          peek = false;
        }
      }, OPEN_PAUSE);
    } else {
      closeTimer = setTimeout(() => {
        // Typing or a menu open: stay until that's done.
        if (typing || menu || asking || filing) return;
        open = false;
      }, 380);
    }
  }

  /** Windows' file window is open, for a reminder's own picture. */
  let filing = $state(false);
  function onfile(on: boolean) {
    filing = on;
    // Back from it, the cursor may be far off: time to come back.
    clearTimeout(closeTimer);
    if (!on)
      closeTimer = setTimeout(() => {
        if (!hovering && !typing && !menu && !asking) open = false;
      }, 6000);
  }

  // A question about kept things keeps the notch open, so more can be fetched
  // and dropped in. (Done, Escape or an answer carried on elsewhere ends that.)
  const asking = $derived(ask.on && tabName === "files");
  let wasAsking = false;
  $effect(() => {
    if (wasAsking && !asking) untrack(() => !hovering && hover(false));
    wasAsking = asking;
  });
  /** Dropped and kept: the Files tab shows it. */
  function onkept(paths: string[]) {
    over = false;
    tabName = "files";
    ownTab = null;
    ask.join(paths);
    fresh = paths;
    clearTimeout(freshTimer);
    freshTimer = setTimeout(() => (fresh = []), 900);
    open = true;
    peek = false;
    // The cursor may be elsewhere (dropped on desktop Glow): then not for long.
    clearTimeout(closeTimer);
    closeTimer = setTimeout(() => {
      if (!hovering && !typing && !menu && !asking) open = false;
    }, 4500);
  }

  function close() {
    open = false;
    menu = null;
    if (typing) keyboard(false);
  }

  // Text boxes: the window takes the keyboard only while one is in use.
  const TYPED = "input:not([type=file]), select, textarea, [data-keys]";
  function keyboard(on: boolean) {
    typing = on;
    ready = on;
    invoke("notch_keyboard", { on }).catch(() => {});
  }
  // Over a text box: let a click activate the window, so the keys come here.
  let ready = false;
  function onPointerOver(e: PointerEvent) {
    if (typing) return;
    const over = Boolean((e.target as HTMLElement).closest?.(TYPED));
    if (over === ready) return;
    ready = over;
    invoke("notch_keyboard", { on: over, take: false }).catch(() => {});
  }
  function onPointerDown(e: PointerEvent) {
    const el = (e.target as HTMLElement).closest?.(TYPED) as HTMLElement | null;
    if (el && !typing) {
      keyboard(true);
      setTimeout(() => el.focus(), 30);
    }
  }
  // The reminder form went (saved, cancelled) with what had the keyboard in it.
  $effect(() => {
    if (!draft.on) untrack(onFocusOut);
  });
  function onFocusOut() {
    setTimeout(() => {
      if (typing && !document.activeElement?.matches(TYPED)) keyboard(false);
    }, 0);
  }
  function onKey(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    if (menu) menu = null;
    else if (asking) ask.close();
    else close();
  }

  // A new song: peek with its name for 3 s (not when it's open or away).
  let lastKey = "";
  $effect(() => {
    const key = track ? `${track.title}\u0000${track.artist}` : "";
    if (key === lastKey) return;
    const first = lastKey === "";
    lastKey = key;
    if (!key || first || open) return;
    peek = true;
    clearTimeout(peekTimer);
    peekTimer = setTimeout(() => (peek = false), 3000);
  });

  // Glow wears the song's colours.
  $effect(() => {
    setPalette(palette[0], palette[1] ?? palette[0], palette[2] ?? palette[1] ?? palette[0]);
  });

  let rest: GlowView | undefined;
  let tab: GlowView | undefined;
  let alertV: GlowView | undefined;
  let focusV: GlowView | undefined;
  let loop: GlowLoop | undefined;
  // A new song: Glow looks up for a moment.
  let songKey = "";
  $effect(() => {
    const key = track ? `${track.title}\u0000${track.artist}` : "";
    if (key && songKey && key !== songKey && loop) for (const v of [rest, tab]) v?.cheer("hover", loop.now, 0.9);
    songKey = key;
  });

  // A reminder's time or the focus break is up: our sound, once, or for "Ring until I answer"
  // again and again (10 min at most). Answered, it fades. The light is Rust's.
  let alertKey = "";
  $effect(() => {
    const a = away ? null : alert;
    const key = a ? `${a.kind}:${a.id}:${a.atMs}` : "";
    if (key === alertKey) return;
    alertKey = key;
    hush();
    if (!a) return;
    menu = null;
    timeUp(untrack(() => view.sound), a.kind === "alarm");
  });

  // An agent's card: chime once, and tell Rust it's on screen (only then
  // does it wait for the click instead of leaving it to the terminal).
  let cardKey = 0;
  $effect(() => {
    const c = away ? null : card;
    const id = c?.id ?? 0;
    if (id === cardKey) return;
    cardKey = id;
    if (!c) return;
    menu = null;
    agents.ack(c.id);
    qi = 0;
    picks = [];
    chime();
  });
  /** A choice on the question card: one label answers it, a multi toggles. */
  function pick(label: string) {
    if (!card || !q) return;
    if (q.multi) {
      const cur = Array.isArray(picks[qi]) ? (picks[qi] as string[]) : [];
      picks[qi] = cur.includes(label) ? cur.filter((x) => x !== label) : [...cur, label];
      return;
    }
    picks[qi] = label;
    nextQuestion();
  }
  function nextQuestion() {
    if (!card) return;
    if (qi + 1 < card.questions.length) {
      qi += 1;
      return;
    }
    agents.answerQuestions(card.id, $state.snapshot(picks));
    if (loop) for (const v of [rest, tab, alertV]) v?.cheer("happy", loop.now, 1.6);
  }
  const picked = (label: string) => (Array.isArray(picks[qi]) ? (picks[qi] as string[]).includes(label) : picks[qi] === label);
  function answerCard(d: "allow" | "always" | "deny") {
    if (!card) return;
    agents.answer(card.id, d);
    if (loop) for (const v of [rest, tab, alertV]) v?.cheer(d === "deny" ? "confused" : "happy", loop.now, 1.6);
  }

  // A focus stretch turning into its break: Glow stretches, and our sound
  // plays once (unless you pressed for the break, or an alert has its own).
  let lastPhase = "";
  $effect(() => {
    const ph = focus?.phase ?? "";
    if (ph === "break" && lastPhase === "focus") for (const v of [rest, tab, focusV]) if (v && !v.playing) v.ch.behave("stretch");
    if (ph === "break" && lastPhase === "focus" && !focus?.byHand && !untrack(() => away || alert)) timeUp(untrack(() => view.sound));
    lastPhase = ph;
  });

  function startFocus(f: FocusForm) {
    // Rust starts the music (and silences Windows) once focus is on.
    planner.startFocus(f).catch(() => {});
    if (loop) for (const v of [rest, tab, focusV]) v?.cheer("happy", loop.now, 1.6);
    tabName = "focus";
  }
  /** Starts focus with last time's choices. */
  function quickFocus(task = "", todoId: number | null = null) {
    const l = planner.last;
    startFocus({ ...l, ...lookFor(task, l), task, todoId });
  }
  function focusTodo(t: Todo) {
    quickFocus(t.text, t.id);
  }
  function cheerAll() {
    if (loop) for (const v of [rest, tab, alertV]) v?.cheer("happy", loop.now, 2.2);
  }

  const alertTitle = $derived.by(() => {
    if (!alert) return "";
    if (alert.kind === "focus") return `${alert.minutes} min done`;
    return alert.totalMs ? span(Math.round(alert.totalMs / MIN)) : timeOf(alert.atMs);
  });

  // Tell Rust where the shape is, so only it takes the mouse.
  let sent = "";
  function sendRect() {
    let r = { x: 0, y: 0, w: 0, h: 0 };
    const rects = [];
    if (view.hidden && wakeEl) {
      const b = wakeEl.getBoundingClientRect();
      r = { x: b.left, y: 0, w: b.width, h: b.height + 2 };
    } else if (!away && notchEl) {
      const b = notchEl.getBoundingClientRect();
      // The notch shape's curved ears reach 14 px past each side.
      const ear = island ? 0 : 14;
      r = { x: b.left - ear, y: Math.max(0, b.top), w: b.width + ear * 2, h: b.bottom - Math.max(0, b.top) };
    }
    if (dropRect) rects.push(dropRect);
    else if (r.w > 0) rects.push(r);
    // The pills where they end up, not where they are on the way.
    if (!dropRect && !view.hidden && !away)
      for (const [on, side] of [[timerPill, -1], [agentPill, 1]] as const)
        if (on) rects.push({ x: innerWidth / 2 + side * pillOff - pillSize / 2, y: island ? (small ? 6 : 10) : 0, w: pillSize, h: pillSize });
    if (menu && menuEl) {
      const b = menuEl.getBoundingClientRect();
      const x = menu.flip ? b.left - SUB_W : b.left;
      rects.push({ x, y: b.top, w: b.width + SUB_W, h: Math.min(innerHeight - b.top, b.height + 200) });
    }
    // The outline itself, for the light around it.
    let shape = null;
    if (!view.hidden && !away && notchEl) {
      const b = notchEl.getBoundingClientRect();
      const r = parseFloat(getComputedStyle(notchEl).borderBottomLeftRadius) || 0;
      shape = { x: b.left, y: b.top, w: b.width, h: b.height, r, island };
    }
    const key =
      rects.map((q) => [q.x, q.y, q.w, q.h].map((v) => Math.round(v)).join(",")).join(";") +
      (shape ? `|${[shape.x, shape.y, shape.w, shape.h, shape.r].map((v) => Math.round(v * 2)).join(",")},${island}` : "");
    const glass = glassRect();
    const all = key + (glass ? `|${[glass.x, glass.y, glass.w, glass.h, glass.r].map((v) => Math.round(v * 2)).join(",")},${glass.turn}` : "");
    if (all === sent) return;
    sent = all;
    invoke("notch_rect", { rects, dpr: devicePixelRatio, shape, glass }).catch(() => {});
  }

  // Closed with nothing to click: Rust lets clicks through to what's behind.
  const idle = $derived(!open && !alerting && !card && !menu && !dropRect);
  $effect(() => {
    invoke("notch_idle", { on: idle }).catch(() => {});
  });

  $effect(() => {
    void [view.hidden, view.away, view.shape, open, peek, small, track, menu, menuEl, alerting, card, q, focusing, busy, doneNote, waiting, dropRect, timerPill, agentPill, pillOff, pillSize, volOn, glassy, showing, tabName, draft.on, focus];
    tick().then(sendRect);
  });

  // Several agents at work: the closed notch shows each in turn, every 3 s
  // (only while it can be seen).
  $effect(() => {
    if (working.length < 2 || view.hidden || away || open) return;
    const id = setInterval(() => turn++, 3000);
    return () => clearInterval(id);
  });

  let glowVis: (() => void) | undefined;
  $effect(() => {
    void buddy;
    glowVis?.();
  });

  function startGlow() {
    if (!cvRest || !cvTab || !cvAlert || !cvFocus) return () => {};
    rest = new GlowView(cvRest, 2, 8.6, 0.55, 11);
    tab = new GlowView(cvTab, 2, 8.6, 0.55, 18);
    alertV = new GlowView(cvAlert, 1, 15, 0.54, 25);
    focusV = new GlowView(cvFocus, 0, 24, 0.45, 32);
    const views = [rest, tab, alertV, focusV];
    loop = new GlowLoop(views, {
      plan: (t) => {
        // The ring turns in the same frames as Glow: on its own it would have
        // the screen drawn again at the monitor's full rate (240 a second).
        if (ringEl) ringEl.style.rotate = `${((t / 0.9) % 1) * 360}deg`;
        if (rest) rest.R = small ? 6.6 : 8.6;
        rest!.moons = moons;
        tab!.moons = moons;
        const base: GlowState = ask.busy ? "think" : np.playing && track ? "dance" : focus ? "idle" : anyWorking ? "think" : "sleep";
        for (const v of [rest!, tab!, focusV!]) {
          v.phones = Boolean(focus);
          v.pose(base, t);
        }
        alertV!.pose(card ? "ask" : alert?.kind === "focus" ? "happy" : "alert", t);
      },
      shown: (v) =>
        v === tab
          ? showOpen
          : v === alertV
            ? alerting && !rung
            : v === focusV
              ? showOpen && tabName === "focus"
              : !showOpen && !alerting && !focusing && !view.hidden && !away,
      lively: () => open || alerting,
      // Moons at work keep moving smoothly even with no music.
      lazy: () => (!np.playing && !anyWorking) || view.hidden || away,
    });
    const offTab = tab.bindPointer();
    const offAlert = alertV.bindPointer();
    // Pull Glow out of the notch: drag it down and it comes out onto the desktop.
    const pullers: (() => void)[] = [];
    for (const v of [tab, rest]) {
      let from: { x: number; y: number } | null = null;
      const cvs = v.cv;
      const down = (e: PointerEvent) => {
        if (e.button === 0) from = { x: e.clientX, y: e.clientY };
      };
      const move = (e: PointerEvent) => {
        if (!from) return;
        const dx = e.clientX - from.x;
        const dy = e.clientY - from.y;
        if (dy < 20 && Math.hypot(dx, dy) < 40) return;
        from = null;
        v.ch.up();
        try {
          cvs.releasePointerCapture(e.pointerId);
        } catch {}
        invoke("desk_pull").catch(() => {});
      };
      const end = () => (from = null);
      cvs.addEventListener("pointerdown", down);
      cvs.addEventListener("pointermove", move);
      cvs.addEventListener("pointerup", end);
      cvs.addEventListener("pointercancel", end);
      pullers.push(() => {
        cvs.removeEventListener("pointerdown", down);
        cvs.removeEventListener("pointermove", move);
        cvs.removeEventListener("pointerup", end);
        cvs.removeEventListener("pointercancel", end);
      });
    }
    const offFocus = focusV.bindPointer();
    // The eyes follow the cursor while the notch is open.
    const look = (e: PointerEvent) => {
      if (tab && open && !tab.ch.drag) tab.ch.cur = tab.units(e);
    };
    addEventListener("pointermove", look);
    // Nothing to draw while hidden, or while the vinyl or the cover sits there instead.
    const vis = () => (document.hidden || buddy !== "glow" ? loop?.stop() : loop?.start());
    document.addEventListener("visibilitychange", vis);
    glowVis = vis;
    vis();
    return () => {
      offTab();
      offAlert();
      pullers.forEach((f) => f());
      offFocus();
      removeEventListener("pointermove", look);
      document.removeEventListener("visibilitychange", vis);
      loop?.stop();
    };
  }

  onMount(() => {
    np.start();
    const stopGlow = startGlow();
    const win = getCurrentWindow();
    const offs = [
      win.listen<boolean>("notch-hover", (e) => hover(e.payload)),
      // A click elsewhere (another window): the menu goes, and the notch
      // with it if the cursor isn't on it.
      win.listen("notch-outside", () => {
        menu = null;
        if (!hovering && !typing && !asking && !filing) open = false;
      }),
      win.listen<boolean>("desk-out", (e) => (deskOut = e.payload)),
      // Glow flew home into the notch.
      win.listen("glow-home", () => {
        for (const v of [tab, rest]) {
          v?.ch.squash(1);
          v?.ch.setEye("happy");
          setTimeout(() => v?.ch.setEye("open"), 1400);
        }
      }),
      win.listen<View>("notch-state", (e) => {
        view = e.payload;
        if (view.away || view.hidden) {
          open = false;
          peek = false;
        }
      }),
      win.listen<number | null>("notch-glass", (e) => onGlass(e.payload)),
      win.listen<number>("notch-volume", (e) => {
        volNote = e.payload;
        clearTimeout(volTimer);
        volTimer = setTimeout(() => (volNote = null), 1700);
      }),
      // An agent finished its turn: a ding, and "project · done" for a while.
      win.listen<string>("agent-done", (e) => {
        ding();
        finished = e.payload.split(/[\\/]/).filter(Boolean).pop() ?? "";
        clearTimeout(doneTimer);
        doneTimer = setTimeout(() => (finished = null), 6000);
      }),
    ];
    invoke<View>("notch_view")
      .then((v) => (view = v))
      .catch(() => {});
    // The shape grows and shrinks with a spring: follow it.
    const ro = new ResizeObserver(sendRect);
    if (notchEl) ro.observe(notchEl);
    // Moves (island ↔ notch, sliding away) don't resize: send once they end.
    notchEl?.addEventListener("transitionend", sendRect);
    const stopPlanner = planner.start();
    const stopAgents = agents.start();
    const stopShelf = shelf.start();
    const stopAsk = ask.start();
    // What was already going on when the page loaded isn't news.
    const settle = setTimeout(() => (loaded = true), 1500);
    const id = setInterval(() => {
      if ((open && (np.playing || tabName === "rem" || tabName === "focus")) || planner.data.focus || planner.counting) now = Date.now();
    }, 500);
    // Clicked away into another window: give the keyboard back.
    const blur = () => {
      if (!typing) return;
      keyboard(false);
      if (!hovering && !asking && !filing) open = false;
    };
    addEventListener("blur", blur);
    return () => {
      stopGlow();
      stopPlanner();
      stopAgents();
      stopShelf();
      stopAsk();
      removeEventListener("blur", blur);
      hush();
      ro.disconnect();
      clearInterval(id);
      clearTimeout(settle);
      clearTimeout(openTimer);
      clearTimeout(closeTimer);
      clearTimeout(peekTimer);
      clearTimeout(doneTimer);
      clearTimeout(volTimer);
      clearTimeout(clearTimer);
      clearTimeout(freshTimer);
      offs.forEach((o) => o.then((f) => f()));
    };
  });

  const MENU_W = 252;
  const SUB_W = 204;
  // About how tall the menu is: it is kept inside the window.
  const MENU_H = 412;
  // Rust watches clicks elsewhere only while the menu is open; the menu never
  // outlives the notch stepping aside.
  $effect(() => {
    const on = menu !== null;
    invoke("notch_menu", { on }).catch(() => {});
  });
  $effect(() => {
    if (away || view.hidden) menu = null;
  });
  function openMenu(x: number, y: number) {
    const W = innerWidth;
    x = Math.max(6, Math.min(x, W - MENU_W - 6));
    menu = { x, y: Math.max(6, Math.min(y, innerHeight - MENU_H - 6)), flip: x + MENU_W + SUB_W > W };
  }
  function onContext(e: MouseEvent) {
    e.preventDefault();
    if (view.hidden || away) return;
    openMenu(e.clientX + 2, e.clientY + 2);
  }
  function moreMenu(e: MouseEvent) {
    e.stopPropagation();
    if (menu) {
      menu = null;
      return;
    }
    const b = (e.currentTarget as HTMLElement).getBoundingClientRect();
    openMenu(b.left + b.width / 2 - MENU_W + 20, b.bottom + 8);
  }
  function outside(e: PointerEvent) {
    if (menu && menuEl && !menuEl.contains(e.target as Node) && !(e.target as HTMLElement).closest?.(".more")) menu = null;
  }

  function showPlayer() {
    invoke("show_player_window").catch(() => {});
  }
</script>

<!-- In place of Glow: a record with a face on its label, or the cover. -->
{#snippet other()}
  {#if buddy === "glow"}<span class="bean" aria-hidden="true"></span>{/if}
  {#if buddy === "vinyl"}
    <span class="vinyl" aria-hidden="true"><span class="label"></span><span class="eyes"><i></i><i></i></span></span>
  {:else if buddy === "none"}
    <span class="cov" aria-hidden="true">{#if track?.artUrl}<img src={track.artUrl} alt="" draggable="false" />{/if}</span>
  {/if}
{/snippet}

<!-- The handlers only watch for clicks into text boxes and Escape; the controls inside do the work. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<main
  class:island
  class:hidden-notch={view.hidden}
  class:away
  class:paused={!np.playing}
  class:dropping
  class:glowout={deskOut}
  class:clear
  data-finish={finish}
  data-buddy={buddy}
  style:--c1={palette[0]}
  style:--c2={palette[1] ?? palette[0]}
  style:--c3={palette[2] ?? palette[1] ?? palette[0]}
  oncontextmenu={onContext}
  onpointerdowncapture={(e) => {
    outside(e);
    onPointerDown(e);
    const pill = (e.target as HTMLElement).closest?.(".pill") && pillAt(e.clientX);
    if (view.openOn === "click" && !open && !view.hidden && (pill || notchEl?.contains(e.target as Node))) {
      openFrom(pill || null);
      open = true;
      peek = false;
    }
  }}
  onfocusout={onFocusOut}
  onpointerover={onPointerOver}
  onkeydown={onKey}
>
  <div class="wake" bind:this={wakeEl} aria-hidden="true"></div>

  {#if pillsOn}
    <!-- Two drops that split off the notch: the black shapes are blurred and
         sharpened together (the filter), so they pull apart like liquid. -->
    <svg class="defs" aria-hidden="true">
      <filter id="goo" x="-5%" y="-50%" width="110%" height="200%">
        <feGaussianBlur in="SourceGraphic" stdDeviation="6" />
        <feColorMatrix values="1 0 0 0 0  0 1 0 0 0  0 0 1 0 0  0 0 0 26 -11" />
      </filter>
    </svg>
    <div class="pills" class:small style:--p="{pillSize}px">
      <div class="goo" aria-hidden="true">
        <i class="drop" style:--x="{timerX}px"></i>
        <i class="drop" style:--x="{agentX}px"></i>
        <i class="stem" class:wide={wideRest} class:focusing={focusing || volOn} class:small></i>
      </div>
      <span class="pill timer" class:out={timerX !== 0} style:--x="{timerX}px" role="img" aria-label={timer ? `${timer.name}, ${timer.time} left` : "Focus"}>
        {#if timer}<Badge r={timer.look} size={small ? 20 : 26} left={timer.part} />{/if}
      </span>
      <span class="pill agent" class:out={agentX !== 0} style:--x="{agentX}px" role="img" aria-label={working.length > 1 ? `${working.length} agents working` : "An agent is working"}>
        {#if working.length > 1}
          <b>{working.length}</b>
        {:else}
          <svg viewBox="0 0 24 24"><path d="M8 7l-5 5 5 5M16 7l5 5-5 5" /></svg>
        {/if}
      </span>
    </div>
  {/if}

  <div
    class="notch"
    class:open={showOpen}
    class:short={tabName === "music"}
    class:tall={tabName === "rem" ? draft.on : tabName === "focus" && !focus}
    class:low={tabName === "files"}
    class:picked={tabName === "files" && ask.things.length > 0}
    class:asking={asking && ask.things.length > 0}
    class:answered={asking && ask.answer !== null}
    class:reading={asking && ask.busy}
    class:over={over && showOpen}
    class:alert={alerting}
    class:rung
    style:--k={rung ? colorFor(rung) : null}
    class:ask={Boolean(card)}
    class:qa={Boolean(q)}
    class:peek={peek && !open && !alerting}
    class:volm={volOn}
    class:focusing
    class:busy={Boolean(busy) || Boolean(waiting) || doneNote !== null}
    class:need={Boolean(waiting)}
    class:small
    class:empty={!track}
    bind:this={notchEl}
  >
    <div class="skin" aria-hidden="true"></div>
    <div class="tint"></div>

    <div class="view v-rest" class:counting={focusing}>
      {#if focusing && timer}<Badge r={timer.look} size={24} left={timer.part} />{/if}
      <span class="buddy"><canvas class="glowc" bind:this={cvRest}></canvas>{@render other()}</span>
      <span class="mid">
        {#if focusing && timer}
          {timer.name}
        {:else if waiting}
          {waiting.project || toolName(waiting.agent)} needs you <em>· {toolName(waiting.agent)}, in the terminal</em>
        {:else if doneNote !== null}
          {#if working.length}
            {doneNote || "An agent"} done, your turn <em>· {working.length} still working</em>
          {:else}
            {doneNote || "An agent"} <em>· done, your turn</em>
          {/if}
        {:else if busy}
          {#key busy.id + stepLine(busy)}
            <span class="turn">
              {#if working.length > 1}
                {working.length} agents <em>· {busy.project || toolName(busy.agent)} {stepLine(busy)}</em>
              {:else}
                {busy.project || toolName(busy.agent)} <em>· {stepLine(busy)}</em>
              {/if}
            </span>
          {/key}
        {:else if track}{track.title} <em>· {track.artist || track.source}</em>{/if}
      </span>
      {#if dots.length && !focusing}
        <span class="adots" aria-hidden="true">
          {#each dots as d (d.id)}
            <i
              style:--m={colorOf(d)}
              class:on={busy?.id === d.id}
              class:ask={d.state === "ask"}
              class:done={d.state === "done"}
            ></i>
          {/each}
        </span>
      {:else if busy}
        <span class="spin" class:own={buddy !== "glow"} bind:this={ringEl} aria-hidden="true"></span>
      {:else if doneNote !== null}
        <span class="okmark" aria-hidden="true">✓</span>
      {:else if focusing && timer}
        <span class="ctimer" style:--k={colorFor(timer.look)}>{timer.time}</span>
      {:else}
        <span class="bars" aria-hidden="true"><b></b><b></b><b></b><b></b></span>
      {/if}
    </div>

    <div class="view v-vol" role="status" aria-hidden={!volOn}>
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M4 9v6h4l5 4V5L8 9z" />
        {#if (volNote ?? lastNote) === 0}
          <path class="w" d="M16 9l5 6M21 9l-5 6" />
        {:else}
          <path class="w" d="M16 9.5a4 4 0 0 1 0 5" />
          {#if (volNote ?? lastNote) > 0.5}<path class="w" d="M18.5 7a8 8 0 0 1 0 10" />{/if}
        {/if}
      </svg>
      <span class="vbar"><i style:width="{(volNote ?? lastNote) * 100}%"></i></span>
      <span class="vnum">{Math.round((volNote ?? lastNote) * 100)}%</span>
    </div>

    <div class="view v-open">
      <div class="head" role="tablist">
        <span class="buddy" title={buddy === "glow" ? "Glow" : undefined}><canvas class="glowc tap" bind:this={cvTab}></canvas>{@render other()}</span>
        {#each [["music", "Music"], ["todo", "To-do"], ["rem", "Reminders"], ["focus", "Focus"], ["agents", "Agents"], ["files", "Files"]] as [id, name]}
          <button class="tab" role="tab" aria-selected={tabName === id} onclick={() => ((tabName = id as Tab), (ownTab = null))}>
            {name}
            {#if id === "todo" && openCount}<span class="n">{openCount}</span>{/if}
            {#if id === "focus" && focus}<span class="n">{left(focus.endsMs - now)}</span>{/if}
            {#if id === "agents" && agents.list.some((s) => s.state !== "done")}<span class="n">{agents.list.filter((s) => s.state !== "done").length}</span>{/if}
            {#if id === "files" && shelf.files.length}<span class="n">{shelf.files.length}</span>{/if}
            {#if id === "agents" && agents.needsYou}<span class="dot" aria-label="needs you"></span>{/if}
          </button>
        {/each}
        <button class="more" aria-label="More options" aria-haspopup="menu" onclick={moreMenu}>
          <svg viewBox="0 0 24 24"><circle cx="5" cy="12" r="2" /><circle cx="12" cy="12" r="2" /><circle cx="19" cy="12" r="2" /></svg>
        </button>
      </div>
      <section class="pane" class:on={tabName === "todo"}>
        <TodoPane onfocus={focusTodo} ondone={cheerAll} />
      </section>
      <section class="pane" class:on={tabName === "rem"}>
        <RemindersPane {now} {onfile} onkeys={() => keyboard(true)} />
      </section>
      <section class="pane" class:on={tabName === "focus"}>
        <FocusPane {now} {buddy} cover={track?.artUrl ?? ""} bind:cv={cvFocus} onstart={startFocus} />
      </section>
      <section class="pane" class:on={tabName === "agents"}>
        <AgentsPane />
      </section>
      <section class="pane" class:on={tabName === "files"}>
        <FilesPane shown={showOpen && tabName === "files"} {fresh} onaway={close} />
      </section>
      <section class="pane" class:on={tabName === "music"}>
      {#if !track}
        <p class="nothing">Nothing is playing. Start a song in Spotify, YouTube Music, Apple Music or SoundCloud and it shows here.</p>
      {:else}
        <div class="music">
          <button class="cov-big" onclick={showPlayer} title="Open the player">
            {#if track.artUrl}<img src={track.artUrl} alt="" draggable="false" />{/if}
          </button>
          <div class="info">
            <div class="head">
              <button class="title" onclick={showPlayer}>
                <h3>{track.title}</h3>
                <p>{track.artist || track.source}</p>
              </button>
              {#if !focus}<button class="fx" onclick={() => quickFocus()}>Focus with this</button>{/if}
            </div>
            <div class="ctrl-row">
              <button aria-label="Previous" onclick={() => np.control("previous")}>
                <svg viewBox="0 0 24 24"><path d="M6 5h2v14H6zM20 5v14L9 12z" /></svg>
              </button>
              <button class="pp" aria-label={np.playing ? "Pause" : "Play"} onclick={() => np.control("playPause")}>
                {#if np.playing}
                  <svg viewBox="0 0 24 24"><path d="M7 5h4v14H7zM13 5h4v14h-4z" /></svg>
                {:else}
                  <svg viewBox="0 0 24 24"><path d="M8 5v14l11-7z" /></svg>
                {/if}
              </button>
              <button aria-label="Next" onclick={() => np.control("next")}>
                <svg viewBox="0 0 24 24"><path d="M16 5h2v14h-2zM4 5v14l11-7z" /></svg>
              </button>
              {#if vol.level !== null}
                <div class="vol" role="group" aria-label="Volume" onwheel={(e) => vol.wheel(e)}>
                  <div class="sl">
                    <Slider
                      label="Volume"
                      value={vol.level}
                      text={`${Math.round(vol.level * 100)} percent`}
                      bubble={(f) => `${Math.round(f * 100)}%`}
                      oninput={(f) => vol.set(f)}
                    />
                  </div>
                  <button aria-label={vol.level === 0 ? "Unmute" : "Mute"} onclick={() => vol.set(vol.level === 0 ? lastLevel : 0)}>
                    <svg viewBox="0 0 24 24">
                      <path d="M4 9v6h4l5 4V5L8 9z" />
                      {#if vol.level === 0}
                        <path class="w" d="M16 9l5 6M21 9l-5 6" />
                      {:else}
                        <path class="w" d="M16 9.5a4 4 0 0 1 0 5" />
                        {#if vol.level > 0.5}<path class="w" d="M18.5 7a8 8 0 0 1 0 10" />{/if}
                      {/if}
                    </svg>
                  </button>
                </div>
              {/if}
            </div>
            {#if duration}
              <div class="prog">
                <span>{formatTime(scrub !== null ? scrub * duration : position)}</span>
                <Slider
                  label="Song position"
                  value={progress}
                  text={`${formatTime(position)} of ${formatTime(duration)}`}
                  bubble={(f) => formatTime(f * (duration ?? 0))}
                  step={Math.min(0.2, 5000 / duration)}
                  oninput={(f) => (scrub = f)}
                  oncommit={(f) => {
                    scrub = null;
                    np.seek(f * (duration ?? 0));
                  }}
                />
                <span>{formatTime(duration)}</span>
              </div>
            {/if}
          </div>
        </div>
      {/if}
      </section>
    </div>

    <div class="view v-alert" class:v-ask={Boolean(card)}>
      {#if rung}<Badge r={rung} size={56} />{/if}
      <span class="buddy big"><canvas class="glowc tap" bind:this={cvAlert}></canvas>{@render other()}</span>
      {#if card && q}
        <div class="atext">
          <div class="k">
            <b class="agent">{toolName(card.session.agent)}</b> · {card.session.project} asks{#if card.questions.length > 1}<span class="qn">{qi + 1}/{card.questions.length}</span>{/if}
          </div>
          <h3 class="qtext" title={q.question}>{q.question}</h3>
          <div class="qopts" role="group" aria-label={q.header || "Choices"}>
            {#each q.options as o (o.label)}
              <button class:on={picked(o.label)} aria-pressed={q.multi ? picked(o.label) : undefined} title={o.description || undefined} onclick={() => pick(o.label)}>{o.label}</button>
            {/each}
          </div>
        </div>
        <div class="acts">
          <button onclick={() => agents.answer(card!.id, "terminal")}>Answer in the terminal</button>
          {#if q.multi}
            <button class="main" disabled={!Array.isArray(picks[qi]) || !(picks[qi] as string[]).length} onclick={nextQuestion}>{qi + 1 < card.questions.length ? "Next" : "Send"}</button>
          {/if}
        </div>
      {:else if card}
        <div class="atext">
          <div class="k"><b class="agent">{toolName(card.session.agent)}</b> · {card.session.project} needs your OK</div>
          <code title={card.what}>{card.what}</code>
        </div>
        <div class="acts">
          <button onclick={() => answerCard("deny")}>Deny</button>
          <button class="main" onclick={() => answerCard("allow")}>Allow</button>
          {#if card.always}<button onclick={() => answerCard("always")}>Always</button>{/if}
        </div>
      {:else if alert}
        <div class="atext">
          <div class="k">
            <b>{alert.kind === "focus" ? "Focus" : alert.totalMs ? "Time's up" : alert.kind === "alarm" ? "Alarm" : "Reminder"}</b> · {alertTitle}
          </div>
          <h3>{alert.text || (alert.kind === "focus" ? "Nice work" : "")}</h3>
        </div>
        <div class="acts">
          {#if alert.kind === "focus"}
            <button onclick={() => planner.answer(alert!, 5)}>5 more min</button>
            {#if alert.id !== null}
              <button
                class="main"
                onclick={() => {
                  planner.answer(alert!, 0, true);
                  cheerAll();
                }}>Mark it done</button
              >
            {:else}
              <button class="main" onclick={() => planner.answer(alert!)}>Done</button>
            {/if}
          {:else}
            {#if alert.totalMs}
              <button onclick={() => planner.answer(alert!, 5)}>5 more min</button>
            {:else}
              <button onclick={() => planner.answer(alert!, 10)}>Snooze 10 min</button>
            {/if}
            <button
              class="main"
              onclick={() => {
                planner.answer(alert!);
                cheerAll();
              }}>Done</button
            >
          {/if}
        </div>
      {/if}
    </div>
  </div>
  {#if menu}
    <QuickMenu x={menu.x} y={menu.y} flip={menu.flip} bind:el={menuEl} onclose={() => (menu = null)} />
  {/if}
  <DropZone
    {notchEl}
    restR={small ? 6.6 : 8.6}
    blocked={alerting || view.hidden || away}
    {palette}
    onactive={(on) => (dropping = on)}
    onrect={(r) => {
      dropRect = r;
      sendRect();
    }}
    opened={showOpen}
    {onkept}
    onover={(on) => (over = on)}
  />
</main>

<style>
  :global(html),
  :global(body) {
    background: transparent !important;
    overflow: hidden;
  }
  main {
    --ink: #f4f1fb;
    --mute: rgba(244, 241, 251, 0.56);
    --spring: cubic-bezier(0.32, 1.3, 0.42, 1);
    --ease: cubic-bezier(0.22, 0.8, 0.24, 1);
    --black: #050507;
    --warn: #ffb547;
    --ok: #7ee2a8;
    position: relative;
    width: 100vw;
    height: 100vh;
    color: var(--ink);
    font: 14px/1.4 "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif;
  }
  main :global(button) {
    font: inherit;
    color: inherit;
    border: 0;
    background: transparent;
    padding: 0;
    cursor: pointer;
  }

  /* ---------- shell ---------- */
  .notch {
    position: absolute;
    top: 0;
    left: 50%;
    transform: translateX(-50%);
    width: 200px;
    height: 34px;
    border-radius: 0 0 17px 17px;
    background: var(--black);
    box-shadow:
      0 10px 30px rgba(0, 0, 0, 0.45),
      inset 0 -1px 0 rgba(255, 255, 255, 0.07);
    transition:
      width 0.55s var(--spring),
      height 0.55s var(--spring),
      border-radius 0.55s var(--spring),
      top 0.45s var(--ease),
      transform 0.4s var(--ease),
      opacity 0.3s,
      background-color 0.07s;
  }
  /* ---------- glass: the black melts away over what Rust drew under it ---------- */
  main.clear {
    --mute: rgba(244, 241, 251, 0.76);
  }
  .clear .notch {
    background-color: transparent;
    text-shadow: 0 1px 3px rgba(0, 0, 0, 0.45);
    transition:
      width 0.55s var(--spring),
      height 0.55s var(--spring),
      border-radius 0.55s var(--spring),
      top 0.45s var(--ease),
      transform 0.4s var(--ease),
      opacity 0.3s,
      background-color 0.45s ease-out;
  }
  .skin {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    pointer-events: none;
  }
  [data-finish="melt"] .skin {
    background: linear-gradient(#050507 0 26%, #050507e0 46%, #050507a6 74%, #05050780);
  }
  [data-finish="liquid"] .skin {
    background: linear-gradient(#0b0912a8, #0b091285);
  }
  /* The light on its rim. */
  .skin::after {
    content: "";
    position: absolute;
    inset: -4px 0 0;
    border-radius: inherit;
    padding: 1.4px;
    opacity: 0;
    background: linear-gradient(#fff0 30%, #ffffff59 80%, #ffffffb8);
    mask:
      linear-gradient(#000 0 0) content-box exclude,
      linear-gradient(#000 0 0);
    transition: opacity 0.07s;
  }
  .island .skin::after {
    inset: 0;
  }
  .clear .skin::after {
    opacity: 1;
    transition: opacity 0.45s;
  }
  .clear .goo {
    opacity: 0;
  }
  .clear[data-finish="liquid"] .notch::before,
  .clear[data-finish="liquid"] .notch::after {
    opacity: 0;
    transition: opacity 0.45s;
  }
  .notch::before,
  .notch::after {
    content: "";
    position: absolute;
    top: 0;
    width: 14px;
    height: 14px;
    background: radial-gradient(circle at 0 100%, transparent 13.5px, var(--black) 14px);
  }
  .notch::before {
    left: -14px;
  }
  .notch::after {
    right: -14px;
    transform: scaleX(-1);
  }
  .island .notch {
    top: 10px;
    border-radius: 18px;
  }
  .island .notch::before,
  .island .notch::after {
    display: none;
  }
  .hidden-notch .notch,
  .away .notch {
    transform: translate(-50%, -130%);
  }
  .dropping .notch,
  .dropping .pills {
    visibility: hidden;
  }

  /* ---------- the pills beside it ---------- */
  .defs {
    position: absolute;
    width: 0;
    height: 0;
  }
  .pills {
    position: absolute;
    inset: 0 0 auto;
    height: 90px;
    pointer-events: none;
    transition:
      transform 0.4s var(--ease),
      opacity 0.3s;
  }
  .hidden-notch .pills,
  .away .pills {
    transform: translateY(-60px);
  }
  .away .pills {
    opacity: 0;
  }
  .goo {
    position: absolute;
    inset: 0;
    filter: url(#goo);
    /* Its own layer: Glow moving above doesn't draw the filter again. */
    will-change: transform;
  }
  .drop,
  .stem,
  .pill {
    position: absolute;
    left: 50%;
    top: 0;
    height: var(--p);
  }
  .island .drop,
  .island .stem,
  .island .pill {
    top: 10px;
  }
  .island .small .drop,
  .island .small .stem,
  .island .small .pill {
    top: 6px;
  }
  .drop,
  .pill {
    width: var(--p);
    margin-left: calc(var(--p) / -2);
    border-radius: 50%;
    transform: translateX(var(--x));
    transition: transform 0.75s cubic-bezier(0.3, 1.25, 0.4, 1);
  }
  .drop,
  .stem {
    background: var(--black);
  }
  /* The notch's own outline again, under it, for the drops to pull away from. */
  .stem {
    width: 200px;
    translate: -50% 0;
    border-radius: 0 0 calc(var(--p) / 2) calc(var(--p) / 2);
    transition: width 0.55s var(--spring);
  }
  .island .stem {
    border-radius: calc(var(--p) / 2);
  }
  .stem.small {
    width: 120px;
  }
  .stem.focusing {
    width: 330px;
  }
  .stem.wide {
    width: 390px;
  }
  .pill {
    display: grid;
    place-items: center;
    pointer-events: auto;
    opacity: 0;
    transition:
      transform 0.75s cubic-bezier(0.3, 1.25, 0.4, 1),
      opacity 0.2s;
  }
  .pill.out {
    opacity: 1;
    transition-delay: 0s, 0.25s;
  }
  .pill svg {
    width: 70%;
    height: 70%;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .pill.agent {
    color: #8fb8ff;
  }
  .pill.agent b {
    font-size: 14px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
  }
  .away .notch {
    opacity: 0;
  }
  .wake {
    position: absolute;
    top: 0;
    left: 50%;
    width: 150px;
    height: 6px;
    margin-left: -75px;
    border-radius: 0 0 6px 6px;
    background: rgba(255, 255, 255, 0.18);
    display: none;
  }
  .hidden-notch:not(.away) .wake {
    display: block;
  }
  .tint {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    overflow: hidden;
    pointer-events: none;
  }
  .tint::before {
    content: "";
    position: absolute;
    inset: -40% -10%;
    opacity: 0.5;
    background:
      radial-gradient(60% 80% at 12% 70%, color-mix(in oklab, var(--c1) 30%, transparent), transparent 70%),
      radial-gradient(50% 80% at 92% 80%, color-mix(in oklab, var(--c2) 24%, transparent), transparent 70%);
  }

  /* sizes per state */
  .notch.small {
    width: 120px;
    height: 26px;
    border-radius: 0 0 13px 13px;
  }
  .island .notch.small {
    top: 6px;
    border-radius: 13px;
  }
  .notch.peek {
    width: 390px;
  }
  .notch.focusing {
    width: 330px;
  }
  .notch.open {
    width: 610px;
    height: 266px;
    border-radius: 0 0 28px 28px;
  }
  /* Music needs only the cover's height. */
  .notch.open.short {
    height: 186px;
  }
  /* A reminder being written. */
  .notch.open.tall {
    height: 318px;
  }
  .notch.open.low {
    height: 182px;
  }
  .notch.open.low.picked {
    height: 224px;
  }
  .notch.open.low.asking {
    height: 316px;
  }
  .notch.open.low.answered {
    height: 372px;
  }
  .notch.open.low.reading {
    height: 332px;
  }
  .notch.over {
    box-shadow:
      0 0 0 2px rgba(255, 255, 255, 0.3),
      0 14px 60px color-mix(in oklab, var(--c1) 40%, transparent);
  }
  .notch.alert.ask {
    height: 150px;
  }
  .notch.alert.ask.qa {
    width: 600px;
    height: 180px;
  }
  .notch.busy {
    width: 390px;
  }
  .notch.volm {
    width: 330px;
    height: 34px;
  }
  .notch.alert {
    width: 540px;
    height: 118px;
    border-radius: 0 0 26px 26px;
  }
  .island .notch.open,
  .island .notch.alert {
    border-radius: 26px;
  }
  .alert .tint::before {
    background: radial-gradient(60% 90% at 10% 60%, color-mix(in oklab, var(--warn) 35%, transparent), transparent 70%);
  }

  /* views: only one visible */
  .view {
    position: absolute;
    inset: 0;
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.18s ease;
  }
  .notch:not(.open):not(.alert):not(.volm) .v-rest,
  .notch.volm .v-vol,
  .notch.open .v-open,
  .notch.alert .v-alert {
    opacity: 1;
    pointer-events: auto;
    transition-delay: 0.16s;
  }

  /* ---------- the volume ---------- */
  .v-vol {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 16px;
    font-size: 13px;
  }
  .v-vol svg {
    flex: none;
    width: 18px;
    height: 18px;
    fill: currentColor;
  }
  .v-vol .w {
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
  }
  .vbar {
    flex: 1;
    height: 5px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.18);
    overflow: hidden;
  }
  .vbar i {
    display: block;
    height: 100%;
    border-radius: 9px;
    background: linear-gradient(90deg, var(--c1), var(--c2));
    transition: width 0.12s ease-out;
  }
  .vnum {
    min-width: 36px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  /* ---------- resting row ---------- */
  .v-rest {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 14px 0 10px;
  }
  .buddy {
    position: relative;
    flex: none;
    width: 24px;
    height: 24px;
    transition:
      width 0.4s var(--spring),
      height 0.4s var(--spring);
  }
  .small .buddy {
    width: 18px;
    height: 18px;
  }
  .glowc {
    position: absolute;
    inset: -5px -10px;
    width: calc(100% + 20px);
    height: calc(100% + 10px);
    touch-action: none;
  }
  .glowc.tap {
    cursor: pointer;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 28px;
    padding-left: 6px;
  }
  .v-open > .head {
    gap: 5px;
  }
  .tab {
    flex: none;
    white-space: nowrap;
    color: var(--mute);
    padding: 5px 10px;
    border-radius: 99px;
    font-size: 12.5px;
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .tab[aria-selected="true"] {
    background: rgba(255, 255, 255, 0.1);
    color: var(--ink);
  }
  .tab .n {
    font-size: 10.5px;
    padding: 0 6px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.12);
    font-variant-numeric: tabular-nums;
  }
  .pane {
    display: none;
    min-height: 0;
  }
  .pane.on {
    display: block;
  }
  .nothing {
    margin: 30px 10px;
    color: var(--mute);
    font-size: 13px;
  }
  .head {
    display: flex;
    align-items: flex-start;
    gap: 12px;
  }
  .head .title {
    flex: 1;
    min-width: 0;
  }
  .fx {
    flex: none;
    padding: 0 12px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: 99px;
    font-size: 12px;
    background: rgba(255, 255, 255, 0.07);
  }
  .fx:hover {
    background: rgba(255, 255, 255, 0.13);
  }
  .spin {
    margin-left: auto;
    flex: none;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: 2px solid rgba(255, 255, 255, 0.15);
    border-top-color: #e8a07a;
  }
  /* No Glow to turn with (the vinyl or the cover sits there): 30 a second. */
  .spin.own {
    animation: spin 0.9s steps(27) infinite;
  }
  /* several agents: one dot each, the one being shown lit */
  .adots {
    margin-left: auto;
    display: flex;
    gap: 5px;
    align-items: center;
    flex: none;
  }
  .adots i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--m);
    opacity: 0.5;
    transition: opacity 0.3s;
  }
  .adots i.on {
    opacity: 1;
    box-shadow: 0 0 7px var(--m);
  }
  .adots i.ask {
    background: var(--warn);
    opacity: 1;
    box-shadow: 0 0 8px var(--warn);
    animation: pulse-dot 1.2s ease-in-out infinite;
  }
  .adots i.done {
    background: var(--ok);
    opacity: 0.9;
  }
  @keyframes pulse-dot {
    50% {
      transform: scale(1.4);
    }
  }
  .notch.need {
    box-shadow:
      0 10px 30px rgba(0, 0, 0, 0.45),
      inset 0 -1px 0 color-mix(in oklab, var(--warn) 55%, transparent);
  }
  .turn {
    animation: turn-in 0.3s ease-out;
  }
  @keyframes turn-in {
    from {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .adots i.ask,
    .turn {
      animation: none;
    }
  }
  .tab .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--warn);
    box-shadow: 0 0 8px var(--warn);
  }
  .v-alert.v-ask {
    grid-template-columns: 56px 1fr;
    row-gap: 10px;
    padding-bottom: 14px;
  }
  .v-alert.v-ask .acts {
    grid-column: 2;
    justify-self: end;
  }
  .v-alert.v-ask code {
    display: block;
    margin-top: 6px;
    padding: 6px 10px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.07);
    font:
      12.5px/1.3 "Cascadia Code",
      Consolas,
      monospace;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 420px;
  }
  .qtext {
    margin: 6px 0 0;
    font-size: 15px;
    line-height: 1.3;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .qn {
    margin-left: 8px;
    color: var(--mute);
    font-size: 11px;
  }
  .qopts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
    max-height: 64px;
    overflow: hidden;
  }
  .qopts button {
    border-radius: 99px;
    padding: 6px 12px;
    font-size: 12.5px;
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.1);
    max-width: 240px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .qopts button:hover {
    background: rgba(255, 255, 255, 0.16);
  }
  .qopts button.on {
    background: rgba(232, 160, 122, 0.25);
    border-color: #e8a07a;
  }
  .acts button:disabled {
    opacity: 0.4;
  }
  .okmark {
    margin-left: auto;
    color: #7fe0c4;
    font-size: 13px;
    font-weight: 700;
  }
  .k .agent {
    color: #e8a07a;
  }
  .counting .buddy,
  .rung .buddy.big {
    display: none;
  }
  .ctimer {
    font-weight: 650;
    font-variant-numeric: tabular-nums;
    color: color-mix(in oklab, var(--k) 80%, white);
  }
  .rung .atext .k b {
    color: color-mix(in oklab, var(--k) 80%, white);
  }
  .rung.alert .tint::before {
    background: radial-gradient(60% 90% at 10% 60%, color-mix(in oklab, var(--k) 35%, transparent), transparent 70%);
  }
  .v-alert {
    display: grid;
    grid-template-columns: 56px 1fr auto;
    gap: 16px;
    align-items: center;
    padding: 18px 20px 16px;
  }
  .buddy.big {
    width: 56px;
    height: 56px;
  }
  /* Glow is out on the desktop: only a small dot stays in the notch */
  .bean {
    display: none;
    position: absolute;
    left: 50%;
    top: 50%;
    width: 9px;
    height: 9px;
    margin: -4.5px;
    border-radius: 50%;
    background: var(--c1);
    opacity: 0.8;
  }
  main.glowout[data-buddy="glow"] .buddy:not(.big) .glowc {
    visibility: hidden;
  }
  main.glowout[data-buddy="glow"] .buddy:not(.big) .bean {
    display: block;
  }
  /* The vinyl and the cover, in place of Glow */
  main:not([data-buddy="glow"]) .glowc {
    display: none;
  }
  .vinyl,
  .cov {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    overflow: hidden;
  }
  .vinyl {
    background: repeating-radial-gradient(circle, #1b1b20 0 1.2px, #0c0c10 1.2px 2.6px);
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.08);
    animation: spin 2.4s linear infinite;
  }
  .vinyl .label {
    position: absolute;
    inset: 26%;
    border-radius: 50%;
    background: radial-gradient(circle at 35% 30%, var(--c3), var(--c1) 60%, var(--c2));
  }
  .vinyl .eyes {
    position: absolute;
    left: 50%;
    top: 48%;
    transform: translate(-50%, -50%);
    display: flex;
    gap: 18%;
    width: 70%;
    justify-content: center;
  }
  .vinyl .eyes i {
    width: 16%;
    aspect-ratio: 1 / 1.5;
    min-width: 2px;
    background: #1a0f22;
    border-radius: 50%;
  }
  .paused .vinyl,
  .notch.alert .vinyl {
    animation: none;
  }
  .cov {
    border-radius: 6px;
    background: linear-gradient(135deg, var(--c1), var(--c2));
  }
  .big .cov {
    border-radius: 12px;
  }
  .cov img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .buddy.big .glowc {
    inset: -8px;
    width: calc(100% + 16px);
    height: calc(100% + 16px);
  }
  .atext {
    min-width: 0;
  }
  .atext .k {
    font-size: 11.5px;
    color: var(--mute);
  }
  .atext .k b {
    color: var(--warn);
    font-weight: 600;
  }
  .atext h3 {
    margin: 2px 0 0;
    font: 600 16px/1.3 "Segoe UI Variable Display", "Segoe UI", sans-serif;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .acts {
    display: flex;
    gap: 6px;
    align-self: end;
  }
  .acts button {
    border-radius: 99px;
    padding: 7px 14px;
    background: rgba(255, 255, 255, 0.1);
    font-size: 13px;
    white-space: nowrap;
  }
  .acts button.main {
    background: rgba(255, 255, 255, 0.92);
    color: #0b0a10;
    font-weight: 600;
  }
  .more {
    margin-left: auto;
    width: 30px;
    height: 28px;
    border-radius: 99px;
    display: grid;
    place-items: center;
    color: var(--mute);
  }
  .more:hover {
    background: rgba(255, 255, 255, 0.1);
    color: var(--ink);
  }
  .more svg {
    width: 16px;
    height: 16px;
    fill: currentColor;
  }
  .cov-big img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .mid {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    opacity: 0;
    transition: opacity 0.25s;
  }
  .mid em {
    font-style: normal;
    color: var(--mute);
  }
  .peek .mid,
  .busy .mid,
  .focusing .mid {
    opacity: 1;
    transition-delay: 0.18s;
  }
  .bars {
    margin-left: auto;
    display: flex;
    gap: 2.5px;
    align-items: center;
    height: 14px;
  }
  .bars b {
    width: 3px;
    border-radius: 2px;
    height: 30%;
    background: color-mix(in oklab, var(--c1) 80%, white);
    animation: beat 0.9s ease-in-out infinite;
  }
  .bars b:nth-child(2) {
    animation-delay: -0.3s;
    background: color-mix(in oklab, var(--c3) 75%, white);
  }
  .bars b:nth-child(3) {
    animation-delay: -0.6s;
  }
  .bars b:nth-child(4) {
    animation-delay: -0.15s;
    background: color-mix(in oklab, var(--c2) 70%, white);
  }
  @keyframes beat {
    0%,
    100% {
      height: 25%;
    }
    50% {
      height: 100%;
    }
  }
  .paused .bars b,
  .away .bars b,
  .hidden-notch .bars b,
  .empty .bars b {
    animation: none;
    height: 3px;
    opacity: 0.5;
  }
  .small .bars {
    height: 10px;
  }

  /* ---------- open: music ---------- */
  .v-open {
    padding: 10px 18px 16px;
    display: grid;
    grid-template: auto 1fr / minmax(0, 1fr);
    gap: 10px;
  }
  .music {
    display: grid;
    grid-template-columns: 120px 1fr;
    gap: 20px;
    align-items: center;
    min-height: 0;
  }
  .cov-big {
    width: 120px;
    height: 120px;
    border-radius: 14px;
    overflow: hidden;
    background: linear-gradient(135deg, var(--c1), var(--c2));
    box-shadow: 0 10px 26px color-mix(in oklab, var(--c1) 35%, transparent);
  }
  .info {
    min-width: 0;
  }
  .title {
    display: block;
    max-width: 100%;
    text-align: left;
  }
  .title h3 {
    margin: 0;
    font: 600 17px/1.25 "Segoe UI Variable Display", "Segoe UI", sans-serif;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .title p {
    margin: 2px 0 0;
    color: var(--mute);
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ctrl-row {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 12px;
  }
  .ctrl-row button {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: grid;
    place-items: center;
  }
  .ctrl-row button:hover {
    background: rgba(255, 255, 255, 0.1);
  }
  .ctrl-row button.pp {
    background: rgba(255, 255, 255, 0.92);
    color: #0b0a10;
  }
  .ctrl-row svg {
    width: 15px;
    height: 15px;
    fill: currentColor;
  }
  .prog {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 12px;
    font-size: 10.5px;
    color: var(--mute);
    font-variant-numeric: tabular-nums;
  }
  .prog > span {
    min-width: 32px;
  }
  .prog > span:last-child {
    text-align: right;
  }
  .prog > :global(.bar) {
    flex: 1;
  }
  /* The speaker sits at the right end; its slider slides out to its left. */
  .vol {
    margin-left: auto;
    display: flex;
    align-items: center;
  }
  .vol .sl {
    width: 0;
    padding: 0;
    opacity: 0;
    pointer-events: none;
    transition:
      width 0.22s cubic-bezier(0.2, 0.8, 0.2, 1),
      padding 0.22s cubic-bezier(0.2, 0.8, 0.2, 1),
      opacity 0.2s;
  }
  .vol:hover .sl,
  .vol:focus-within .sl,
  .vol:has(:global(.bar.drag)) .sl {
    width: 84px;
    padding: 0 6px 0 2px;
    opacity: 1;
    pointer-events: auto;
  }
  .ctrl-row .vol .w {
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
  }
  main :global(button:focus-visible) {
    outline: 2px solid color-mix(in oklab, var(--c1) 70%, white);
    outline-offset: 2px;
  }

  @media (prefers-reduced-motion: reduce) {
    .vol .sl {
      transition-duration: 0.01s;
    }
    .notch,
    .buddy,
    .drop,
    .stem,
    .pill {
      transition-duration: 0.01s;
    }
    .vinyl {
      animation: none;
    }
    .bars b {
      animation: none;
      height: 60%;
    }
  }
</style>
