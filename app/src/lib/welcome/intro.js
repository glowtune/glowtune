// @ts-nocheck
// The welcome intro and the hands-on tutorial (first start, and Settings → About).
// Generated from new update plan/mockups/intro-launch.html by the port script;
// edit the mockup, then port again. Every picture is a function of the time and
// of the tutorial clicks, so `/welcome#t=12.5` shows that moment frozen.

export const MARKUP = String.raw`<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs id="filters"></defs></svg>

<div id="stage">
  <div class="a wash" id="washA"></div>
  <div class="a wash" id="washB"></div>
  <div class="a wash" id="washC"></div>
  <div id="words"></div>

  <div id="ui">
  <div class="a" id="card">
    <div class="seed"></div>
    <div class="art"><svg viewBox="0 0 128 128" aria-hidden="true">
      <defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#163238"/><stop offset=".62" stop-color="#d9824a"/><stop offset="1" stop-color="#f0a85c"/></linearGradient></defs>
      <rect width="128" height="128" fill="url(#sky)"/>
      <circle cx="64" cy="74" r="30" fill="#ffbe6a"/>
      <path d="M0 92 L26 70 L44 84 L66 62 L92 86 L108 74 L128 90 L128 128 L0 128Z" fill="#12262a"/>
      <path d="M0 106 L30 92 L58 104 L86 90 L128 108 L128 128 L0 128Z" fill="#0b1a1d"/>
    </svg></div>
    <div class="title">After the rain</div>
    <div class="artist">Night Signal</div>
    <div class="bar"><i></i></div>
    <div class="play">
      <svg class="pi" viewBox="0 0 24 24"><path d="M7 4.5v15l13-7.5z" fill="#11140a"/></svg>
      <svg class="pa" viewBox="0 0 24 24"><rect x="5.5" y="4" width="4.5" height="16" rx="1.4" fill="#11140a"/><rect x="14" y="4" width="4.5" height="16" rx="1.4" fill="#11140a"/></svg>
    </div>
  </div>

  <div class="a chip" id="chipGlow" style="width:172px"><div class="toggle"><div class="on"></div><b></b></div>Glow</div>
  <div class="a chip" id="chipLyrics"><svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 7h16M4 12h11M4 17h7"/></svg>Lyrics</div>
  <div class="a chip" id="chipScene"><svg class="ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><rect x="3" y="4" width="18" height="13" rx="2"/><path d="M8 21h8"/></svg>Scene</div>

  <div class="a ripple" id="ripple"></div>
  <svg class="a cursor" id="cursor" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 2.5l14 10.2-6.1 1.1 3.6 6.9-2.7 1.4-3.6-6.9L5.6 19.6z" fill="#fff" stroke="#111" stroke-width="1.2" stroke-linejoin="round"/></svg>
  </div>

  <div class="a" id="wall"></div>

  <div id="cards"></div>

  <div class="a" id="screen">
    <div class="wall"></div>
    <div class="clock">9<span class="colon">:</span>24</div>
    <div class="day">Thursday</div>
    <div class="sart"><svg viewBox="0 0 128 128" aria-hidden="true">
      <defs><linearGradient id="sky2" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#163238"/><stop offset=".62" stop-color="#d9824a"/><stop offset="1" stop-color="#f0a85c"/></linearGradient></defs>
      <rect width="128" height="128" fill="url(#sky2)"/>
      <circle cx="64" cy="74" r="30" fill="#ffbe6a"/>
      <path d="M0 92 L26 70 L44 84 L66 62 L92 86 L108 74 L128 90 L128 128 L0 128Z" fill="#12262a"/>
      <path d="M0 106 L30 92 L58 104 L86 90 L128 108 L128 128 L0 128Z" fill="#0b1a1d"/>
    </svg></div>
    <div class="stitle">After the rain</div>
    <div class="sartist">Night Signal</div>
    <div class="dock"><i></i><i></i><i style="background:var(--lime)"></i><i></i><i></i><i></i></div>
    <div class="band sband"></div>
    <div class="lyr">
      <div class="ln prev">Rain still on the glass</div>
      <div class="ln main"><span class="kw">Amber</span><span class="kw">on</span><span class="kw">the</span><span class="kw">windowsill</span></div>
      <div class="ln next">Slow light coming home</div>
    </div>
    <div class="frame"></div>
  </div>

  <div class="a" id="styles"><div class="hi"></div><div class="lab" style="left:7px;width:130px">Rise</div><div class="lab" style="left:146px;width:180px">Karaoke</div><div class="lab" style="left:334px;width:140px">Stars</div></div>
  <div class="a ripple" id="ripple2"></div>
  <svg class="a cursor" id="cursor2" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 2.5l14 10.2-6.1 1.1 3.6 6.9-2.7 1.4-3.6-6.9L5.6 19.6z" fill="#fff" stroke="#111" stroke-width="1.2" stroke-linejoin="round"/></svg>

  <canvas id="fx"></canvas>
  <div class="a" id="logoBig"><img src="/welcome-logo.png" alt=""></div>

  <!-- Walkthrough -->
  <div class="a" id="taskbar">
    <div class="apps"><i></i><i></i><i></i><i></i><i></i><i></i></div>
    <svg class="tic" style="left:1589px" viewBox="0 0 24 24"><path d="M6 15l6-6 6 6"/></svg>
    <svg class="tic" style="left:1627px" viewBox="0 0 24 24"><path d="M3 9.5a13 13 0 0 1 18 0M6.5 13a8 8 0 0 1 11 0M10 16.5a3 3 0 0 1 4 0"/></svg>
    <svg class="tic" style="left:1665px" viewBox="0 0 24 24"><path d="M4 9.5h3.5L12 6v12l-4.5-3.5H4zM15.5 9.5a3.5 3.5 0 0 1 0 5M18 7a7 7 0 0 1 0 10"/></svg>
    <button id="trayG" style="left:1702px" aria-label="Glowtune"><img src="/welcome-logo.png" alt=""></button>
    <div class="clk" style="left:1790px">9:24<span>Thursday</span></div>
  </div>
  <div class="a" id="menu" role="menu">
    <button class="mi" role="menuitem">Show player</button>
    <button class="mi" role="menuitem">Open service<span class="arr">›</span></button>
    <button class="mi" role="menuitemcheckbox" id="miScene"><svg class="ck" viewBox="0 0 24 24"><path d="M4 12.5l5 5L20 6.5"/></svg>Desktop scene</button>
    <button class="mi" role="menuitemcheckbox"><svg class="ck" viewBox="0 0 24 24"><path d="M4 12.5l5 5L20 6.5"/></svg>Lyrics on desktop</button>
    <button class="mi" role="menuitem">Move desktop lyrics</button>
    <button class="mi" role="menuitem">Sleep timer<span class="arr">›</span></button>
    <button class="mi" role="menuitem" id="miSettings">Settings</button>
    <hr>
    <button class="mi" role="menuitem">Quit Glowtune</button>
  </div>
  <div class="a" id="settings"><div class="inner">
    <nav class="side">
      <p class="brand">Glowtune</p>
      <h1>Settings</h1>
      <div class="find"><svg class="si" viewBox="0 0 24 24"><path d="M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM15.5 15.5 20 20"/></svg>Search settings</div>
      <ul id="sideList"></ul>
    </nav>
    <section class="content">
      <div class="pane" id="paneLyrics">
      <h2>Lyrics</h2>
      <div class="scard">
        <div class="srow"><div><h3>Lyrics on desktop</h3><p class="hint">Synced lyrics found for this song.</p></div><button class="sw" id="swLyr" aria-label="Lyrics on desktop"><i></i><b></b></button></div>
        <div class="srow"><div><h3>Desktop look</h3><p class="hint">How the floating lyrics move.</p></div><div class="seg"><span>Rise</span><span>Karaoke</span><span class="on">Stars</span></div></div>
        <div class="srow"><div><h3>Size</h3><p class="hint">Bigger or smaller lyrics.</p></div><div class="slider"><i></i></div></div>
      </div>
      <div class="scard">
        <div class="srow"><div><h3>Show over full-screen games</h3><p class="hint">Keep lyrics on top while you play.</p></div><div class="sw"><i></i><b></b></div></div>
      </div>
      </div>
      <div class="pane" id="paneSvc">
      <h2>Services</h2>
      <div class="scard" style="padding:18px 22px">
        <h3>Your music services</h3>
        <p class="hint">Sign in once inside Glowtune; each service remembers you.</p>
        <ul class="svcs" id="svcList"></ul>
      </div>
      <div class="scard">
        <div class="srow"><div><h3>Block ads and trackers</h3><p class="hint">In the service windows.</p></div><div class="sw"><i></i><b></b></div></div>
      </div>
      </div>
      <div class="pane" id="paneGlow">
      <h2>Edge glow</h2>
      <div class="scard">
        <div class="srow"><div><h3>Edge glow</h3><p class="hint">Light around your screens in the album's colors. Its look comes from the theme.</p></div><button class="sw" id="swGlow" aria-label="Edge glow"><i></i><b></b></button></div>
      </div>
      <div class="scard" id="glowMore">
        <div class="srow"><div><h3>Hide over fullscreen apps and games</h3><p class="hint">The glow steps aside while you play.</p></div><div class="sw"><i></i><b></b></div></div>
      </div>
      </div>
      <div class="pane" id="paneThemes">
      <h2>Themes</h2>
      <div class="tgrid" id="tgrid"></div>
      <p class="hint" style="margin-top:14px">Make your own in the theme editor, or get more from the Store.</p>
      </div>
    </section>
  </div></div>
  <div class="a" id="svcwin"><div class="inner">
    <div class="tbar"><img src="/welcome-logo.png" alt=""><b id="svcName">Spotify</b><span>inside Glowtune</span><i></i><i></i><i></i></div>
    <div class="page">
      <div class="nav"><i style="width:70%"></i><i></i><i style="width:55%"></i><i style="width:80%"></i><i style="width:60%"></i></div>
      <div class="main">
        <div class="signed"><svg viewBox="0 0 24 24"><path d="M4 12.5l5 5L20 6.5"/></svg>Signed in. Glowtune remembers you.</div>
        <div class="hero"></div>
        <div class="trk" id="trk0"><span class="tart"></span><div><b>After the rain</b><em>Night Signal</em></div><button id="svcPlay" aria-label="Play After the rain"><svg class="pi" viewBox="0 0 24 24"><path d="M7 4.5v15l13-7.5z"/></svg><svg class="pa" viewBox="0 0 24 24"><rect x="5.5" y="4" width="4.5" height="16" rx="1.4"/><rect x="14" y="4" width="4.5" height="16" rx="1.4"/></svg></button></div>
        <div class="trk sk"><span class="tart"></span><div><i style="width:150px"></i><i style="width:90px"></i></div></div>
        <div class="trk sk"><span class="tart"></span><div><i style="width:120px"></i><i style="width:110px"></i></div></div>
      </div>
    </div>
  </div></div>
  <div class="a" id="toast"><span class="tart" id="toastArt"></span><div><b id="toastTitle">After the rain</b><em id="toastSub">Night Signal, on Spotify</em><small>Glowtune is following it.</small></div></div>
  <div class="a" id="flyr" aria-hidden="true"></div>
  <div class="a" id="hole"></div>
  <div class="a tring" id="tring"></div>
  <div class="a tring" id="tping"></div>
  <div class="a" id="coach" aria-live="polite"></div>
  <div class="a ripple" id="gripple"></div>
  <svg class="a cursor" id="ghost" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 2.5l14 10.2-6.1 1.1 3.6 6.9-2.7 1.4-3.6-6.9L5.6 19.6z" stroke-width="1.2" stroke-linejoin="round"/></svg>
</div>

<div id="ring"></div>
<div id="edge"><div class="soft"><div class="band"></div></div><div class="core"><div class="band"></div></div></div>

<button id="skip">Skip intro (Esc)</button>
<div id="hold"><button class="btn main" id="go">Let's set it up</button><button class="btn" id="replay">Watch again</button><button class="btn" id="later">Not now</button></div>
<div id="gate" role="button" tabindex="0" aria-label="Play the Glowtune intro"><div><img src="/welcome-logo.png" alt="">Click to start, sound on</div></div>`;

/**
 * bridge: { real, openService(id), toFront(), onPlaying(cb(track)), finish(choices) }
 * Without a bridge it runs as the preview (made-up service window, no settings).
 */
export function startIntro(bridge) {
  "use strict";
  bridge = bridge || { real: false };
  const REAL = !!bridge.real;


// ── Helpers ─────────────────────────────────────────────────────────
// Every picture is a pure function of the time t (seconds) and of the
// walkthrough clicks W (each stored as the t it happened), so #t=12.5
// renders exactly that moment and the music can't drag the picture.
const $ = (s) => document.querySelector(s);
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const lerp = (a, b, p) => a + (b - a) * p;
const seg = (t, a, b) => (a === Infinity ? 0 : clamp((t - a) / (b - a)));
const easeIO = (p) => (p < 0.5 ? 4 * p * p * p : 1 - Math.pow(-2 * p + 2, 3) / 2);
const easeOut = (p) => 1 - Math.pow(1 - p, 3);
const easeIn = (p) => p * p * p;
const bump = (t, c, w = 0.06) => Math.exp(-(((t - c) / w) ** 2));
const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
function mulberry32(a) { return () => { a |= 0; a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }

// Damped spring from 0 to 1 (closed form, so it is exact at any t). f in Hz, z = damping.
function spring(t, { f = 2.2, z = 0.55 } = {}) {
  if (t <= 0) return 0;
  if (reduce) z = Math.max(z, 0.95);
  const w = 2 * Math.PI * f, wd = w * Math.sqrt(1 - z * z);
  return 1 - Math.exp(-z * w * t) * (Math.cos(wd * t) + ((z * w) / wd) * Math.sin(wd * t));
}
const POP = { f: 2.3, z: 0.52 }, SOFT = { f: 1.5, z: 0.72 }, SNAP = { f: 3, z: 0.6 };

const BPM = 120, BEAT = 60 / BPM;
const DROP = 6.0; // the cursor presses play: the beat starts here
const BREAK = [25.75, 26.5]; // drums drop out before the logo
const kickEnv = (t) => (t < DROP || (t >= BREAK[0] && t < BREAK[1]) ? 0 : Math.exp(-((t - DROP) % BEAT) * 9));

// ── Timeline (seconds) ──────────────────────────────────────────────
const GLOW_AT = 8.3;      // the cursor presses the Glow toggle
const LYR_IN = 11.5;      // lyrics come in
const KARA = [12.0, 12.5, 12.75, 13.0], KARA_D = [0.4, 0.22, 0.22, 0.55];
const PILLS_IN = 13.25, STARS_AT = 14.5;
const PULL = 15.9;        // camera pulls back: the lyrics were on a desktop
const TILT = 16.4;
const SCN_OUT = 20.0, CAR0 = 20.4; // the screen becomes the first feature card
const STEPS = [22.0, 23.0, 23.5, 24.0, 24.5, 25.0];
const COLLAPSE = 25.75, FLASH = 26.5, FLASH_Y = 450;
const END = 29.5;

// Walkthrough clicks: { go, tray1, scene, tray2, settings, miss } → t
let W = {};
const ev = (k) => W[k] ?? Infinity;

// ── Actors: an element + a function of t that returns its state ─────
// state: { x, y (centre, stage px), s, sx, sy, r, rx, ry, o, b (blur px), w, h, rad, fx(el) }
const actors = [];
let filterN = 0;
function actor(el, f, opt = {}) {
  const a = { el, f, mb: opt.mb !== false, display: opt.display || "block", fid: null, blurNode: null };
  actors.push(a);
  return a;
}
function blurFilter(a) {
  if (a.fid) return;
  a.fid = "mb" + filterN++;
  const NS = "http://www.w3.org/2000/svg";
  const fl = document.createElementNS(NS, "filter");
  fl.setAttribute("id", a.fid);
  for (const [k, v] of [["x", "-50%"], ["y", "-50%"], ["width", "200%"], ["height", "200%"], ["color-interpolation-filters", "sRGB"]]) fl.setAttribute(k, v);
  a.blurNode = document.createElementNS(NS, "feGaussianBlur");
  fl.append(a.blurNode);
  $("#filters").append(fl);
}
function apply(a, t) {
  const s = a.f(t);
  const st = a.el.style;
  if (!s || s.o <= 0.001) { st.display = "none"; return; }
  st.display = a.display;
  if (s.w != null) st.width = s.w + "px";
  if (s.h != null) st.height = s.h + "px";
  if (s.rad != null) st.borderRadius = s.rad + "px";
  const sx = (s.sx ?? 1) * (s.s ?? 1), sy = (s.sy ?? 1) * (s.s ?? 1);
  const r3 = s.rx || s.ry ? ` perspective(2400px) rotateX(${s.rx || 0}deg) rotateY(${s.ry || 0}deg)` : "";
  st.transform = `translate(${s.x}px,${s.y}px) translate(-50%,-50%)${r3} rotate(${s.r || 0}deg) scale(${sx},${sy})`;
  st.opacity = clamp(s.o ?? 1);
  // Directional motion blur from the velocity over one frame, plus any focus blur.
  let bx = s.b || 0, by = s.b || 0;
  if (a.mb && !reduce) {
    const p = a.f(t - 1 / 60);
    if (p) {
      const k = 0.55;
      bx = Math.hypot(bx, Math.min(60, Math.abs(s.x - p.x) * k));
      by = Math.hypot(by, Math.min(60, Math.abs(s.y - p.y) * k));
    }
  }
  if (bx > 0.25 || by > 0.25) {
    blurFilter(a);
    a.blurNode.setAttribute("stdDeviation", `${bx.toFixed(2)} ${by.toFixed(2)}`);
    st.filter = `url(#${a.fid})`;
  } else st.filter = "none";
  if (s.fx) s.fx(a.el, t);
}

// ── Word lines: words blur in on time and the line reflows around them ─
// words: [{ t, text, cls }], out(t, state, i) can bend states for an exit.
const lines = [];
function wordLine({ words, y, size, out, cx = 960 }) {
  const host = $("#words");
  const els = words.map((w) => {
    const e = document.createElement("div");
    e.className = "a word " + (w.cls || "");
    e.style.fontSize = size + "px";
    e.textContent = w.text;
    host.append(e);
    return e;
  });
  const line = { words, els, widths: [], gap: size * 0.26 };
  line.measure = () => { line.widths = els.map((e) => { e.style.display = "block"; const w = e.getBoundingClientRect().width / stageK; e.style.display = "none"; return w; }); };
  els.forEach((el, i) => actor(el, (t) => {
    if (t < words[i].t) return null;
    const g = words.map((w) => clamp(spring(t - w.t, SOFT), 0, 1.06));
    const slots = line.widths.map((w, j) => (w + line.gap) * g[j]);
    const total = slots.reduce((s, v) => s + v, 0) - line.gap * g[lastIn(t)];
    let left = cx - total / 2;
    for (let j = 0; j < i; j++) left += slots[j];
    const lt = t - words[i].t;
    let st = {
      x: left + line.widths[i] / 2,
      y: y + (1 - spring(lt, POP)) * size * 0.45,
      s: lerp(0.9, 1, clamp(spring(lt, POP), 0, 1.2)),
      o: seg(lt, 0, 0.22),
      b: lerp(16, 0, easeOut(seg(lt, 0, 0.42))),
    };
    if (out) st = out(t, st, i);
    return st;
  }));
  function lastIn(t) { let k = 0; words.forEach((w, j) => { if (t >= w.t) k = j; }); return k; }
  lines.push(line);
  return line;
}

// ── Stage scale (1920×1080 design, fitted to the window) ─────────────
let stageK = 1, fxK = 1;
const cvs = $("#fx"), ctx = cvs.getContext("2d");
function fit() {
  stageK = Math.min(innerWidth / 1920, innerHeight / 1080);
  $("#stage").style.transform = `translate(-50%,-50%) scale(${stageK})`;
  fxK = Math.min(2, stageK * (devicePixelRatio || 1));
  cvs.width = Math.round(1920 * fxK); cvs.height = Math.round(1080 * fxK);
}
const UI_S = 1.3; // #ui layer scale
const toView = (x, y) => [innerWidth / 2 + (x - 960) * stageK * UI_S, innerHeight / 2 + (y - 540) * stageK * UI_S];

// ── Shot 1 (0 – 4.1 s): "Your music, in a new light." ───────────────
const L1 = wordLine({
  size: 112, y: 540,
  words: [
    { t: 0.4, text: "Your" }, { t: 0.9, text: "music," },
    { t: 1.7, text: "in" }, { t: 1.95, text: "a" }, { t: 2.2, text: "new" }, { t: 2.7, text: "light.", cls: "hot" },
  ],
  // 3.45 – 4.05: the words fall into one point, which becomes the card.
  out: (t, st) => {
    const c = easeIn(seg(t, 3.45, 4.0));
    if (c <= 0) return st;
    return { ...st, x: lerp(st.x, 960, c), y: lerp(st.y, 540, c), s: st.s * (1 - 0.85 * c), o: st.o * (1 - seg(t, 3.75, 4.0)) };
  },
});

// Washes: amber blooms on "light.", teal arrives with the card, violet with the stars.
const walkDim = (t) => 1 - 0.7 * seg(t, ev("go"), ev("go") + 1);
actor($("#washA"), (t) => {
  const p = easeOut(seg(t, 2.6, 3.6));
  const beat = kickEnv(t) * 0.12;
  return { x: lerp(960, 760, seg(t, 4, 7)) + Math.sin(t * 0.4) * 40, y: 560 + Math.cos(t * 0.33) * 30, s: lerp(0.6, 1, p) + beat, o: p * lerp(0.85, 0.6, seg(t, 4, 6)) * (1 - 0.5 * seg(t, 9.0, 9.6)) * walkDim(t) };
}, { mb: false });
actor($("#washB"), (t) => {
  const p = easeOut(seg(t, 4.2, 5.6));
  return { x: lerp(1200, 1260, seg(t, 4, 10)) + Math.cos(t * 0.37) * 50, y: 520 + Math.sin(t * 0.3) * 40, s: lerp(0.7, 1, p) + kickEnv(t) * 0.08, o: p * 0.75 * (1 - 0.5 * seg(t, 9.0, 9.6)) * walkDim(t) };
}, { mb: false });
actor($("#washC"), (t) => {
  const p = easeOut(seg(t, STARS_AT, STARS_AT + 1));
  if (p <= 0) return null;
  return { x: 980 + Math.sin(t * 0.5) * 60, y: 520 + Math.cos(t * 0.4) * 30, s: lerp(0.6, 1.05, p) + kickEnv(t) * 0.06, o: p * 0.7 * (1 - 0.6 * seg(t, 17, 19)) * walkDim(t) };
}, { mb: false });

// ── Shot 2 (3.85 – 7 s): the point opens into the now-playing card ───
const CARD_W = 760, CARD_H = 168;
const cardY = (t) => lerp(540, 452, spring(t - 6.9, SOFT));
const cardOut = (t) => easeIO(seg(t, 9.0, 9.5));
actor($("#card"), (t) => {
  if (t < 3.85 || t > 9.6) return null;
  const seed = spring(t - 3.85, SNAP);
  const p = spring(t - 4.25, { f: 1.7, z: 0.62 });
  const pulse = kickEnv(t) * 0.012;
  const out = cardOut(t);
  return {
    x: 960, y: cardY(t) + out * 50,
    w: lerp(24, CARD_W, clamp(p, 0, 1.2)), h: lerp(24, CARD_H, clamp(p, 0, 1.2)), rad: lerp(12, 30, clamp(p)),
    s: (t < 4.25 ? seed : 1) * (1 + pulse) * (1 - 0.08 * out),
    o: 1 - out, b: out * 12,
    fx: cardInside,
  };
});
const cq = (s) => $("#card " + s);
function cardInside(el, t) {
  const show = (sel, at, dy = 14) => {
    const lt = t - at, e = cq(sel);
    e.style.opacity = seg(lt, 0, 0.25);
    e.style.transform = `translateY(${(1 - spring(lt, POP)) * dy}px)`;
    e.style.filter = lt < 0.4 ? `blur(${lerp(8, 0, easeOut(seg(lt, 0, 0.4)))}px)` : "none";
  };
  cq(".seed").style.opacity = 1 - seg(t, 4.25, 4.55);
  show(".art", 4.5, 24); show(".title", 4.62); show(".artist", 4.72); show(".bar", 4.8, 8); show(".play", 4.88, 20);
  const a = cq(".art");
  a.style.transform += ` scale(${1 + kickEnv(t) * 0.025})`;
  a.style.boxShadow = `0 10px ${40 + kickEnv(t) * 40}px rgba(255,140,60,${0.35 + kickEnv(t) * 0.3})`;
  cq(".bar i").style.width = (18 + Math.max(0, t - DROP) * 1.6) + "%";
  // The play button is pressed at DROP: ▶ turns into ❚❚ with a pop.
  const pr = 1 - 0.12 * bump(t, DROP, 0.05);
  const pop = t >= DROP ? spring(t - DROP, POP) : 0;
  cq(".play").style.transform += ` scale(${pr * (t >= DROP ? lerp(0.9, 1, clamp(pop, 0, 1.2)) : 1)})`;
  cq(".pi").style.opacity = t < DROP ? 1 : 0;
  cq(".pa").style.opacity = t < DROP ? 0 : 1;
}

// ── Shot 3 (6.9 – 9.5 s): Glow, Lyrics, Scene; the cursor turns on Glow ─
const CHIPS = [["#chipGlow", 720, 6.98], ["#chipLyrics", 960, 7.08], ["#chipScene", 1182, 7.18]];
const CHIP_Y = 650;
for (const [id, x, at] of CHIPS) actor($(id), (t) => {
  if (t < at || t > 9.6) return null;
  const p = spring(t - at, POP), out = cardOut(t);
  return { x, y: CHIP_Y + (1 - p) * 60 + out * 60, s: lerp(0.85, 1, clamp(p, 0, 1.2)) * (1 - 0.08 * out), o: seg(t, at, at + 0.2) * (1 - out), b: lerp(10, 0, easeOut(seg(t, at, at + 0.4))) + out * 12 };
}, { display: "flex" });
const TOGGLE = { x: 720 - 86 + 20 + 26, y: CHIP_Y }; // centre of the toggle inside the Glow chip
function toggleFx(t) {
  const p = clamp(spring(t - GLOW_AT, SNAP), 0, 1.1);
  $("#chipGlow .toggle b").style.transform = `translateX(${p * 22}px)`;
  $("#chipGlow .toggle .on").style.opacity = seg(t, GLOW_AT, GLOW_AT + 0.12);
}

// ── Cursor ──────────────────────────────────────────────────────────
// Moves on gentle arcs between targets and presses at each click time.
const PLAY_BTN = { x: 960 + CARD_W / 2 - 58, y: 540 };
const PATH = [
  { t: 5.0, x: 1560, y: 930 },
  { t: 5.85, x: PLAY_BTN.x, y: PLAY_BTN.y, click: DROP },
  { t: 7.45, x: PLAY_BTN.x, y: PLAY_BTN.y - 88 }, // rides up with the card
  { t: 8.15, x: TOGGLE.x, y: TOGGLE.y, click: GLOW_AT },
];
const arc = (a, b, p) => {
  const nx = -(b.y - a.y), ny = b.x - a.x, bow = Math.sin(p * Math.PI) * 0.12;
  return { x: lerp(a.x, b.x, p) + nx * bow, y: lerp(a.y, b.y, p) + ny * bow };
};
function cursorAt(t) {
  if (t < PATH[0].t || t > 9.3) return null;
  let x = PATH[0].x, y = PATH[0].y;
  for (let i = 1; i < PATH.length; i++) {
    const a = PATH[i - 1], b = PATH[i];
    if (i === 2) { if (t >= 6.9) { x = b.x; y = PLAY_BTN.y + cardY(t) - 540; } continue; } // ride up with the card
    const start = a.t + 0.25; // leave the previous target after its click settles
    if (t < start) break;
    ({ x, y } = arc(a, b, easeIO(seg(t, start, b.t))));
  }
  return { x, y };
}
actor($("#cursor"), (t) => {
  const c = cursorAt(t);
  if (!c) return null;
  const press = 1 - 0.16 * (bump(t, DROP, 0.05) + bump(t, GLOW_AT, 0.05));
  return { x: c.x + 13, y: c.y + 15, s: press, o: seg(t, 5.0, 5.25) * (1 - seg(t, 9.0, 9.3)) };
});
actor($("#ripple"), (t) => {
  for (const [c, at] of [[PLAY_BTN, DROP], [TOGGLE, GLOW_AT]]) {
    const lt = t - at;
    if (lt >= 0 && lt < 0.7) {
      const y = c === PLAY_BTN ? cardY(t) : c.y;
      return { x: c.x, y, s: lerp(0.2, 1.6, easeOut(seg(lt, 0, 0.7))), o: 1 - seg(lt, 0.1, 0.7) };
    }
  }
  return null;
}, { mb: false });

// ── Ring → edge glow (fixed to the window, not the stage) ────────────
// r0: the switch's box in window px. The ring springs from it out to the window edges.
function ringFrom(lt, r0) {
  if (!(lt > 0 && lt < 1.3)) return false;
  const ring = $("#ring").style;
  const p = clamp(spring(lt, { f: 1.05, z: 0.78 }), 0, 1.02);
  const L = lerp(r0.L, 0, p), T = lerp(r0.T, 0, p), R = lerp(r0.R, innerWidth, p), B = lerp(r0.B, innerHeight, p);
  ring.display = "block";
  ring.left = L + "px"; ring.top = T + "px"; ring.width = R - L + "px"; ring.height = B - T + "px";
  ring.borderRadius = lerp(r0.rad, 0, p) + "px";
  ring.opacity = 1 - seg(lt, 0.75, 1.25);
  return true;
}
function ringAndEdge(t) {
  const edge = $("#edge").style;
  const [cx, cy] = toView(TOGGLE.x, TOGGLE.y), w0 = 52 * stageK * UI_S, h0 = 30 * stageK * UI_S;
  let shown = ringFrom(t - (GLOW_AT + 0.05), { L: cx - w0 / 2, T: cy - h0 / 2, R: cx + w0 / 2, B: cy + h0 / 2, rad: h0 / 2 });
  if (!shown && t >= ev("glow")) {
    const r = $("#swGlow").getBoundingClientRect();
    shown = ringFrom(t - (W.glow + 0.05), { L: r.left, T: r.top, R: r.right, B: r.bottom, rad: r.height / 2 });
  }
  if (!shown) $("#ring").style.display = "none";
  // In the tutorial the glow goes out, and comes back when the player turns it on.
  const on = t >= ev("go")
    ? Math.max(1 - seg(t, W.go, W.go + 0.6), easeOut(seg(t, ev("glow") + 0.7, ev("glow") + 1.2)))
    : easeOut(seg(t, GLOW_AT + 0.7, GLOW_AT + 1.2));
  const flash = bump(t, FLASH + 0.05, 0.18);
  edge.opacity = clamp(on * (0.7 + 0.3 * kickEnv(t) + 0.5 * flash));
  edge.setProperty("--rot", (t * 24) % 360 + "deg");
  edge.setProperty("--th", 12 + kickEnv(t) * 8 + flash * 18 + "px");
}

// ── Shot 4 (9.4 – 11.6 s): "Light that moves with the beat." ─────────
const L2 = wordLine({
  size: 104, y: 540,
  words: [
    { t: 9.5, text: "Light" }, { t: 9.75, text: "that" }, { t: 10.0, text: "moves" },
    { t: 10.25, text: "with" }, { t: 10.5, text: "the" }, { t: 10.75, text: "beat.", cls: "lime" },
  ],
  out: (t, st, i) => {
    st = { ...st, s: st.s * (1 + kickEnv(t) * 0.02 * seg(t, 10.75, 11)) };
    const e = easeIn(seg(t, 11.2 + i * 0.035, 11.55 + i * 0.035));
    return e > 0 ? { ...st, y: st.y - e * 90, o: st.o * (1 - e), b: (st.b || 0) + e * 22 } : st;
  },
});

// ── Shots 5 – 6 (11.5 – 20.4 s): lyrics, then the camera pulls back ──
// The lyrics live inside the desktop scene from the start. Until PULL only
// they are visible, sitting at the middle of the view; then the rest of the
// scene fades in while the camera pulls back and tilts.
const SCR = { w: 3200, h: 1800 }, SLOT = { x: 1100, y: 1330 };
const S5 = { x: 960 - (SLOT.x - SCR.w / 2), y: 540 - (SLOT.y - SCR.h / 2) };
const SCN = { x: 1270, y: 545, s: 0.33 };
function sceneCam(t) {
  const p = clamp(spring(t - PULL, { f: 1.0, z: 0.82 }), 0, 1.02);
  const tilt = spring(t - TILT, SOFT);
  const drift = easeIO(seg(t, 17, SCN_OUT + 0.4));
  return { x: lerp(S5.x, SCN.x, p), y: lerp(S5.y, SCN.y, p), s: lerp(1, SCN.s, p) * (1 + 0.04 * drift), ry: -18 * tilt + 7 * drift, rx: 6 * tilt - 2 * drift, rad: 60 };
}
const ART_W = 388, ART_DY = -260 + 16 + 109;
function screenState(t) {
  if (W.scene != null && t >= W.scene + 0.25) {
    // Walkthrough: Desktop scene turned on, so it fills the desktop.
    const lt = t - W.scene - 0.25, p = clamp(spring(lt, { f: 1.2, z: 0.8 }), 0, 1.05);
    return { x: 960, y: 540, s: lerp(0.66, 0.6, p), rad: 0, o: seg(lt, 0, 0.4), b: lerp(16, 0, easeOut(seg(lt, 0, 0.7))), fx: screenFx };
  }
  if (t < LYR_IN - 0.05 || t > COLLAPSE + 0.7) return null;
  let c = sceneCam(t), o = 1, b = 0;
  const q = clamp(spring(t - CAR0, { f: 1.25, z: 0.78 }), 0, 1.02);
  if (q > 0) {
    const k = cardState(0, t), sc = (ART_W / SCR.w) * k.s;
    c = { x: lerp(c.x, k.x, q), y: lerp(c.y, k.y + ART_DY * k.s, q), s: lerp(c.s, sc, q), ry: lerp(c.ry, k.ry, q), rx: lerp(c.rx, 0, q), rad: lerp(60, 20 / (ART_W / SCR.w), q) };
    o = k.ofull; b = k.b;
  }
  return { ...c, o, b, fx: screenFx };
}
actor($("#screen"), screenState, { mb: false });
const sq = {};
for (const k of ["wall", "clock", "colon", "day", "sart", "stitle", "sartist", "dock", "sband", "frame", "prev", "main", "next"]) sq[k] = $("#screen ." + k);
const kws = [...document.querySelectorAll("#screen .kw")];
function screenFx(el, t) {
  const walk = W.scene != null && t >= W.scene;
  const sh = (a) => (walk ? 1 : seg(t, PULL + a, PULL + a + 0.45));
  sq.wall.style.opacity = sh(0);
  sq.clock.style.opacity = sh(0.1); sq.day.style.opacity = sh(0.2);
  sq.sart.style.opacity = sh(0.15); sq.stitle.style.opacity = sh(0.25); sq.sartist.style.opacity = sh(0.3);
  sq.dock.style.opacity = sh(0.3); sq.frame.style.opacity = sh(0);
  sq.dock.style.bottom = walk ? "170px" : ""; // clear of the taskbar
  sq.sband.style.opacity = sh(0.2) * (0.55 + 0.45 * kickEnv(t)) * (walk ? 0.5 * easeOut(seg(t, ev("glow") + 0.7, ev("glow") + 1.2)) : 1);
  sq.sband.style.setProperty("--rot", (t * 24) % 360 + "deg");
  el.style.boxShadow = walk ? "none" : `0 80px 240px rgba(0,0,0,${0.6 * sh(0)})`;
  sq.colon.style.opacity = t % 1 < 0.5 ? 1 : 0.25;
  sq.sart.style.transform = `scale(${1 + kickEnv(t) * 0.015})`;
  // Lines come in, the main line lights up word by word (karaoke).
  const inn = (a) => (walk ? seg(t, ev("lyr") + 0.3 + a, ev("lyr") + 0.65 + a) : seg(t, LYR_IN + a, LYR_IN + a + 0.35));
  sq.prev.style.opacity = 0.4 * inn(0.12); sq.next.style.opacity = 0.4 * inn(0.22);
  const ml = t - LYR_IN;
  sq.main.style.opacity = inn(0);
  const m = walk ? 1 : easeIO(seg(t, STARS_AT, STARS_AT + 0.55));
  const squash = 1 - 0.05 * bump(t, STARS_AT + 0.03, 0.06);
  sq.main.style.transform = `translate(-50%,-50%) translateY(${walk ? 0 : (1 - spring(ml, POP)) * 40}px) scale(${squash})`;
  sq.main.style.filter = !walk && ml < 0.45 ? `blur(${lerp(14, 0, easeOut(seg(ml, 0, 0.45)))}px)` : m > 0.01 ? `drop-shadow(0 0 ${22 * m}px rgba(170,150,255,${0.85 * m}))` : "none";
  sq.main.style.fontWeight = Math.round(lerp(640, 330, m));
  sq.main.style.letterSpacing = lerp(-0.035, 0.05, m) + "em";
  kws.forEach((w, i) => {
    const p = walk ? 1 : easeIO(seg(t, KARA[i], KARA[i] + KARA_D[i]));
    w.style.backgroundPosition = `${(1 - p) * 100}% 0`;
    const pop = t >= KARA[i] && !walk ? 0.06 * Math.exp(-(t - KARA[i]) * 6) : 0;
    w.style.transform = `translateY(${Math.sin(t * 2.2 + i * 1.3) * 5 * m}px) scale(${1 + pop})`;
  });
}

// Style picker: Karaoke is on; the cursor picks Stars.
const STY = { k: [146, 180], s: [334, 140] }, STARS_X = 960 - 241 + 404, STY_Y = 740;
actor($("#styles"), (t) => {
  if (t < PILLS_IN || t > PULL + 0.2) return null;
  const p = spring(t - PILLS_IN, POP), out = easeIn(seg(t, PULL - 0.35, PULL));
  return { x: 960, y: STY_Y + (1 - p) * 50 + out * 40, s: lerp(0.9, 1, clamp(p, 0, 1.2)), o: seg(t, PILLS_IN, PILLS_IN + 0.2) * (1 - out), b: lerp(10, 0, easeOut(seg(t, PILLS_IN, PILLS_IN + 0.4))) + out * 10, fx: stylesFx };
});
const labs = [...document.querySelectorAll("#styles .lab")];
function stylesFx(el, t) {
  const m = clamp(spring(t - STARS_AT, SNAP), 0, 1.15);
  const hi = el.querySelector(".hi").style;
  hi.left = lerp(STY.k[0], STY.s[0], m) + "px";
  hi.width = lerp(STY.k[1], STY.s[1], clamp(m)) + "px";
  labs[1].style.color = m < 0.5 ? "#11140a" : "";
  labs[2].style.color = m >= 0.5 ? "#11140a" : "";
  labs[2].style.transform = `scale(${1 - 0.1 * bump(t, STARS_AT, 0.05)})`;
}
actor($("#cursor2"), (t) => {
  if (t < 13.55 || t > 15.45) return null;
  let { x, y } = arc({ x: 1560, y: 1010 }, { x: STARS_X, y: STY_Y }, easeIO(seg(t, 13.6, 14.35)));
  const q = easeIO(seg(t, 14.8, 15.4));
  x = lerp(x, 1380, q); y = lerp(y, 1040, q);
  return { x: x + 17, y: y + 19, s: 1 - 0.16 * bump(t, STARS_AT, 0.05), o: seg(t, 13.55, 13.8) * (1 - seg(t, 15.0, 15.4)) };
});
actor($("#ripple2"), (t) => {
  const lt = t - STARS_AT;
  return lt >= 0 && lt < 0.7 ? { x: STARS_X, y: STY_Y, s: lerp(0.2, 1.6, easeOut(seg(lt, 0, 0.7))), o: 1 - seg(lt, 0.1, 0.7) } : null;
}, { mb: false });

const sceneOut = (t, st, i) => {
  const e = easeIn(seg(t, SCN_OUT + i * 0.04, SCN_OUT + 0.35 + i * 0.04));
  return e > 0 ? { ...st, x: st.x - e * 120, o: st.o * (1 - e), b: (st.b || 0) + e * 20 } : st;
};
const L3a = wordLine({ cx: 400, y: 485, size: 92, out: sceneOut, words: [{ t: 16.95, text: "Your" }, { t: 17.2, text: "desktop," }] });
const L3b = wordLine({ cx: 400, y: 595, size: 92, out: (t, st) => sceneOut(t, st, 2), words: [{ t: 17.7, text: "alive.", cls: "hot" }] });

// ── Shot 7 (20.4 – 26.4 s): feature carousel ─────────────────────────
const FEATS = [
  { t: "Desktop scene", d: "A live wallpaper that plays along.", keys: ["Ctrl", "Alt", "D"], ill: "" },
  { t: "Themes", d: "Colors pulled from every album.", ill: `<i style="left:74px;top:26px;background:var(--amber)"></i><i style="left:150px;top:26px;background:var(--teal)"></i><i style="left:112px;top:78px;background:var(--violet)"></i>`, cls: "themes" },
  { t: "Mini player", d: "Small, on top, out of your way.", ill: `<div class="mp"><b></b><em style="top:22px;width:110px"></em><em style="top:44px;width:70px;opacity:.6"></em><u></u></div>` },
  { t: "Lyric cards", d: "Share any line as an image.", keys: ["Ctrl", "Alt", "C"], ill: `<div class="lc"><i></i><span>Amber on the windowsill</span></div>` },
  { t: "Automix", d: "Songs blend like a DJ set.", ill: `<svg viewBox="0 0 388 218" id="mixSvg"></svg>` },
  { t: "Hotkeys", d: "Control it from any app.", ill: `<div style="position:absolute;inset:0;display:flex;align-items:center;justify-content:center;gap:10px"><span class="key" style="height:58px;font-size:22px">Ctrl</span><span class="key" style="height:58px;font-size:22px">Alt</span><span class="key" style="height:58px;font-size:22px;color:#11140a;background:var(--lime);border-color:transparent">O</span></div>` },
  { t: "Presets", d: "Save a whole look in one click.", keys: ["Ctrl", "Alt", "1…9"], ill: `<div class="row" style="top:30px"><i style="background:var(--amber)"></i><em style="width:120px"></em><div class="toggle on"><b></b></div></div><div class="row" style="top:87px"><i style="background:var(--teal)"></i><em style="width:90px"></em><div class="toggle"><b></b></div></div><div class="row" style="top:144px"><i style="background:var(--violet)"></i><em style="width:140px"></em><div class="toggle on"><b></b></div></div>` },
];
const cardEls = FEATS.map((f) => {
  const e = document.createElement("div");
  e.className = "a fcard";
  e.innerHTML = `<div class="ill ${f.cls || ""}">${f.ill}</div><div class="t">${f.t}</div><div class="d">${f.d}</div>` +
    (f.keys ? `<div class="keys">${f.keys.map((k) => `<span class="key">${k}</span>`).join("")}</div>` : "");
  $("#cards").append(e);
  return e;
});
{ // Automix art: one song's bars fading out while the next fades in.
  let s = "";
  for (let i = 0; i < 46; i++) {
    const x = 20 + i * 7.6, a = 1 - i / 45, b = i / 45, h1 = 18 + 50 * Math.abs(Math.sin(i * 0.7)) * a, h2 = 18 + 50 * Math.abs(Math.cos(i * 0.55)) * b;
    s += `<rect x="${x}" y="${84 - h1 / 2}" width="4" height="${h1}" rx="2" fill="#ffad5c" opacity="${0.25 + 0.75 * a}"/>`;
    s += `<rect x="${x}" y="${150 - h2 / 2}" width="4" height="${h2}" rx="2" fill="#3fd0c9" opacity="${0.25 + 0.75 * b}"/>`;
  }
  $("#mixSvg").innerHTML = s;
}
const SPACING = 470, CARD_YC = 540;
const focusAt = (t) => STEPS.reduce((f, s) => f + clamp(spring(t - s, { f: 2.2, z: 0.72 }), 0, 1.08), 0);
function cardState(i, t) {
  const d = i - focusAt(t), ad = Math.abs(d);
  let x = 960 + d * SPACING, y = CARD_YC, s = lerp(1, 0.78, Math.min(1, ad)) * (ad < 0.5 ? 1 + kickEnv(t) * 0.012 : 1);
  if (i > 0) x += (1 - clamp(spring(t - (CAR0 + 0.15 + i * 0.07), { f: 1.3, z: 0.8 }), 0, 1.02)) * 900;
  const c = easeIn(seg(t, COLLAPSE + Math.min(ad, 2) * 0.05, COLLAPSE + 0.6));
  x = lerp(x, 960, c); y = lerp(y, FLASH_Y, c); s *= lerp(1, 0.06, c);
  const far = 1 - clamp(ad - 1.6), dim = lerp(1, 0.5, Math.min(1, ad)), cf = 1 - seg(t, COLLAPSE + 0.4, COLLAPSE + 0.65);
  const vis = i === 0 ? seg(t, CAR0 + 0.35, CAR0 + 0.7) : seg(t, CAR0 + 0.2 + i * 0.07, CAR0 + 0.45 + i * 0.07);
  return { x, y, s, ry: clamp(d, -1, 1) * -22 * (1 - c), o: vis * far * dim * cf, ofull: far * dim * cf, b: Math.min(1, ad) * 3 + c * 8 };
}
cardEls.forEach((el, i) => actor(el, (t) => {
  if (t < CAR0 || t > COLLAPSE + 0.7) return null;
  const k = cardState(i, t);
  return { x: k.x, y: k.y, s: k.s, ry: k.ry, o: k.o, b: k.b };
}));

// ── Shot 8 (26.5 s –): sparkle → logo → tagline ─────────────────────
const TRAY = { x: 1724, y: 1048 };
actor($("#logoBig"), (t) => {
  if (t < FLASH) return null;
  const p = spring(t - FLASH, POP);
  let st = { x: 960, y: FLASH_Y, s: lerp(0.2, 1, clamp(p, 0, 1.25)) * (1 + kickEnv(t) * 0.02), r: lerp(-25, 0, clamp(p, 0, 1.1)), o: seg(t, FLASH, FLASH + 0.12) };
  if (t >= ev("go")) { // walkthrough: the logo flies into the tray and becomes its icon
    const q = clamp(spring(t - W.go, { f: 1.1, z: 0.8 }), 0, 1.02);
    st = { x: lerp(960, TRAY.x, q), y: lerp(FLASH_Y, TRAY.y, q), s: lerp(st.s, 32 / 220, q), r: 0, o: 1 - seg(t, W.go + 0.85, W.go + 1.0) };
  }
  return st;
});
const L4 = wordLine({
  size: 76, y: 680,
  words: [
    { t: 27.0, text: "Your" }, { t: 27.25, text: "music," }, { t: 27.5, text: "in" },
    { t: 27.75, text: "a" }, { t: 28.0, text: "new" }, { t: 28.25, text: "light.", cls: "hot" },
  ],
  out: (t, st, i) => {
    const e = easeIn(seg(t, ev("go") + i * 0.03, ev("go") + 0.35 + i * 0.03));
    return e > 0 ? { ...st, y: st.y + e * 40, o: st.o * (1 - e), b: (st.b || 0) + e * 18 } : st;
  },
});

// ── Particles, sparkle and click bursts (canvas, stage px) ──────────
const rnd = mulberry32(7);
const STARS = Array.from({ length: 80 }, () => ({ hx: 960 + (rnd() - 0.5) * 1400, hy: 540 + (rnd() - 0.5) * 300, sz: 0.8 + rnd() ** 2 * 3.4, ph: rnd() * 6.28, sp: 1.5 + rnd() * 3, d: rnd() * 0.25 }));
const SPARKS = Array.from({ length: 56 }, () => ({ a: rnd() * 6.28, v: 0.4 + rnd() * 0.6, sz: 1 + rnd() * 2.5, c: rnd() < 0.5 ? "214,244,90" : rnd() < 0.5 ? "255,173,92" : "164,140,255" }));
function star(x, y, r, a, rgb = "255,255,255") {
  if (a <= 0.01) return;
  ctx.fillStyle = `rgba(${rgb},${a})`;
  ctx.shadowColor = `rgba(${rgb},${a})`; ctx.shadowBlur = r * 4;
  ctx.beginPath(); ctx.arc(x, y, r, 0, 6.283); ctx.fill();
  if (r > 2.3) { // four-point glint
    ctx.shadowBlur = 0; ctx.strokeStyle = `rgba(${rgb},${a * 0.7})`; ctx.lineWidth = 1;
    ctx.beginPath(); ctx.moveTo(x - r * 4, y); ctx.lineTo(x + r * 4, y); ctx.moveTo(x, y - r * 4); ctx.lineTo(x, y + r * 4); ctx.stroke();
  }
}
const ACT_AT = {
  tray1: () => T_TRAY, tray2: () => T_TRAY, scene: () => T_SCENE, settings: () => T_SET,
  secSvc: () => T_SECSVC(), svcOpen: () => T_SVCBTN(W.svcId)(), svcPlay: () => T_PLAY(), secLyr: () => T_SECLYR(), lyr: () => T_SWLYR(), secGlow: () => T_SECGLOW(), glow: () => T_SW(), secTheme: () => T_SECTHEME(), theme: () => T_TCARD(W.themeId)(),
};
function drawFx(t) {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, cvs.width, cvs.height);
  ctx.setTransform(fxK, 0, 0, fxK, 0, 0);
  ctx.globalCompositeOperation = "lighter";
  // Stars burst out of the picker and settle around the line.
  if (t >= STARS_AT && t < PULL + 0.8 && !(t >= ev("go"))) {
    const c = t > PULL ? sceneCam(t) : null;
    for (const p of STARS) {
      let hx = p.hx, hy = p.hy;
      if (c) { hx = c.x + (SLOT.x - SCR.w / 2 + (p.hx - 960)) * c.s; hy = c.y + (SLOT.y - SCR.h / 2 + (p.hy - 540)) * c.s; }
      const q = clamp(spring(t - STARS_AT - p.d, { f: 1.1, z: 0.6 }), 0, 1.1);
      const a = (0.35 + 0.65 * (0.5 + 0.5 * Math.sin(t * p.sp + p.ph))) * seg(t, STARS_AT + p.d, STARS_AT + p.d + 0.1) * (1 - seg(t, PULL, PULL + 0.6));
      star(lerp(STARS_X, hx, q), lerp(STY_Y, hy, q), p.sz * (c ? lerp(1, 0.5, seg(t, PULL, PULL + 0.6)) : 1), a, "225,215,255");
    }
  }
  // The cards collapse into a point, which flashes into the logo.
  const lt = t - FLASH;
  if (lt > -0.5 && lt < 1.6 && !(t >= ev("go") + 0.5)) {
    if (lt < 0) star(960, FLASH_Y, 3 + 9 * seg(lt, -0.5, 0), seg(lt, -0.5, -0.2), "240,255,200");
    else {
      const g = ctx.createRadialGradient(960, FLASH_Y, 0, 960, FLASH_Y, lerp(20, 520, easeOut(seg(lt, 0, 0.6))));
      const ga = 1 - seg(lt, 0.05, 0.8);
      g.addColorStop(0, `rgba(255,255,240,${ga})`); g.addColorStop(0.25, `rgba(214,244,90,${ga * 0.5})`); g.addColorStop(1, "rgba(214,244,90,0)");
      ctx.fillStyle = g; ctx.shadowBlur = 0; ctx.fillRect(0, 0, 1920, 1080);
      const fl = Math.exp(-lt * 3.2), len = lerp(100, 1500, easeOut(seg(lt, 0, 0.5)));
      for (const [dx, dy, L] of [[1, 0, len], [0, 1, len * 0.45]]) {
        const lg = ctx.createLinearGradient(960 - dx * L, FLASH_Y - dy * L, 960 + dx * L, FLASH_Y + dy * L);
        lg.addColorStop(0, "rgba(255,255,255,0)"); lg.addColorStop(0.5, `rgba(255,255,240,${fl})`); lg.addColorStop(1, "rgba(255,255,255,0)");
        ctx.fillStyle = lg;
        if (dx) ctx.fillRect(960 - L, FLASH_Y - 2, L * 2, 4); else ctx.fillRect(958, FLASH_Y - L, 4, L * 2);
      }
      for (const p of SPARKS) {
        const r = 620 * p.v * easeOut(seg(lt, 0, 1.3));
        star(960 + Math.cos(p.a) * r, FLASH_Y + Math.sin(p.a) * r * 0.8, p.sz, 1 - seg(lt, 0.3, 1.3), p.c);
      }
    }
  }
  // Walkthrough: a burst where each correct click landed.
  for (const k in ACT_AT) {
    const e = t - ev(k);
    if (!(e >= 0 && e < 0.7)) continue;
    const c = ACT_AT[k]();
    if (!c) continue;
    for (let i = 0; i < 18; i++) {
      const p = SPARKS[i], r = 14 + 110 * p.v * easeOut(e / 0.7);
      star(c.x + Math.cos(p.a) * r, c.y + Math.sin(p.a) * r, p.sz, 1 - e / 0.7, p.c);
    }
  }
  // Theme picked: a wave of the new colour rolls out from the card.
  const te = t - ev("theme");
  if (te >= 0 && te < 1.3) {
    const c = T_TCARD(W.themeId)(), rgb = hexRgb(THEMES[W.themeId].c[2]).join(",");
    if (c) {
      const R = lerp(40, 2300, easeOut(te / 1.3));
      ctx.lineWidth = lerp(90, 10, te / 1.3);
      ctx.strokeStyle = `rgba(${rgb},${0.55 * (1 - te / 1.3)})`;
      ctx.shadowColor = `rgba(${rgb},0.8)`; ctx.shadowBlur = 40;
      ctx.beginPath(); ctx.arc(c.x, c.y, R, 0, 6.283); ctx.stroke();
    }
  }
  ctx.globalCompositeOperation = "source-over";
  ctx.shadowBlur = 0;
}

// ── Walkthrough: a game-style tutorial on a rebuilt desktop ──────────
// The game says what to do, waits for the click, and the reward is the
// feature itself appearing. If nothing happens for a few seconds, a ghost
// cursor shows where to click (it only hints; it never clicks for you).
const MENU = { top: 627, h: 377 }, MENU_CY = MENU.top + MENU.h / 2;
const itemY = (i) => MENU.top + 6 + 44 * i + 22;
const T_TRAY = { x: TRAY.x, y: TRAY.y, w: 60, h: 60, rad: 16 };
const T_SCENE = { x: TRAY.x, y: itemY(2), w: 300, h: 50, rad: 10 };
const T_SET = { x: TRAY.x, y: itemY(6), w: 300, h: 50, rad: 10 };
const FULL = { x: 960, y: 540, w: 2600, h: 1700, rad: 300 };
// Targets inside Settings are measured from the page, so they always match the layout.
function rectOf(sel, pad = 6, rad = 10) {
  const el = $(sel), r = el && el.getBoundingClientRect();
  if (!r || !r.width) return null;
  return { x: (r.left + r.width / 2 - innerWidth / 2) / stageK + 960, y: (r.top + r.height / 2 - innerHeight / 2) / stageK + 540, w: r.width / stageK + pad * 2, h: r.height / stageK + pad * 2, rad };
}
const T_SECGLOW = () => rectOf("#sec-2", 4, 10), T_SECTHEME = () => rectOf("#sec-5", 4, 10), T_SECSVC = () => rectOf("#sec-4", 4, 10);
const T_SECLYR = () => rectOf("#sec-0", 4, 10), T_SWLYR = () => rectOf("#swLyr", 10, 22);
const T_SVCLIST = () => rectOf("#svcList", 10, 14), T_SVCBTN = (i) => () => rectOf("#svcBtn" + i, 6, 22), T_PLAY = () => rectOf("#svcPlay", 12, 40);
const T_SW = () => rectOf("#swGlow", 10, 22), T_TGRID = () => rectOf("#tgrid", 10, 20);
const T_TCARD = (i) => () => rectOf("#theme" + i, 0, 16);
const tg = (x) => (typeof x === "function" ? x() : x);
const ORDER = ["tray1", "scene", "tray2", "settings", "secGlow", "glow", "secSvc", "svcOpen", "svcPlay", "secLyr", "lyr", "secTheme", "theme"];
const TOTAL_STEPS = 7;
const IN_SET = { x: 960, y: 905 };
function phases() {
  return [
    { id: "p1", start: ev("go") + 1.1, end: ev("tray1"), tgt: T_TRAY, at: { x: 1440, y: 905 }, step: 1, say: "Click the Glowtune icon in your tray.", sub: "That's where everything starts." },
    { id: "p2", start: ev("tray1") + 0.3, end: ev("scene"), tgt: T_SCENE, at: { x: 1330, y: 760 }, step: 2, say: "Turn on Desktop scene.", sub: "It plays along behind your windows." },
    { id: "p3a", start: ev("scene") + 1.6, end: ev("tray2"), tgt: T_TRAY, at: { x: 1440, y: 905 }, step: 3, say: "Open the menu again.", sub: "Settings is in there too." },
    { id: "p3b", start: ev("tray2") + 0.3, end: ev("settings"), tgt: T_SET, at: { x: 1330, y: 900 }, step: 3, say: "Pick Settings.", sub: "Every option lives in one place." },
    { id: "p4a", start: ev("settings") + 1.1, end: ev("secGlow"), tgt: T_SECGLOW, at: IN_SET, step: 4, say: "Open Edge glow.", sub: "It's in the list on the left." },
    { id: "p4b", start: ev("secGlow") + 0.45, end: ev("glow"), tgt: T_SW, at: IN_SET, step: 4, say: "Switch it on.", sub: "Keep an eye on the edges of your screen." },
    { id: "p5a", start: ev("glow") + 1.9, end: ev("secSvc"), tgt: T_SECSVC, at: IN_SET, step: 5, say: "Now open Services.", sub: "This is where you connect your music." },
    { id: "p5b", start: ev("secSvc") + 0.45, end: ev("svcOpen"), tgt: T_SVCLIST, ghostTo: T_SVCBTN(0), at: IN_SET, step: 5, say: "Open the service you use.", sub: REAL ? "It opens in its own window. Sign in once, play any song, and we'll pick it up." : "Spotify, Apple Music, YouTube Music or SoundCloud.", skip: REAL },
    REAL
      ? { id: "p5c", start: ev("svcOpen") + 1.2, end: ev("svcPlay"), tgt: () => T_SVCBTN(W.svcId ?? 0)(), at: IN_SET, step: 5, say: "Play any song there.", sub: "We'll pick it up the moment it plays. Already playing music in another app? That works too.", skip: true, reopen: true }
      : { id: "p5c", start: ev("svcOpen") + 1.2, end: ev("svcPlay"), tgt: T_PLAY, at: IN_SET, step: 5, say: "Sign in once, then play a song.", sub: "It opens right inside Glowtune and remembers you." },
    { id: "p6a", start: ev("svcPlay") + 3.4, end: ev("secLyr"), tgt: T_SECLYR, at: IN_SET, step: 6, say: "Go back to Lyrics.", sub: "Your song has words. Let's see them." },
    { id: "p6b", start: ev("secLyr") + 0.45, end: ev("lyr"), tgt: T_SWLYR, at: IN_SET, step: 6, say: "Turn on Lyrics on desktop.", sub: "They float over every window, in time with the song." },
    { id: "p7a", start: ev("lyr") + 3.2, end: ev("secTheme"), tgt: T_SECTHEME, at: IN_SET, step: 7, say: "Last one: open Themes.", sub: "One click changes the whole look." },
    { id: "p7b", start: ev("secTheme") + 0.45, end: ev("theme"), tgt: T_TGRID, ghostTo: T_TCARD(2), at: IN_SET, step: 7, say: "Pick any theme you like.", sub: "The glow, the scene and the lyrics all follow it." },
    { id: "done", start: ev("theme") + 1.6, end: ev("closed"), tgt: null, at: IN_SET, step: 8, say: "You're all set.", sub: "You can replay this any time from Settings.", btns: true },
  ];
}
function phaseAt(t) {
  const ps = phases();
  let cur = null;
  ps.forEach((p, i) => { if (t >= p.start) cur = { ...p, prev: ps[i - 1] || null }; });
  return cur;
}
actor($("#wall"), (t) => (t >= ev("go") ? { x: 960, y: 540, o: seg(t, W.go + 0.1, W.go + 0.8) } : null), { mb: false });
actor($("#taskbar"), (t) => {
  if (!(t >= ev("go") + 0.2)) return null;
  const p = clamp(spring(t - W.go - 0.2, SOFT), 0, 1.02);
  return { x: 960, y: lerp(1130, TRAY.y, p), o: seg(t, W.go + 0.2, W.go + 0.5), fx: (el) => { $("#trayG img").style.opacity = seg(t, W.go + 0.8, W.go + 0.95); } };
}, { mb: false });
function menuState(t) {
  for (const [o, c] of [[ev("tray2"), ev("settings") + 0.1], [ev("tray1"), ev("scene") + 0.35]]) if (t >= o && t < c + 0.2) return { open: o, close: c };
  return null;
}
actor($("#menu"), (t) => {
  const m = menuState(t);
  if (!m) return null;
  const lt = t - m.open, p = clamp(spring(lt, { f: 2.8, z: 0.72 }), 0, 1.05), cl = seg(t, m.close, m.close + 0.16);
  return { x: TRAY.x, y: MENU_CY + (1 - p) * 24, s: lerp(0.94, 1, p) * (1 - 0.03 * cl), o: seg(lt, 0, 0.1) * (1 - cl), fx: menuFx };
}, { mb: false });
function menuFx(el, t) {
  const ck = $("#miScene .ck"), on = t >= ev("scene");
  ck.style.opacity = on ? 1 : 0;
  ck.style.transform = on ? `scale(${lerp(0.3, 1, clamp(spring(t - W.scene, POP), 0, 1.25))})` : "";
}
actor($("#settings"), (t) => {
  if (!(t >= ev("settings"))) return null;
  const lt = t - W.settings, p = clamp(spring(lt, { f: 1.35, z: 0.74 }), 0, 1.03);
  const cl = easeIn(seg(t, ev("closed"), ev("closed") + 0.3));
  if (cl >= 1) return null;
  return {
    x: lerp(T_SET.x, 960, p), y: lerp(T_SET.y, 470, p), w: lerp(288, 1100, p), h: lerp(44, 660, p), rad: lerp(8, 22, clamp(p)), o: seg(lt, 0, 0.08) * (1 - cl), s: 1 - 0.06 * cl, b: cl * 10,
    fx: (el) => { el.querySelector(".side").style.opacity = seg(lt, 0.25, 0.5); el.querySelector(".content").style.opacity = seg(lt, 0.35, 0.65); settingsFx(t); },
  };
}, { mb: false });
// The service window grows out of the Open button; the song plays; it tucks away.
const SERVICES = [["Spotify", "Free or Premium."], ["Apple Music", "Needs a subscription for full songs."], ["YouTube Music", "Free with ads, or Premium."], ["SoundCloud", "Free."]];
$("#svcList").innerHTML = SERVICES.map(([n, d], i) => `<li><div><p class="name">${n}</p><p class="hint">${d}</p></div><button id="svcBtn${i}">Open</button></li>`).join("");
const TOAST = { x: 1650, y: 935 };
actor($("#svcwin"), (t) => {
  if (REAL || !(t >= ev("svcOpen"))) return null;
  const lt = t - W.svcOpen, p = clamp(spring(lt, { f: 1.35, z: 0.74 }), 0, 1.03);
  const c = easeIO(seg(t, ev("svcPlay") + 0.55, ev("svcPlay") + 1.0));
  if (c >= 1) return null;
  const from = T_SVCBTN(W.svcId)() || { x: 1300, y: 400, w: 80, h: 36 };
  return {
    x: lerp(lerp(from.x, 960, p), TOAST.x, c), y: lerp(lerp(from.y, 455, p), TOAST.y, c),
    w: lerp(lerp(from.w, 1000, p), 380, c), h: lerp(lerp(from.h, 620, p), 100, c), rad: lerp(lerp(18, 16, clamp(p)), 22, c),
    o: seg(lt, 0, 0.08) * (1 - seg(c, 0.6, 1)),
    fx: (el) => {
      $("#svcName").textContent = SERVICES[W.svcId][0];
      el.querySelector(".inner").style.opacity = seg(lt, 0.2, 0.45) * (1 - seg(c, 0, 0.4));
      const sg = el.querySelector(".signed").style;
      sg.opacity = seg(lt, 0.7, 0.95);
      sg.transform = `scale(${lerp(0.85, 1, clamp(spring(lt - 0.7, POP), 0, 1.2))})`;
      const on = t >= ev("svcPlay");
      $("#svcPlay .pi").style.opacity = on ? 0 : 1;
      $("#svcPlay .pa").style.opacity = on ? 1 : 0;
      $("#svcPlay").style.transform = `scale(${1 - 0.14 * bump(t, ev("svcPlay"), 0.05)})`;
      $("#trk0").style.background = on ? "rgba(255,255,255,0.1)" : "";
    },
  };
}, { mb: false });
actor($("#toast"), (t) => {
  if (REAL && !W.track) return null;
  const a = ev("svcPlay") + (REAL ? 0.4 : 0.75);
  if (!(t >= a) || t > a + 5.2) return null;
  const p = spring(t - a, POP), out = easeIn(seg(t, a + 4.6, a + 5.1));
  return { x: TOAST.x, y: TOAST.y + (1 - p) * 30 + out * 30, s: lerp(0.9, 1, clamp(p, 0, 1.2)), o: seg(t, a, a + 0.15) * (1 - out), b: out * 10,
    fx: () => {
      if (REAL) {
        $("#toastTitle").textContent = W.track.title || "Playing";
        $("#toastSub").textContent = [W.track.artist, W.track.source && "on " + W.track.source].filter(Boolean).join(", ");
        $("#toastArt").style.backgroundImage = W.track.artUrl ? `url("${String(W.track.artUrl).replace(/"/g, "%22")}")` : "";
      } else $("#toastSub").textContent = `Night Signal, on ${SERVICES[W.svcId][0]}`;
    } };
}, { mb: false, display: "flex" });
const FLYR = [["Rain", "still", "on", "the", "glass"], ["Amber", "on", "the", "windowsill"], ["Slow", "light", "coming", "home"]];
let flyrLine = -1;
actor($("#flyr"), (t) => {
  if (!(t >= ev("lyr") + 0.25)) return null;
  const start = W.lyr + 0.25, LEN = 4 * BEAT * 2, k = Math.floor((t - start) / LEN), lt = (t - start) % LEN;
  const line = FLYR[k % FLYR.length];
  const p = spring(lt, POP), out = easeIn(seg(lt, LEN - 0.4, LEN));
  return {
    x: 960, y: 70 + (1 - p) * 24 - out * 16, s: lerp(0.92, 1, clamp(p, 0, 1.2)) * (1 + kickEnv(t) * 0.012), o: seg(lt, 0, 0.2) * (1 - out), b: lerp(14, 0, easeOut(seg(lt, 0, 0.4))) + out * 12,
    fx: (el) => {
      if (flyrLine !== k) { flyrLine = k; el.innerHTML = line.map((w) => `<span>${w}</span>`).join(""); }
      const sing = 2.6, per = sing / line.length;
      el.querySelectorAll("span").forEach((sp, i) => {
        const q = easeIO(seg(lt, 0.35 + i * per, 0.35 + (i + 0.9) * per));
        sp.style.backgroundPosition = `${(1 - q) * 100}% 0`;
        sp.style.filter = q > 0.5 ? `drop-shadow(0 0 ${14 * q}px rgba(var(--w1),0.7))` : "none";
      });
    },
  };
}, { mb: false });
const SEC_EV = [["settings", 0, "#paneLyrics"], ["secGlow", 2, "#paneGlow"], ["secSvc", 4, "#paneSvc"], ["secLyr", 0, "#paneLyrics"], ["secTheme", 5, "#paneThemes"]];
const PANES = [...new Set(SEC_EV.map((x) => x[2]))].map((s) => $(s));
function settingsFx(t) {
  let sec = 0;
  SEC_EV.forEach((x, i) => { if (t >= ev(x[0])) sec = i; });
  const since = ev(SEC_EV[sec][0]), pane = $(SEC_EV[sec][2]);
  PANES.forEach((p) => {
    if (p !== pane) { p.style.display = "none"; return; }
    const lt = t - since;
    p.style.display = "block";
    p.style.opacity = sec ? seg(lt, 0, 0.25) : 1;
    p.style.transform = sec ? `translateY(${(1 - clamp(spring(lt, POP), 0, 1.2)) * 14}px)` : "";
  });
  SECTIONS.forEach((_, i) => $("#sec-" + i).classList.toggle("on", i === SEC_EV[sec][1]));
  SERVICES.forEach((_, i) => { $("#svcBtn" + i).style.transform = i === W.svcId ? `scale(${1 - 0.1 * bump(t, ev("svcOpen"), 0.05)})` : ""; });
  for (const [sel, k] of [["#swGlow", "glow"], ["#swLyr", "lyr"]]) {
    const g = clamp(spring(t - ev(k), SNAP), 0, 1.1);
    $(sel + " b").style.left = 3 + 20 * g + "px";
    $(sel + " b").style.background = g > 0.5 ? "#11140a" : "#fff";
    $(sel + " i").style.opacity = seg(t, ev(k), ev(k) + 0.12);
    $(sel).style.transform = `scale(${1 - 0.12 * bump(t, ev(k), 0.05)})`;
  }
  $("#glowMore").style.opacity = lerp(0.4, 1, seg(t, ev("glow"), ev("glow") + 0.3));
  const cur = t >= ev("theme") ? W.themeId : 0;
  THEMES.forEach((th, i) => {
    const c = $("#theme" + i);
    if (!c) return;
    c.classList.toggle("on", i === cur);
    c.querySelector("em").textContent = i === cur ? "In use" : "";
    c.style.transform = i === W.themeId ? `scale(${1 - 0.05 * bump(t, ev("theme") + 0.03, 0.06)})` : "";
  });
}
function spot(t) { // the lit rectangle and how dark the rest is
  const ph = phaseAt(t);
  if (!ph) return null;
  const leaving = t >= ph.end;
  const from = tg(ph.prev && ph.prev.tgt) || FULL, to = tg(ph.tgt) || FULL;
  const p = clamp(spring(t - ph.start, { f: 1.5, z: 0.78 }), 0, 1.03);
  const r = { x: lerp(from.x, to.x, p), y: lerp(from.y, to.y, p), w: lerp(from.w, to.w, p), h: lerp(from.h, to.h, p), rad: lerp(from.rad, to.rad, clamp(p)) };
  let dim;
  if (ph.id === "done") dim = 0.2 * (1 - seg(t, ph.start, ph.start + 0.5));
  else if (leaving) dim = lerp(1, 0.2, seg(t, ph.end + 0.1, ph.end + 0.45));
  else dim = ph.id === "p1" ? seg(t, ph.start, ph.start + 0.5) : lerp(0.2, 1, seg(t, ph.start, ph.start + 0.4));
  const pop = leaving ? bump(t, ph.end + 0.08, 0.08) * 16 : 0;
  return { ph, leaving, r: { ...r, w: r.w + pop, h: r.h + pop }, dim };
}
actor($("#hole"), (t) => {
  const s = spot(t);
  return s && s.dim > 0.001 ? { x: s.r.x, y: s.r.y, w: s.r.w, h: s.r.h, rad: s.r.rad, o: s.dim } : null;
}, { mb: false });
actor($("#tring"), (t) => {
  const s = spot(t);
  if (!s || !s.ph.tgt) return null;
  const o = s.leaving ? 1 - seg(t, s.ph.end, s.ph.end + 0.2) : seg(t, s.ph.start + 0.3, s.ph.start + 0.6);
  return { x: s.r.x, y: s.r.y, w: s.r.w + 8, h: s.r.h + 8, rad: s.r.rad + 4, s: 1 + 0.04 * kickEnv(t), o };
}, { mb: false });
actor($("#tping"), (t) => {
  const s = spot(t);
  if (!s || !s.ph.tgt || s.leaving || t < s.ph.start + 0.5) return null;
  const f = (((t - DROP) % (BEAT * 2)) + BEAT * 2) % (BEAT * 2) / (BEAT * 2);
  return { x: s.r.x, y: s.r.y, w: s.r.w + 8, h: s.r.h + 8, rad: s.r.rad + 4, s: 1 + f * 0.3, o: (1 - f) * 0.6 };
}, { mb: false });
let coachId = null;
function setCoach(ph) {
  if (coachId === ph.id) return;
  coachId = ph.id;
  const done = ph.id === "done" ? TOTAL_STEPS : ph.step - 1;
  const dots = Array.from({ length: TOTAL_STEPS }, (_, i) => `<i class="${i < done ? "done" : i === done ? "now" : ""}"></i>`).join("");
  const label = ph.id === "done" ? `All ${TOTAL_STEPS} steps done` : `Step ${ph.step} of ${TOTAL_STEPS}`;
  const words = (s) => s.split(" ").map((w) => `<span class="cw">${w}</span>`).join("");
  $("#coach").innerHTML = `<div class="steps">${dots}<span>${label}</span></div><div class="say">${words(ph.say)}</div><div class="sub">${ph.sub}</div>` +
    (ph.btns ? `<div class="row2"><button class="btn main" id="listen">Start listening</button><button class="btn" id="again">Watch again</button></div>` : "") +
    (ph.skip ? `<div class="row2">${ph.reopen ? `<button class="btn main" id="reopen">Open it again</button>` : ""}<button class="btn" id="skipStep">Skip this step</button></div>` : "");
  if (ph.skip) {
    $("#skipStep").onclick = (e) => { e.stopPropagation(); skipService(); };
    if (ph.reopen) $("#reopen").onclick = (e) => { e.stopPropagation(); openService(W.svcId); };
  }
  if (ph.btns) {
    $("#again").onclick = (e) => { e.stopPropagation(); replay(); };
    $("#listen").onclick = (e) => { e.stopPropagation(); if (W.closed == null) { W.closed = now(); sfx("closed", W.closed); setTimeout(() => finish(true), 450); } };
  }
}
actor($("#coach"), (t) => {
  const ph = phaseAt(t);
  if (!ph) return null;
  const lt = t - ph.start, leaving = t >= ph.end, p = spring(lt, POP);
  const out = leaving ? easeIn(seg(t, ph.end, ph.end + 0.22)) : 0;
  const mt = t - ev("miss"), shake = !reduce && mt >= 0 && mt < 0.6 ? Math.exp(-mt * 7) * Math.sin(mt * 46) * 16 : 0;
  return {
    x: ph.at.x + shake, y: ph.at.y + (1 - p) * 30 - out * 20, s: lerp(0.9, 1, clamp(p, 0, 1.2)), o: seg(lt, 0, 0.2) * (1 - out), b: lerp(12, 0, easeOut(seg(lt, 0, 0.4))) + out * 10,
    fx: (el) => {
      setCoach(ph);
      el.querySelectorAll(".cw").forEach((w, i) => {
        const wt = lt - 0.12 - i * 0.05;
        w.style.opacity = seg(wt, 0, 0.2);
        w.style.transform = `translateY(${(1 - spring(wt, POP)) * 12}px)`;
        w.style.filter = wt < 0.35 ? `blur(${lerp(8, 0, easeOut(seg(wt, 0, 0.35)))}px)` : "none";
      });
      const sub = el.querySelector(".sub");
      if (sub) sub.style.opacity = seg(lt, 0.45, 0.75);
    },
  };
}, { mb: false });
function ghost(t) {
  const ph = phaseAt(t);
  if (!ph || !ph.tgt || t >= ph.end) return null;
  const lt = t - ph.start - 3.2;
  if (lt < 0) return null;
  const c = lt % 4.2, g = tg(ph.ghostTo || ph.tgt);
  if (!g) return null;
  const { x, y } = arc({ x: g.x - 300, y: g.y - 200 }, g, easeIO(seg(c, 0, 0.9)));
  return { x, y, c, g };
}
actor($("#ghost"), (t) => {
  const g = ghost(t);
  return g ? { x: g.x + 17, y: g.y + 19, s: 1 - 0.18 * bump(g.c, 1.15, 0.06), o: 0.9 * seg(g.c, 0, 0.25) * (1 - seg(g.c, 2.1, 2.5)) } : null;
});
actor($("#gripple"), (t) => {
  const g = ghost(t);
  if (!g || g.c < 1.15 || g.c > 1.85) return null;
  const lt = g.c - 1.15;
  return { x: g.g.x, y: g.g.y, s: lerp(0.2, 1.3, easeOut(seg(lt, 0, 0.7))), o: 0.8 * (1 - seg(lt, 0.1, 0.7)) };
}, { mb: false });

// Settings sidebar: the app's real sections, in order.
const SECTIONS = [
  ["Lyrics", "M4 6h16M4 12h10M4 18h13"], ["Desktop scene", "M3 5h18v12H3zM8 21h8M12 17v4"], ["Edge glow", "M4 4h16v16H4zM8 8h8v8H8z"],
  ["Sound", "M4 9v6M8 5v14M12 8v8M16 4v16M20 10v4"], ["Services", "M5 12a7 7 0 0 1 14 0M8 12a4 4 0 0 1 8 0M12 12v8"],
  ["Themes", "M12 3a9 9 0 1 0 0 18c1 0 1.5-.8 1.5-1.6 0-1.2-1-1.4-1-2.4 0-.8.7-1.5 1.5-1.5H16a5 5 0 0 0 5-5c0-4.1-4-7.5-9-7.5z"],
  ["Store", "M3 8h18v13H3zM3 12h18M7 8V3h10v5M8 15v3M16 15v3"], ["Player", "M4 15h16v5H4zM8 4v8M16 4v8"],
  ["Listening", "M4 20V10M9 20V4M14 20v-7M19 20v-11"], ["Hotkeys", "M3 7h18v10H3zM7 11h.01M11 11h.01M15 11h.01M7 14h10"],
  ["Feedback", "M4 5h16v11H9l-5 4zM8 9h8M8 12h5"], ["About", "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 8h.01"],
];
$("#sideList").innerHTML = SECTIONS.map(([n, d], i) => (n === "About" ? `<li class="rule"></li>` : "") + `<li id="sec-${i}" role="button" tabindex="0" class="${i === 0 ? "on" : ""}"><svg class="si" viewBox="0 0 24 24"><path d="${d}"/></svg>${n}</li>`).join("");

// Themes: the app's built-in ones (themes/*.toml), plus the default look.
// c = the page's colour tokens in VARS order.
const VARS = ["--amber", "--teal", "--lime", "--violet", "--magenta"];
const THEMES = [
  { id: "", name: "Glowtune", bg: "#06080a", c: ["#ffad5c", "#3fd0c9", "#d6f45a", "#a48cff", "#ff5c9e"], w1: "#ff9646", w2: "#32bebe" },
  { id: "midnight-glass", name: "Midnight Glass", bg: "#0b0b10", c: ["#8b7cff", "#5ca0ff", "#8b7cff", "#5ca0ff", "#c3b8ff"], w1: "#8b7cff", w2: "#5ca0ff" },
  { id: "aurora", name: "Aurora", bg: "#07131a", c: ["#5ca0ff", "#3ef0c0", "#3ef0c0", "#a77bff", "#5ca0ff"], w1: "#3ef0c0", w2: "#5ca0ff" },
  { id: "ember", name: "Ember", bg: "#140b08", c: ["#ff7a3d", "#ffb36b", "#ff7a3d", "#ff4d2e", "#ff9a52"], w1: "#ff7a3d", w2: "#ff4d2e" },
];
const hexRgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const mixRgb = (a, b, p) => { const x = hexRgb(a), y = hexRgb(b); return x.map((v, i) => Math.round(lerp(v, y[i], p))); };
$("#tgrid").innerHTML = THEMES.map((th, i) => !i ? "" : `<button class="theme" id="theme${i}" aria-label="${th.name} theme"><span class="pv" style="background:linear-gradient(120deg, ${th.c[0]}, ${th.c[3]} 55%, ${th.c[1]}), ${th.bg}"></span><b>${th.name}</b><em></em></button>`).join("");
let lastTheme = "";
function themeFx(t) {
  const id = W.themeId ?? 0, m = easeIO(seg(t, ev("theme") + 0.05, ev("theme") + 0.95));
  const A = THEMES[0], B = THEMES[id];
  const css = VARS.map((v, i) => `${v}:rgb(${mixRgb(A.c[i], B.c[i], m)})`).join(";") +
    `;--w1:${mixRgb(A.w1, B.w1, m)};--w2:${mixRgb(A.w2, B.w2, m)};--bg:rgb(${mixRgb(A.bg, B.bg, m)})`;
  if (css === lastTheme) return;
  lastTheme = css;
  css.split(";").forEach((kv) => { const [k, v] = kv.split(":"); document.documentElement.style.setProperty(k, v); });
}

// Clicks
const now = () => (performance.now() - clock0) / 1000;
const expected = () => ORDER.find((k) => W[k] == null);
const chosen = {};
const SVC_IDS = ["spotify", "apple-music", "youtube-music", "soundcloud"];
function musicLevel(v) { try { if (master && ac) master.gain.setTargetAtTime(v, ac.currentTime, 0.3); } catch (e) { console.error(e); } }
function openService(i) {
  musicLevel(0); // the song they're about to play is the music now
  Promise.resolve(bridge.openService(SVC_IDS[i ?? 0])).catch((e) => { console.error(e); musicLevel(0.5); });
}
function skipService() {
  const t = now();
  if (W.svcOpen == null) W.svcOpen = t;
  W.svcId ??= 0;
  if (W.svcPlay == null) W.svcPlay = t;
  musicLevel(0.5);
}
// A real song started (any app): that completes the music step.
function gotTrack(track) {
  if (frozenT != null || W.go == null || W.svcPlay != null) return;
  const t = now(), ph = phaseAt(t);
  if (!ph || (ph.id !== "p5b" && ph.id !== "p5c") || t < ph.start) return;
  if (W.svcOpen == null) W.svcOpen = t;
  W.svcId ??= 0;
  W.track = track;
  W.svcPlay = t;
  chosen.svcPlay = true;
  musicLevel(0.5);
  sfx("svcPlay", t);
  Promise.resolve(bridge.toFront()).catch(console.error);
}
function choices() {
  return { scene: !!chosen.scene, lyrics: !!chosen.lyr, glow: !!chosen.glow, theme: chosen.theme ? THEMES[W.themeId].id : null };
}
function finish(apply) {
  if (!REAL) return;
  Promise.resolve(bridge.finish(apply ? choices() : { scene: false, lyrics: false, glow: false, theme: null })).catch(console.error);
}
function act(name, e, extra) {
  if (e) e.stopPropagation();
  if (frozenT != null) return;
  const t = now(), ph = phaseAt(t);
  if (!ph || ph.id === "done" || t < ph.start || t >= ph.end) return;
  if (name !== expected()) { W.miss = t; sfx("miss", t); return; }
  if (name === "theme") W.themeId = extra;
  if (name === "svcOpen") W.svcId = extra;
  W[name] = t;
  chosen[name] = true;
  sfx(name, t);
  if (name === "svcOpen" && REAL) openService(extra);
}
const onPress = (el, fn) => { el.onclick = fn; el.onkeydown = (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); fn(e); } }; };
$("#trayG").onclick = (e) => act(expected() === "tray2" ? "tray2" : "tray1", e);
$("#miScene").onclick = (e) => act("scene", e);
$("#miSettings").onclick = (e) => act("settings", e);
SECTIONS.forEach((_, i) => onPress($("#sec-" + i), (e) => act({ 0: "secLyr", 2: "secGlow", 4: "secSvc", 5: "secTheme" }[i] || null, e)));
SERVICES.forEach((_, i) => { $("#svcBtn" + i).onclick = (e) => act("svcOpen", e, i); });
$("#svcPlay").onclick = (e) => act("svcPlay", e);
$("#swGlow").onclick = (e) => act("glow", e);
$("#swLyr").onclick = (e) => act("lyr", e);
THEMES.forEach((_, i) => { if (i) $("#theme" + i).onclick = (e) => act("theme", e, i); });
$("#stage").addEventListener("click", () => act(null));
$("#coach").addEventListener("click", (e) => e.stopPropagation());

// ── Frame ───────────────────────────────────────────────────────────
function frame(t) {
  for (const a of actors) apply(a, t);
  toggleFx(t);
  ringAndEdge(t);
  drawFx(t);
  themeFx(t);
  const walking = t >= ev("go");
  $("#hold").classList.toggle("on", (t >= END && !walking) || t >= ev("closed") + 0.6);
  $("#go").style.display = walking ? "none" : "";
  $("#later").style.display = REAL && !walking ? "" : "none";
  $("#skip").textContent = walking ? "Skip tutorial (Esc)" : "Skip intro (Esc)";
  $("#skip").style.visibility = frozenT != null || (t >= END && !walking) || t >= ev("theme") ? "hidden" : "";
}

// ── Sound: synthesised on the same clock as the picture ──────────────
let ac = null, master = null, snd = null, bedTimer = 0;
function noiseBuf(secs) {
  const b = ac.createBuffer(1, ac.sampleRate * secs, ac.sampleRate), d = b.getChannelData(0);
  for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
  return b;
}
function reverb(secs = 2.6) {
  const len = ac.sampleRate * secs, b = ac.createBuffer(2, len, ac.sampleRate);
  for (let c = 0; c < 2; c++) { const d = b.getChannelData(c); for (let i = 0; i < len; i++) d[i] = (Math.random() * 2 - 1) * Math.pow(1 - i / len, 3); }
  const r = ac.createConvolver(); r.buffer = b; return r;
}
const N = (semi) => 440 * Math.pow(2, (semi - 9) / 12); // semitones from C4
const CHORDS = [ // F maj9, A min7, D min9, C add9 (2 s each)
  { root: N(-19), notes: [N(-7), N(-3), N(0), N(4)] },
  { root: N(-15), notes: [N(-3), N(0), N(4), N(7)] },
  { root: N(-22), notes: [N(-10), N(-7), N(-3), N(4)] },
  { root: N(-24), notes: [N(-12), N(-5), N(2), N(4)] },
];
const SCALE = [0, 2, 4, 7, 9, 12, 14, 16];
function music(offset) {
  ac = new (window.AudioContext || window.webkitAudioContext)();
  const comp = ac.createDynamicsCompressor(); comp.threshold.value = -14; comp.ratio.value = 4;
  master = ac.createGain(); master.gain.value = 0.85; master.connect(comp).connect(ac.destination);
  const verb = reverb(), vg = ac.createGain(); vg.gain.value = 0.3; verb.connect(vg).connect(master);
  const noise = noiseBuf(2);
  const t0 = ac.currentTime + 0.06 - offset;
  const at = (s) => t0 + s;
  const live = (s) => s >= offset - 0.02;
  const duck = ac.createGain(); duck.connect(master);

  const tone = (s, f, dur, vol, type = "triangle", wet = true) => {
    if (!live(s)) return;
    const o = ac.createOscillator(); o.type = type; o.frequency.value = f;
    const g = ac.createGain(); g.gain.setValueAtTime(0.0001, at(s)); g.gain.exponentialRampToValueAtTime(vol, at(s) + 0.008); g.gain.exponentialRampToValueAtTime(0.0001, at(s) + dur);
    o.connect(g).connect(master); if (wet) g.connect(verb); o.start(at(s)); o.stop(at(s) + dur + 0.05);
  };
  const noiseHit = (s, type, freq, q, vol, dur, dest = master) => {
    if (!live(s)) return;
    const n = ac.createBufferSource(); n.buffer = noise;
    const f = ac.createBiquadFilter(); f.type = type; f.frequency.value = freq; f.Q.value = q;
    const g = ac.createGain(); g.gain.setValueAtTime(vol, at(s)); g.gain.exponentialRampToValueAtTime(0.0001, at(s) + dur);
    n.connect(f).connect(g).connect(dest); n.start(at(s)); n.stop(at(s) + dur + 0.02);
  };
  // Whoosh: band-passed noise sweeping up (or down) under a morph.
  const whoosh = (s, dur, up = true, vol = 0.16) => {
    if (!live(s)) return;
    const n = ac.createBufferSource(); n.buffer = noise; n.loop = true;
    const f = ac.createBiquadFilter(); f.type = "bandpass"; f.Q.value = 2.2;
    f.frequency.setValueAtTime(up ? 400 : 3500, at(s)); f.frequency.exponentialRampToValueAtTime(up ? 4200 : 300, at(s) + dur);
    const g = ac.createGain(); g.gain.setValueAtTime(0.0001, at(s)); g.gain.exponentialRampToValueAtTime(vol, at(s) + dur * 0.6); g.gain.exponentialRampToValueAtTime(0.0001, at(s) + dur);
    n.connect(f).connect(g); g.connect(master); g.connect(verb); n.start(at(s)); n.stop(at(s) + dur + 0.05);
  };
  const riser = (a, b, vol = 0.16) => {
    if (!live(a)) return;
    const n = ac.createBufferSource(); n.buffer = noise; n.loop = true;
    const f = ac.createBiquadFilter(); f.type = "bandpass"; f.Q.value = 5;
    f.frequency.setValueAtTime(300, at(a)); f.frequency.exponentialRampToValueAtTime(6000, at(b));
    const g = ac.createGain(); g.gain.setValueAtTime(0.0001, at(a)); g.gain.exponentialRampToValueAtTime(vol, at(b) - 0.02); g.gain.setValueAtTime(0, at(b));
    n.connect(f).connect(g).connect(master); n.start(at(a)); n.stop(at(b) + 0.05);
  };
  const click = (s) => { noiseHit(s, "highpass", 3000, 0.7, 0.35, 0.03); tone(s, 1800, 0.05, 0.08, "sine", false); };
  const chime = (s, base, vol = 0.05) => { [0, 7, 12, 16].forEach((d, i) => tone(s + i * 0.03, base * Math.pow(2, d / 12), 1.6, vol, "sine")); };
  const sparkle = (s, n = 10, vol = 0.035) => { for (let i = 0; i < n; i++) tone(s + i * 0.035, N(24 + [0, 2, 4, 7, 9][i % 5] + 12 * Math.floor(i / 5)), 0.6, vol, "sine"); };
  const impact = (s, vol = 0.85) => {
    if (!live(s)) return;
    const o = ac.createOscillator(); o.frequency.setValueAtTime(95, at(s)); o.frequency.exponentialRampToValueAtTime(30, at(s) + 1);
    const g = ac.createGain(); g.gain.setValueAtTime(vol, at(s)); g.gain.exponentialRampToValueAtTime(0.001, at(s) + 1.3);
    o.connect(g).connect(master); o.start(at(s)); o.stop(at(s) + 1.4);
    noiseHit(s, "lowpass", 2200, 0.7, 0.45 * vol, 0.9, verb);
  };

  // Pad: soft and closed before the drop, opens up after it, and keeps going under the tutorial.
  const padF = ac.createBiquadFilter(); padF.type = "lowpass"; padF.Q.value = 0.7;
  padF.frequency.setValueAtTime(380, at(0)); padF.frequency.exponentialRampToValueAtTime(1100, at(DROP - 0.05)); padF.frequency.setValueAtTime(2200, at(DROP));
  padF.frequency.setValueAtTime(2200, at(BREAK[0])); padF.frequency.exponentialRampToValueAtTime(700, at(BREAK[1] - 0.05)); padF.frequency.setValueAtTime(2200, at(BREAK[1]));
  const padG = ac.createGain(); padG.gain.setValueAtTime(0.0001, at(0)); padG.gain.exponentialRampToValueAtTime(0.14, at(1.5));
  padF.connect(padG); padG.connect(duck); padG.connect(verb);
  const padChord = (k) => {
    const s = k * 2, ch = CHORDS[k % 4];
    for (const f of ch.notes) for (const det of [-8, 8]) {
      const o = ac.createOscillator(); o.type = "sawtooth"; o.frequency.value = f; o.detune.value = det;
      const g = ac.createGain(); g.gain.value = 0.09; o.connect(g).connect(padF);
      o.start(Math.max(ac.currentTime, at(s))); o.stop(at(s + 2) + 0.05);
    }
  };
  // One beat of drums and bass; soft = the quieter loop under the tutorial.
  const beatAt = (s, soft = false) => {
    if (!live(s)) return;
    const kv = soft ? 0.45 : 0.95;
    const o = ac.createOscillator(); o.frequency.setValueAtTime(150, at(s)); o.frequency.exponentialRampToValueAtTime(42, at(s) + 0.12);
    const g = ac.createGain(); g.gain.setValueAtTime(kv, at(s)); g.gain.exponentialRampToValueAtTime(0.001, at(s) + 0.4);
    o.connect(g).connect(master); o.start(at(s)); o.stop(at(s) + 0.42);
    duck.gain.setValueAtTime(soft ? 0.6 : 0.35, at(s)); duck.gain.linearRampToValueAtTime(1, at(s) + 0.26);
    const beatN = Math.round((s - DROP) / BEAT);
    if (!soft && s >= GLOW_AT && beatN % 2 === 1) noiseHit(s, "bandpass", 1700, 0.9, 0.5, 0.2);
    for (const h of [0, 0.5]) noiseHit(s + h * BEAT, "highpass", 7500, 0.7, (h ? 0.11 : 0.06) * (soft ? 0.6 : 1), h ? 0.08 : 0.04);
    const ch = CHORDS[Math.floor(s / 2) % 4];
    for (const h of [0, 0.5]) {
      const sb = s + h * BEAT;
      if (!live(sb)) continue;
      const bo = ac.createOscillator(); bo.type = "sawtooth"; bo.frequency.value = ch.root * 2;
      const bf = ac.createBiquadFilter(); bf.type = "lowpass"; bf.frequency.value = 280;
      const bg = ac.createGain(); bg.gain.setValueAtTime(0.0001, at(sb)); bg.gain.exponentialRampToValueAtTime(soft ? 0.14 : 0.26, at(sb) + 0.02); bg.gain.exponentialRampToValueAtTime(0.001, at(sb) + 0.24);
      bo.connect(bf).connect(bg).connect(duck); bo.start(at(sb)); bo.stop(at(sb) + 0.27);
    }
  };
  snd = { tone, click, chime, sparkle, whoosh, impact, beatAt, padChord, live };

  for (let k = 0; k * 2 < END; k++) if (k * 2 + 2 >= offset) padChord(k);
  // Word pops, rising with each word.
  L1.words.forEach((w, i) => tone(w.t, N(SCALE[i] + 12), 0.5, 0.09));
  chime(2.7, N(12));
  L2.words.forEach((w, i) => tone(w.t, N(SCALE[i] + 12), 0.35, 0.07));
  chime(10.75, N(14));
  // Morphs.
  whoosh(3.4, 0.7, false, 0.12); whoosh(4.2, 0.55, true, 0.1); whoosh(6.85, 0.4, true, 0.07);
  whoosh(GLOW_AT, 1.0, true, 0.2); whoosh(9.0, 0.5, false, 0.08);
  riser(4.6, DROP);
  click(DROP); impact(DROP); click(GLOW_AT); chime(GLOW_AT + 0.75, N(7));
  // Lyrics: the line lights up on a little melody, then the stars.
  whoosh(11.2, 0.45, false, 0.08);
  [0, 7, 12].forEach((d, i) => tone(LYR_IN + i * 0.05, N(19 + d), 1.2, 0.025, "sine"));
  KARA.forEach((s, i) => tone(s, N([19, 21, 19, 16][i]), 0.5, 0.08));
  [0, 1, 2].forEach((i) => tone(PILLS_IN + i * 0.08, N(24 + i * 2), 0.15, 0.035, "sine"));
  click(STARS_AT); sparkle(STARS_AT); chime(STARS_AT + 0.05, N(19), 0.04); whoosh(STARS_AT, 0.6, true, 0.1);
  // Camera pull-back and tilt.
  whoosh(PULL - 0.1, 1.0, false, 0.2); tone(PULL, 55, 1.2, 0.22, "sine", false); whoosh(TILT, 0.6, true, 0.06);
  [...L3a.words, ...L3b.words].forEach((w, i) => tone(w.t, N(SCALE[i + 2] + 12), 0.4, 0.07));
  // Carousel: one tick per card, rising.
  whoosh(SCN_OUT, 0.5, false, 0.08); whoosh(CAR0, 0.6, true, 0.1);
  STEPS.forEach((s, i) => { click(s); tone(s, N(12 + SCALE[i + 1]), 0.3, 0.06); });
  // Into the logo.
  riser(25.0, FLASH, 0.18); whoosh(COLLAPSE, 0.75, false, 0.14);
  impact(FLASH); chime(FLASH, N(12)); sparkle(FLASH + 0.05, 12, 0.03);
  L4.words.forEach((w, i) => tone(w.t, N(SCALE[i] + 12), 0.4, 0.07));
  chime(28.25, N(16));
  // Drums and bass from the press, with a break before the logo.
  for (let s = DROP; s < END; s += BEAT) if (!(s >= BREAK[0] && s < BREAK[1])) beatAt(s);
  // After END a quieter loop keeps going (for the end card and the tutorial).
  let nextBeat = DROP + Math.ceil((Math.max(END, offset) - DROP) / BEAT - 1e-6) * BEAT;
  let nextPad = Math.max(Math.ceil(END / 2), Math.floor(offset / 2));
  clearInterval(bedTimer);
  bedTimer = setInterval(() => {
    if (!ac) return;
    const t = now();
    while (nextBeat < t + 0.4) { if (nextBeat >= END) beatAt(nextBeat, true); nextBeat += BEAT; }
    while (nextPad * 2 < t + 0.6) { padChord(nextPad); nextPad++; }
  }, 60);
}
// Sounds for walkthrough clicks, played right now.
function sfx(kind, t) {
  if (!snd) return;
  const s = t + 0.02;
  try {
    if (kind === "miss") { snd.tone(s, 196, 0.25, 0.08, "sine", false); snd.tone(s + 0.09, 165, 0.3, 0.07, "sine", false); return; }
    snd.click(s);
    if (kind === "tray1" || kind === "tray2") { snd.whoosh(s, 0.25, true, 0.05); snd.chime(s, N(kind === "tray1" ? 12 : 14), 0.035); }
    if (kind === "scene") { snd.impact(s + 0.25, 0.45); snd.sparkle(s + 0.25); snd.chime(s + 0.25, N(16), 0.05); snd.whoosh(s, 0.5, true, 0.1); }
    if (kind === "settings") { snd.whoosh(s, 0.5, true, 0.12); snd.chime(s + 0.1, N(19), 0.045); }
    if (kind === "svcOpen") { snd.whoosh(s, 0.5, true, 0.12); snd.chime(s + 0.75, N(14), 0.04); }
    if (kind === "svcPlay") { snd.impact(s + 0.05, 0.5); snd.chime(s + 0.05, N(12), 0.05); snd.whoosh(s + 0.5, 0.5, false, 0.1); }
    if (kind === "lyr") { snd.whoosh(s, 0.5, true, 0.1); [0, 4, 7, 12].forEach((d, i) => snd.tone(s + 0.3 + i * 0.07, N(12 + d), 0.6, 0.05, "sine")); }
    if (kind === "secGlow" || kind === "secTheme" || kind === "secSvc" || kind === "secLyr") { snd.tone(s, N(kind === "secGlow" ? 24 : 26), 0.18, 0.04, "sine"); }
    if (kind === "glow") { snd.whoosh(s, 1.0, true, 0.2); snd.chime(s + 0.75, N(7)); snd.impact(s + 0.7, 0.35); }
    if (kind === "theme") { snd.whoosh(s, 0.9, true, 0.14); snd.sparkle(s + 0.05, 12, 0.03); snd.chime(s + 0.1, N(12), 0.05); }
    if (kind === "closed") { snd.chime(s, N(16), 0.05); }
  } catch (e) { console.error(e); }
}

// ── Play / skip / replay ────────────────────────────────────────────
let clock0 = 0, raf = 0;
function stopSound() { clearInterval(bedTimer); if (ac) ac.close().catch(() => {}); ac = null; snd = null; }
function startAt(offset) {
  stopSound();
  clock0 = performance.now() - offset * 1000;
  try { music(offset); if (ac.state !== "running") ac.resume().catch(() => {}); if (REAL && bridge.soundOn) Promise.resolve(bridge.soundOn()).catch(console.error); }
  catch (e) { console.error("intro sound:", e); } // silent, but the picture still plays
  cancelAnimationFrame(raf);
  loop();
}
function loop() {
  try { frame(now()); } catch (e) { console.error(e); }
  raf = requestAnimationFrame(loop);
}
// Reduced motion (Windows: Settings → Accessibility → Visual effects →
// Animation effects off): skip the video, start at "Let's set it up". The
// video stays one click away, and the tutorial's motion is calm.
function play() { $("#gate").classList.add("gone"); startAt(reduce ? END - 0.01 : 0); }
function replay() { W = {}; coachId = null; flyrLine = -1; for (const k in chosen) delete chosen[k]; startAt(0); }
function skip() {
  if (!clock0) return;
  const t = now();
  if (t >= ev("go")) { // finish the tutorial at once
    ORDER.forEach((k, i) => { if (W[k] == null) W[k] = t - 5 + i * 0.2; });
    W.themeId ??= 0; W.svcId ??= 0;
    return;
  }
  if (t < END) startAt(END - 0.01);
}
$("#gate").onclick = play;
$("#gate").onkeydown = (e) => { if (e.key === "Enter" || e.key === " ") play(); };
$("#skip").onclick = skip;
$("#replay").onclick = replay;
$("#later").onclick = () => finish(false);
$("#later").style.display = REAL ? "" : "none";
if (reduce) $("#replay").textContent = "Watch the video";
$("#go").onclick = () => {
  W = { go: now() }; coachId = null;
  if (master && ac) master.gain.setTargetAtTime(0.5, ac.currentTime, 0.6); // quieter while you play
};
addEventListener("keydown", (e) => { if (e.key === "Escape") skip(); });
addEventListener("resize", () => { fit(); if (frozenT != null) frame(frozenT); });

// ── Start: wait for the fonts, measure the words, then draw ──────────
// Check hooks: #t=8.6 shows that moment, frozen, no sound.
// #t=40&demo (or #demo to play it) runs the tutorial with scripted clicks.
let frozenT = null;
const hashT = location.hash.match(/t=([\d.]+)/);
fit();
Promise.all([
  document.fonts.load('640 100px "Bricolage Grotesque Variable"'),
  document.fonts.load('500 20px "Instrument Sans Variable"'),
]).catch(() => {}).then(() => document.fonts.ready).then(() => {
  lines.forEach((l) => l.measure());
  if (hashT) {
    frozenT = +hashT[1];
    $("#gate").classList.add("gone");
    frame(frozenT);
  } else frame(0);
});

  if (REAL && bridge.onPlaying) bridge.onPlaying(gotTrack);
}
