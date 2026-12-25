<script lang="ts">
  // Glow on the desktop: Glow floats here with a gentle bob. Its moons are
  // your AI agents; a bubble says when one is done or needs you (and if a
  // question waits too long, Glow comes forward and knocks on the glass).
  // It can show your typing pace and remind you to rest your eyes. Drag it
  // anywhere, throw it, hold to pet it, tap it, double-click to send it home.
  // Rust (desk.rs) owns the window: it moves it, hides it over full screen
  // and in game mode, and lets clicks through everywhere but Glow and its bubble.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onFileDrag } from "$lib/fileDrop";
  import { np } from "$lib/nowPlaying.svelte";
  import { Glow, setPalette, setReducedMotion } from "$lib/glow/engine";
  import { agents, colorOf, toolName, type Session } from "../notch/agents.svelte";

  /** Where Glow's centre sits in the window (desk.rs agrees). */
  const GX = 170;
  const GY = 250;
  const R0 = 46;
  const DT = 1 / 120;
  const TAU = Math.PI * 2;
  /** A question unanswered this long: Glow knocks. */
  const KNOCK_AFTER = 60;
  /** Ignored this long (no agents, no music, no typing): Glow dozes off, like the one in the notch. */
  const DOZE_AFTER = 20;
  /** Steady typing this long: a nudge to rest the eyes. */
  const BREAK_AFTER = 50 * 60;
  const out = (t: number) => 1 - Math.pow(1 - t, 3);
  const lin = (t: number) => t;
  const io = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
  const cl = (x: number, a = 0, b = 1) => Math.max(a, Math.min(b, x));

  type Btn = { label: string; main?: boolean; run: () => void };
  type Bubble = { emoji: string; title: string; sub?: string; buttons?: Btn[]; until: number; kind: string };

  let cv: HTMLCanvasElement | undefined = $state();
  let bubbleEl: HTMLDivElement | undefined = $state();
  let bubble = $state<Bubble | null>(null);
  let bubbleOn = $state(false);
  let away = $state(false);
  let pace = $state<{ wpm: number; best: number; on: boolean }>({ wpm: 0, best: 0, on: false });
  let timerLeft = $state(0);

  const ch = new Glow(0, 21, "idle");
  let T = 0;
  // Bob and pose
  let ox = 0;
  let oy = 0;
  let knock = 0;
  let knockT = 0;
  let rings: number[] = [];
  let lastInput = 0;
  let asleep = false;
  let dragging = false;
  /** Flying into the notch (when it started), or popping out of it. */
  let dockAt = -1;
  let popAt = -1;
  /** This press moved the window (so letting go is not a tap). */
  let moved = false;
  let held: string[] = [];
  let pet: { t0: number; on: boolean; last: number } | null = null;
  let timer = $state<{ t0: number; len: number } | null>(null);
  let hypeUntil = 0;
  let pulling = 0;
  // Agents: what each session was doing last time we looked.
  const seen = new Map<string, Session["state"]>();
  const doneAt = new Map<string, number>();
  let askSince = -1;
  // Settings that matter here.
  let breaks = true;
  let paceOn = $state(false);
  // Typing streak for breaks (seconds, loop clock).
  let streakFrom = -1;
  let lastTyped = -1e9;

  const say = (b: Omit<Bubble, "until"> & { secs?: number }) => {
    if (away && b.kind !== "ask") {
      held.push(`${b.emoji} ${b.title}`);
      return;
    }
    bubble = { ...b, until: b.secs ? T + b.secs : Infinity };
  };
  const hush = (kind?: string) => {
    if (bubble && (!kind || bubble.kind === kind)) bubble = null;
  };
  const base = () => (agents.list.some((s) => s.state === "ask") ? "ask" : agents.list.some((s) => s.state === "working") ? "think" : np.playing ? "dance" : "idle");
  const settle = (after = 2.4) => setTimeout(() => !asleep && !timer && ch.set(base()), after * 1000);
  function wake() {
    lastInput = T;
    if (asleep) {
      asleep = false;
      ch.set(base());
    }
  }

  // ---------- agents ----------
  function watchAgents(list: Session[]) {
    const ids = new Set(list.map((s) => s.id));
    for (const id of [...seen.keys()]) if (!ids.has(id)) seen.delete(id);
    for (const s of list) {
      const was = seen.get(s.id);
      seen.set(s.id, s.state);
      if (was === s.state || was === undefined) {
        if (was === undefined && s.state === "ask") asked(s);
        continue;
      }
      if (s.state === "done") {
        doneAt.set(s.id, T);
        if (askSince >= 0 && !list.some((x) => x.state === "ask")) stopKnock();
        ch.set("happy");
        settle(2.6);
        say({ kind: "done", emoji: "✅", title: `${toolName(s.agent)} is done`, sub: s.project ? `${s.project} · your turn` : "Your turn", secs: 6 });
      } else if (s.state === "ask") asked(s);
      else if (was === "ask") {
        if (!list.some((x) => x.state === "ask")) stopKnock();
        hush("ask");
        ch.set(base());
      } else if (s.state === "working" && !bubble && !asleep) ch.set(base());
    }
  }
  function asked(s: Session) {
    wake();
    askSince = T;
    ch.set("ask");
    const a = s.ask;
    const what = a?.question || a?.what || "";
    const buttons: Btn[] | undefined =
      a?.card && !a.questions.length
        ? [
            { label: "Deny", run: () => answer(a.id, "deny") },
            { label: "Allow", main: true, run: () => answer(a.id, "allow") },
          ]
        : undefined;
    say({
      kind: "ask",
      emoji: "❓",
      title: `${toolName(s.agent)} needs you`,
      sub: a?.card ? (a.questions.length ? "Answer it on the notch" : what) : `${what ? what + " · " : ""}in the terminal`,
      buttons,
    });
  }
  function answer(id: number, d: "allow" | "deny") {
    agents.answer(id, d);
    stopKnock();
    hush("ask");
    ch.set("happy");
    settle(1.6);
    say({ kind: "said", emoji: d === "allow" ? "👍" : "✋", title: d === "allow" ? "Allowed" : "Denied", secs: 1.6 });
  }
  function stopKnock() {
    askSince = -1;
  }

  // ---------- breaks ----------
  function breakNudge() {
    ch.behave("stretch");
    say({
      kind: "break",
      emoji: "👀",
      title: "50 minutes of typing",
      sub: "Look away for 20 seconds. Your eyes will thank you.",
      buttons: [
        { label: "Later", run: () => ((streakFrom = T - BREAK_AFTER + 10 * 60), hush("break")) },
        { label: "Start 20 s", main: true, run: startTimer },
      ],
    });
  }
  function startTimer() {
    hush("break");
    timer = { t0: T, len: 20 };
    ch.set("sleep");
  }

  // ---------- the sim ----------
  function step() {
    T += DT;
    const rm = reduced;
    const sleepy = asleep ? 1 : 0;
    const bx = rm ? 0 : 10 * Math.sin(T * 0.37);
    const by = rm ? 0 : sleepy * 12 + 8 * Math.sin(T * (asleep ? 0.8 : 1.55));
    ox += (bx - ox) * (1 - Math.pow(0.05, DT));
    oy += (by - oy) * (1 - Math.pow(0.05, DT));
    // petting: hold still on Glow
    if (pet && !dragging && T - pet.t0 > 0.45) {
      if (!pet.on) {
        pet.on = true;
        ch.setEye("happy");
      }
      if (T - pet.last > 0.35) {
        pet.last = T;
        ch.emit("heart", 1, (Math.random() - 0.5) * 0.8, -1.05, { vy: -0.7, jx: 0.6, life: 1.3, size: 0.2 });
        ch.anim("blush", [
          [1, 200, out],
          [1, 500, lin],
          [0.4, 600, io],
        ]);
      }
    }
    // knock when a question waits too long
    if (askSince >= 0 && !away && T - askSince > KNOCK_AFTER) {
      knock = Math.min(1, knock + DT * 2);
      if (T - knockT > 0.55) {
        knockT = T;
        ch.squash(0.8);
        ch.kick(1);
        rings.push(T);
      }
    } else knock = Math.max(0, knock - DT * 2);
    rings = rings.filter((t) => T - t < 0.7);
    // break countdown
    if (timer && T - timer.t0 > timer.len) {
      timer = null;
      streakFrom = -1;
      ch.set("happy");
      settle(2);
      say({ kind: "said", emoji: "✨", title: "Nice. Back to it.", secs: 2.4 });
    }
    timerLeft = timer ? Math.ceil(timer.len - (T - timer.t0)) : 0;
    // dozes off when nothing happens
    const active = agents.list.some((s) => s.state === "working" || s.state === "ask") || np.playing || T - lastTyped < 30;
    if (active) {
      lastInput = Math.max(lastInput, T - DOZE_AFTER + 5);
      // Something started (a song, an agent): up with the notch's Glow.
      if (asleep && !away) wake();
    }
    if (!timer && !bubble && !pet && T - lastInput > DOZE_AFTER && !asleep) {
      asleep = true;
      ch.set("sleep");
    }
    if (bubble && T > bubble.until) bubble = null;
    if (pulling > 0) ch.bh = pulling;
    ch.update(DT);
  }

  const radius = () => R0 * (1 + 0.22 * knock);

  // ---------- drawing ----------
  let ctx: CanvasRenderingContext2D | null = null;
  let palette: number[][] = [[255, 122, 89], [123, 77, 255], [255, 211, 110]];
  const hex = (h: string) => {
    const v = parseInt(h.replace("#", "").padEnd(6, "0").slice(0, 6), 16) || 0;
    return [(v >> 16) & 255, (v >> 8) & 255, v & 255];
  };
  const rgba = (c: number[], a: number) => `rgba(${c[0] | 0},${c[1] | 0},${c[2] | 0},${Math.max(0, a)})`;

  function render() {
    if (!cv) return;
    ctx ??= cv.getContext("2d");
    const c = ctx!;
    const dpr = devicePixelRatio || 1;
    const W = cv.clientWidth;
    const H = cv.clientHeight;
    if (cv.width !== Math.round(W * dpr)) {
      cv.width = Math.round(W * dpr);
      cv.height = Math.round(H * dpr);
    }
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.globalAlpha = 1;
    c.clearRect(0, 0, W, H);
    const x = GX + ox;
    const y = GY + oy;
    const r = radius();
    c.translate(x, y);
    if (dockAt >= 0) {
      const u = cl((T - dockAt) / 0.7);
      c.globalAlpha = 1 - u * u * u;
      c.scale(1 - 0.8 * u * u * u, 1 - 0.8 * u * u * u);
    } else if (popAt >= 0) {
      const u = cl((T - popAt) / 0.35);
      c.globalAlpha = Math.min(1, u * 3);
      c.scale(0.4 + 0.6 * out(u), 0.4 + 0.6 * out(u));
    }
    // soft light under it (it floats)
    const g = c.createRadialGradient(0, r * 1.5, 0, 0, r * 1.5, r * 1.3);
    g.addColorStop(0, rgba(palette[0], 0.2));
    g.addColorStop(1, rgba(palette[0], 0));
    c.fillStyle = g;
    c.fillRect(-r * 3, 0, r * 6, r * 3);
    // knock ripples, as if on the glass
    for (const t of rings) {
      const u = (T - t) / 0.7;
      c.strokeStyle = rgba([255, 240, 220], 0.5 * (1 - u));
      c.lineWidth = 3 * (1 - u) + 1;
      c.beginPath();
      c.arc(0, 0, r * (1.2 + u * 1.3), 0, TAU);
      c.stroke();
    }
    // break countdown ring
    if (timer) {
      const u = cl((T - timer.t0) / timer.len);
      c.lineWidth = 5;
      c.strokeStyle = "rgba(255,255,255,.15)";
      c.beginPath();
      c.arc(0, 0, r * 1.75, 0, TAU);
      c.stroke();
      c.strokeStyle = rgba(palette[2], 0.9);
      c.beginPath();
      c.arc(0, 0, r * 1.75, -Math.PI / 2, -Math.PI / 2 + TAU * (1 - u));
      c.stroke();
    }
    drawMoons(c, r, false);
    c.save();
    c.scale(r, r);
    ch.draw(c, r * dpr);
    c.restore();
    drawMoons(c, r, true);
    c.setTransform(1, 0, 0, 1, 0, 0);
  }

  function drawMoons(c: CanvasRenderingContext2D, r: number, front: boolean) {
    const list = agents.list.filter((s) => s.state !== "done" || T - (doneAt.get(s.id) ?? -9) < 1.6);
    list.forEach((s, i) => {
      const ask = s.state === "ask";
      const done = s.state === "done";
      const speed = done ? 7 : ask ? 1.1 : s.state === "idle" ? 0.8 : 2.2;
      const th = (i / Math.max(1, list.length)) * TAU + T * speed;
      const z = Math.sin(th);
      if (z > 0 !== front) return;
      const mx = Math.cos(th) * r * 1.95;
      const my = r * 0.2 + z * r * 0.55;
      const mr = r * (0.2 + 0.04 * z);
      const col = ask ? "#ffb547" : done ? "#7ee2a8" : colorOf(s);
      const pulse = ask ? 1 + 0.25 * Math.sin(T * 8) : 1;
      const a = done ? cl(1.6 - (T - (doneAt.get(s.id) ?? T))) : 1;
      c.globalAlpha = a;
      const g = c.createRadialGradient(mx, my, 0, mx, my, mr * 2.4 * pulse);
      g.addColorStop(0, col + "88");
      g.addColorStop(1, col + "00");
      c.fillStyle = g;
      c.fillRect(mx - mr * 3, my - mr * 3, mr * 6, mr * 6);
      c.fillStyle = col;
      c.beginPath();
      c.arc(mx, my, mr, 0, TAU);
      c.fill();
      if (ask) {
        c.fillStyle = "#241400";
        c.font = `800 ${mr * 1.3}px "Segoe UI", sans-serif`;
        c.textAlign = "center";
        c.textBaseline = "middle";
        c.fillText("?", mx, my + 1);
      }
      c.globalAlpha = 1;
    });
  }

  // ---------- the clock: smooth while something moves, slow at rest ----------
  let reduced = false;
  let last = 0;
  let acc = 0;
  let tid: ReturnType<typeof setTimeout> | undefined;
  let rid: number | undefined;
  let drawn = 0;
  let hidden = false;
  // Awake, Glow runs at the screen's own pace (smooth, even when nothing is
  // touched: the bob never steps); asleep, never below 30 a second.
  function lively() {
    return dragging || pet !== null || knock > 0 || rings.length > 0 || timer !== null || pulling > 0 || T - lastInput < 3;
  }
  function busy() {
    return np.playing || bubble !== null || agents.list.some((s) => s.state === "working" || s.state === "ask");
  }
  function frame() {
    tid = undefined;
    rid = undefined;
    // Docked in the notch, or behind a full-screen app: nothing to draw.
    if (hidden || away) return;
    const now = performance.now();
    // Never faster than about 60 a second, even on a 144 Hz screen.
    if (now - drawn < 15 && !tid) {
      rid = requestAnimationFrame(frame);
      return;
    }
    drawn = now;
    acc += Math.min(0.25, (now - last) / 1000 || 0);
    last = now;
    while (acc >= DT) {
      acc -= DT;
      step();
    }
    render();
    sendRects();
    bubbleOn = Boolean(bubble);
    if (asleep && !lively() && !busy()) tid = setTimeout(frame, 33);
    else rid = requestAnimationFrame(frame);
  }
  function kick() {
    if (!tid && rid === undefined && !hidden) {
      last = performance.now();
      rid = requestAnimationFrame(frame);
    }
  }

  // ---------- what takes the mouse ----------
  let sent = "";
  function sendRects() {
    // Covers the whole bob, so it changes only when Glow grows or a bubble shows.
    const r = radius() * 1.25;
    const rects = [{ x: GX - r - 12, y: GY - r - 10, w: r * 2 + 24, h: r * 2 + 34 }];
    if (bubble && bubbleEl) {
      const b = bubbleEl.getBoundingClientRect();
      if (b.width) rects.push({ x: b.left, y: b.top, w: b.width, h: b.height });
    }
    const key = rects.map((q) => [q.x, q.y, q.w, q.h].map((v) => Math.round(v / 4)).join(",")).join(";");
    if (key === sent) return;
    sent = key;
    invoke("desk_rect", { rects, dpr: devicePixelRatio }).catch(() => {});
  }

  // ---------- pointer ----------
  const onGlow = (e: PointerEvent | MouseEvent) => Math.hypot(e.clientX - GX - ox, e.clientY - GY - oy) < radius() * 1.25;
  function down(e: PointerEvent) {
    wake();
    kick();
    if (e.button !== 0) return;
    if (!onGlow(e)) {
      // A tap on a bubble with nothing to answer puts it away.
      if (bubble && !bubble.buttons) bubble = null;
      return;
    }
    moved = false;
    pet = { t0: T, on: false, last: 0 };
    invoke("desk_grab").catch(() => {});
  }
  function up(e: PointerEvent) {
    const p = pet;
    pet = null;
    if (!p || dragging || moved) return;
    if (p.on) {
      ch.setEye("happy");
      setTimeout(() => ch.setEye("open"), 800);
      return;
    }
    const r = radius();
    ch.tap((e.clientX - GX - ox) / r, (e.clientY - GY - oy) / r);
  }
  function move(e: PointerEvent) {
    if (dragging) return;
    const r = radius();
    ch.cur = [(e.clientX - GX - ox) / r, (e.clientY - GY - oy) / r];
  }
  function dbl(e: MouseEvent) {
    if (!onGlow(e)) return;
    toNotch();
  }
  // Back into the notch (or, with the notch off, back to its spot).
  function toNotch() {
    invoke<boolean>("desk_dock")
      .then((ok) => {
        if (ok) return;
        say({ kind: "said", emoji: "🏠", title: "Back to my spot", secs: 1.4 });
        invoke("desk_home").catch(() => {});
      })
      .catch(() => {});
  }

  // Right-click on Glow: a few choices in its bubble.
  function menu(e: MouseEvent) {
    e.preventDefault();
    if (!onGlow(e)) return;
    wake();
    say({
      kind: "menu",
      emoji: "✨",
      title: "Glow",
      sub: "Turn it on again in the notch's menu or in Settings.",
      secs: 8,
      buttons: [
        { label: "Back into the notch", run: () => (hush(), toNotch()) },
        { label: "Back to my spot", run: () => (hush(), invoke("desk_home").catch(() => {})) },
        { label: "Put Glow away", main: true, run: () => invoke("notch_action", { id: "desk-glow" }).catch(() => {}) },
      ],
    });
    kick();
  }

  $effect(() => {
    const p = np.palette;
    setPalette(p[0], p[1] ?? p[0], p[2] ?? p[1] ?? p[0]);
    palette = [p[0], p[1] ?? p[0], p[2] ?? p[1] ?? p[0]].map((h) => hex(h ?? "#ff7a59"));
  });
  $effect(() => {
    watchAgents(agents.list);
    kick();
  });
  $effect(() => {
    void np.playing;
    if (!asleep && !timer && ch.st !== "ask" && ch.st !== "happy") ch.set(base());
  });

  function today() {
    return new Date().toDateString();
  }

  onMount(() => {
    np.start();
    const stopAgents = agents.start();
    const mq = matchMedia("(prefers-reduced-motion: reduce)");
    reduced = mq.matches;
    setReducedMotion(reduced);
    ch.set(base());
    const readSettings = (s: { deskBreaks?: boolean; typingPace?: boolean }) => {
      breaks = s.deskBreaks !== false;
      paceOn = Boolean(s.typingPace);
      if (!paceOn) pace = { ...pace, on: false };
    };
    invoke<{ deskBreaks?: boolean; typingPace?: boolean }>("get_settings").then(readSettings).catch(() => {});
    const saved = JSON.parse(localStorage.getItem("glowtune.pace") ?? "null") as { day: string; best: number } | null;
    pace.best = saved?.day === today() ? saved.best : 0;
    const offs = [
      listen<{ deskBreaks?: boolean; typingPace?: boolean }>("settings", (e) => readSettings(e.payload)),
      listen<{ away: boolean }>("desk-state", (e) => {
        const was = away;
        away = e.payload.away;
        if (away) {
          if (bubble?.kind !== "ask") bubble = null;
        } else if (was) {
          kick();
        }
        if (!away && was && held.length) {
          const h = held.splice(0).slice(-3);
          setTimeout(() => {
            ch.set("happy");
            settle(2.4);
            say({ kind: "done", emoji: "📺", title: "While you watched", sub: h.join(" · "), secs: 7 });
            kick();
          }, 700);
        }
      }),
      listen<{ on: boolean; speed: number }>("desk-drag", (e) => {
        dragging = e.payload.on;
        if (dragging) {
          moved = true;
          if (pet) pet = null;
          ch.setEye("wide");
        } else {
          ch.squash(0.9);
          ch.kick(2);
          ch.setEye("happy");
          setTimeout(() => ch.setEye("open"), 1200);
        }
        kick();
      }),
      listen("desk-dock", () => {
        bubble = null;
        popAt = -1;
        dockAt = T;
        ch.setEye("happy");
        kick();
      }),
      listen("desk-undock", () => {
        dockAt = -1;
        popAt = T;
        ch.squash(1);
        ch.setEye("wide");
        wake();
        kick();
      }),
      // Shaken or thrown hard: wide eyes, a "!" and a jump.
      listen("desk-scare", () => {
        if (timer) return;
        wake();
        ch.set("alert");
        ch.squash(0.8);
        ch.kick(2);
        settle(1.8);
        kick();
      }),
      listen("desk-bump", () => {
        ch.squash(0.5);
        ch.kick(1.5);
      }),
      listen<{ n2: number; n8: number }>("desk-keys", (e) => {
        if (!paceOn) return;
        const { n2, n8 } = e.payload;
        const wpm = Math.round((n8 / 5) * 7.5);
        let best = pace.best;
        if (wpm > best && n8 > 30) {
          best = wpm;
          localStorage.setItem("glowtune.pace", JSON.stringify({ day: today(), best }));
        }
        pace = { wpm, best, on: n2 > 0 && n8 > 12 };
        if (n2 > 0) {
          if (T - lastTyped > 5 * 60 || streakFrom < 0) streakFrom = T;
          lastTyped = T;
          wake();
          if (breaks && !timer && bubble?.kind !== "break" && T - streakFrom > BREAK_AFTER) breakNudge();
        }
        if (pace.on && wpm >= 80 && T > hypeUntil && ch.st !== "ask" && !asleep) {
          hypeUntil = T + 10;
          ch.set("happy");
          settle(2.5);
        }
        kick();
      }),
      // What's dropped on Glow goes to the notch, which keeps it in its Files tab.
      // Our own drop handler's events (the browser's own one turns files away).
      onFileDrag((p) => {
        wake();
        if (p.type === "enter") {
          pulling = 0.75;
          ch.set("pull");
        } else if (p.type === "leave") {
          pulling = 0;
          ch.bh = 0;
          ch.set("confused");
          settle(1.4);
        } else if (p.type === "drop" && !p.paths.length) {
          pulling = 0;
          ch.bh = 0;
          ch.set("confused");
          settle(1.4);
        } else if (p.type === "drop") {
          pulling = 0;
          ch.bh = 0;
          ch.squash(1);
          ch.kick(3);
          ch.set("happy");
          settle(2);
          invoke<boolean>("desk_drop", { paths: p.paths })
            .then((ok) =>
              say(
                ok
                  ? { kind: "said", emoji: "📥", title: "Sent up to the notch", secs: 2 }
                  : { kind: "said", emoji: "💡", title: "Turn the notch on", sub: "The notch keeps what you drop on me. Turn it on in Settings → Notch.", secs: 5 },
              ),
            )
            .catch(() => {});
        }
        kick();
      }),
    ];
    const vis = () => {
      hidden = document.hidden;
      if (!hidden) kick();
    };
    document.addEventListener("visibilitychange", vis);
    kick();
    return () => {
      stopAgents();
      clearTimeout(tid);
      if (rid !== undefined) cancelAnimationFrame(rid);
      document.removeEventListener("visibilitychange", vis);
      offs.forEach((o) => o.then((f) => f()));
    };
  });
</script>

<svelte:head><title>Glowtune Glow</title></svelte:head>

<!-- The pointer handlers drive Glow (drag, pet, tap); the bubble's buttons are real buttons. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<main onpointerdown={down} onpointerup={up} onpointermove={move} ondblclick={dbl} oncontextmenu={menu} onpointerleave={() => (ch.cur = null)}>
  <canvas bind:this={cv} aria-hidden="true"></canvas>
  {#if bubble}
    <div class="bubble" class:on={bubbleOn} bind:this={bubbleEl} role="status" style:bottom="{400 - GY + R0 * 1.45 + 8}px">
      <span class="em" aria-hidden="true">{bubble.emoji}</span>
      <div>
        <b>{bubble.title}</b>
        {#if bubble.sub}<small>{bubble.sub}</small>{/if}
        {#if bubble.buttons}
          <div class="acts">
            {#each bubble.buttons as b (b.label)}
              <button class:main={b.main} onpointerdown={(e) => e.stopPropagation()} onclick={b.run}>{b.label}</button>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  {/if}
  {#if timer}
    <div class="count" style:top="{GY - R0 * 2.2}px">{timerLeft} s</div>
  {/if}
  <div class="pace" class:on={pace.on && paceOn} style:top="{GY + R0 * 1.5}px" aria-hidden={!pace.on}>
    {pace.wpm} <span>wpm</span>{pace.wpm >= 100 ? " 🔥" : ""}{#if pace.best}<span> · best {pace.best}</span>{/if}
  </div>
</main>

<style>
  :global(html),
  :global(body) {
    background: transparent !important;
    overflow: hidden;
    margin: 0;
  }
  main {
    position: relative;
    width: 100vw;
    height: 100vh;
    color: #f4f1fb;
    font: 13px/1.35 "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif;
    user-select: none;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .bubble {
    position: absolute;
    left: 50%;
    transform: translate(-50%, 6px) scale(0.96);
    transform-origin: 50% 100%;
    width: max-content;
    max-width: 300px;
    box-sizing: border-box;
    display: flex;
    gap: 9px;
    align-items: flex-start;
    padding: 10px 13px;
    border-radius: 16px;
    background: rgba(18, 16, 26, 0.94);
    box-shadow:
      0 10px 28px rgba(0, 0, 0, 0.4),
      inset 0 0 0 1px rgba(255, 255, 255, 0.08);
    opacity: 0;
    transition:
      opacity 0.25s,
      transform 0.35s cubic-bezier(0.32, 1.3, 0.42, 1);
  }
  .bubble.on {
    opacity: 1;
    transform: translate(-50%, 0) scale(1);
  }
  .bubble::after {
    content: "";
    position: absolute;
    left: 50%;
    bottom: -6px;
    width: 12px;
    height: 12px;
    background: rgba(18, 16, 26, 0.94);
    transform: translateX(-50%) rotate(45deg);
    border-radius: 2px;
  }
  .em {
    font-size: 18px;
    line-height: 1.2;
  }
  .bubble b {
    display: block;
    font-weight: 600;
  }
  .bubble small {
    display: block;
    color: rgba(244, 241, 251, 0.6);
    font-size: 12px;
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .acts {
    display: flex;
    gap: 6px;
    margin-top: 7px;
  }
  .acts button {
    font: inherit;
    font-size: 12.5px;
    color: inherit;
    border: 0;
    border-radius: 99px;
    padding: 4px 12px;
    background: rgba(255, 255, 255, 0.1);
    cursor: pointer;
  }
  .acts button.main {
    background: rgba(255, 255, 255, 0.92);
    color: #0b0a10;
    font-weight: 600;
  }
  .acts button:focus-visible {
    outline: 2px solid rgba(255, 255, 255, 0.7);
    outline-offset: 2px;
  }
  .count {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    font-weight: 600;
    font-size: 16px;
    text-shadow: 0 1px 6px rgba(0, 0, 0, 0.6);
  }
  .pace {
    position: absolute;
    left: 50%;
    transform: translate(-50%, 4px);
    padding: 3px 11px;
    border-radius: 99px;
    background: rgba(18, 16, 26, 0.86);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    opacity: 0;
    transition:
      opacity 0.4s,
      transform 0.4s;
  }
  .pace.on {
    opacity: 1;
    transform: translate(-50%, 0);
  }
  .pace span {
    font-weight: 400;
    color: rgba(244, 241, 251, 0.6);
  }
  @media (prefers-reduced-motion: reduce) {
    .bubble,
    .pace {
      transition: opacity 0.2s;
    }
  }
</style>
