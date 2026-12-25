// @ts-nocheck
// Drop on Glow: while a file is dragged near the notch, the notch opens wide
// and Glow, hanging under it, pulls the file in like a little black hole (a
// warm disc, a lensed arc over its head, a stream of light toward the file,
// stars drifting in). Let go and Glow swallows it; then the notch becomes a
// box that asks what to do with the file.
//
//   const d = new Drop(canvas, { box: () => ..., rest: () => ... });
//   d.begin(restLook, files)   a drag reached the notch (files: {name, tag, col})
//   d.over(x, y)               where the drag is (window px)
//   d.leave()                  it went away
//   d.drop(x, y, files)        let go: swallow
//   d.close()                  the box is done: back to rest
//   d.frame(now)               step + draw; returns false once it's all back at rest
//
// Window px throughout; the notch is centred at x = canvas width / 2.
// Ported from the approved mockup (notch-drop, hanging version, 2026-12-13).
import { Glow } from "./engine";

const { sin, cos, abs, min, max, hypot, atan2, pow, PI, floor } = Math,
  TAU = PI * 2;
const cl = (x, a = 0, b = 1) => (x < a ? a : x > b ? b : x),
  lerp = (a, b, t) => a + (b - a) * t,
  sm = (a, b, x) => {
    x = cl((x - a) / (b - a));
    return x * x * (3 - 2 * x);
  };
const eout = (t) => 1 - pow(1 - t, 3);
function rng(s) {
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const hx = (h) => {
  h = String(h || "#888").trim().replace("#", "");
  if (h.length == 3) h = h.replace(/./g, "$&$&");
  const v = parseInt(h, 16) || 0;
  return [(v >> 16) & 255, (v >> 8) & 255, v & 255];
};
const mix = (a, b, t) => [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)];
const rgba = (c, a = 1) => `rgba(${c[0] | 0},${c[1] | 0},${c[2] | 0},${max(0, a)})`;
const WH = [255, 255, 255];
let PAL = { c1: [255, 122, 89], c2: [123, 77, 255], c3: [255, 211, 110] };
/** The song's colours, for the disc's light. */
export function setDropPalette(c1, c2, c3) {
  PAL = { c1: hx(c1), c2: hx(c2), c3: hx(c3) };
}

const DT = 1 / 120;
const SPIN = 1; // clockwise on screen
const spr2 = (s, t, k, d) => {
  s[1] += (k * (t - s[0]) - d * s[1]) * DT;
  s[0] += s[1] * DT;
};

export class Drop {
  constructor(cv, hooks = {}) {
    this.cv = cv;
    this.c = cv.getContext("2d");
    this.hooks = hooks;
    this.LB = document.createElement("canvas");
    this.LF = document.createElement("canvas");
    this.rm = typeof matchMedia != "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
    this.box = { w: 610, h: 206, r: 28, R: 15, gxOff: -305 + 56, gy: 54 };
    // Set: once it's swallowed, the notch springs to this look and stays there
    // (hooks.kept) instead of opening the box.
    this.to = null;
    this.S = null;
    this.ch = new Glow(1, 11, "idle");
    this.ch.bh = 0;
    this.last = 0;
    this.acc = 0;
  }

  get mode() {
    return this.S ? this.S.mode : "off";
  }
  get cx() {
    return (this.cv.clientWidth || 720) / 2;
  }

  /** A drag reached the notch. `rest` = the notch as it is now. */
  begin(rest, files) {
    if (!this.S) this.fresh(rest);
    const S = this.S;
    S.rest = rest;
    S.files = files;
    S.dragging = true;
    if (S.mode === "rest") this.setMode("catch");
  }
  over(x, y) {
    if (this.S) this.S.cur = [x, y];
  }
  leave() {
    const S = this.S;
    if (!S) return;
    S.dragging = false;
    S.cur = null;
    if (S.mode !== "catch") return;
    for (const p of S.flow) p.fade = S.T;
    this.setMode("rest");
    this.ch.set("confused");
  }
  drop(x, y, files) {
    const S = this.S;
    if (!S) return;
    S.dragging = false;
    if (files && files.length) S.files = files;
    S.cur = [x, y];
    this.swallow(S.files, x, y);
  }
  close() {
    if (!this.S) return;
    this.setMode("rest");
    this.ch.set("idle");
  }
  /** Glow's pose while the box is open ("think" while an answer comes). */
  pose(st) {
    if (this.S && this.S.mode === "box") this.ch.set(st);
  }

  fresh(rest) {
    const rnd = (this.rnd = rng(7));
    const ch = this.ch;
    ch.lod = 1;
    ch.set("idle");
    ch.bh = 0;
    const S = (this.S = {
      T: 0,
      mode: "rest",
      modeT: 0,
      cur: null,
      dragging: false,
      bh: 0,
      bhGoal: 0,
      files: [],
      rest,
      nw: [rest.w, 0],
      nh: [rest.h, 0],
      nr: [rest.r, 0],
      ny: [rest.y || 0, 0],
      gx: [rest.gx, 0],
      gy: [rest.gy, 0],
      gR: [rest.R, 0],
      a: { catch: 0, box: 0 },
      disc: [],
      flow: [],
      chips: [],
      shocks: [],
      flash: 0,
      timers: [],
      rib: 0,
      ribSrc: null,
      stars: [],
      starA: 0,
      calm: 0,
    });
    for (let i = 0; i < 110; i++) S.disc.push({ r: 1.45 + 2.3 * pow(rnd(), 1.5), a: rnd() * TAU, w: 0.03 + rnd() * 0.05, c: rnd() });
    const cx = this.cx;
    for (let i = 0; i < 90; i++) S.stars.push({ x: cx - 300 + rnd() * 600, y: rnd() * 150, z: 0.3 + rnd() * 0.7, tw: rnd() * TAU });
  }

  at(d, f) {
    this.S.timers.push([this.S.T + d, f]);
  }

  setMode(m) {
    const S = this.S;
    if (S.mode === m) return;
    S.mode = m;
    S.modeT = S.T;
    if (m === "catch") this.ch.set("pull");
    if (m === "rest") this.ch.cur = null;
  }

  look() {
    const S = this.S,
      cx = this.cx;
    if (S.mode === "catch" || S.mode === "swallow") {
      // A quarter of Glow stays up in the notch; it leans toward the file to peek at it.
      const lean = S.cur && S.mode === "catch" ? cl((S.cur[0] - cx) * 0.12, -46, 46) : 0;
      return { w: 600, h: 112, r: 30, y: 0, gx: cx + lean, gy: 127, R: 30 };
    }
    if (S.mode === "box") {
      const b = this.box;
      return { w: b.w, h: b.h, r: b.r, y: 0, gx: cx + b.gxOff, gy: b.gy, R: b.R };
    }
    return S.rest;
  }

  swallow(files, x, y) {
    const S = this.S;
    S.files = files;
    if (S.mode === "rest") this.setMode("catch");
    this.setMode("swallow");
    S.bhGoal = 1;
    const gx = S.gx[0],
      gy = S.gy[0];
    files.slice(0, 6).forEach((f, i, all) => {
      const x0 = x + i * 10,
        y0 = y + i * 8;
      S.chips.push({ f, x0, y0, t0: S.T + i * 0.14, dur: this.rm ? 0.35 : 0.85, r0: hypot(x0 - gx, y0 - gy), th0: atan2(y0 - gy, x0 - gx), u: 0, last: i === all.length - 1 });
    });
  }

  eaten(c) {
    const S = this.S,
      ch = this.ch;
    ch.squash(0.55);
    ch.kick(1.6);
    if (!c.last) return;
    this.at(0.06, () => {
      c.gone = true;
      S.chips.forEach((x) => (x.gone = true));
      ch.set("idle");
      ch.squash(1);
      ch.kick(3.2);
      S.shocks.push({ t0: S.T, u: 0 });
      S.flash = 1;
      S.bhGoal = 0;
      S.flow = [];
    });
    this.at(0.4, () => ch.set("happy"));
    if (this.to) {
      this.at(0.42, () => {
        S.rest = this.to;
        this.setMode("rest");
        this.hooks.kept?.();
      });
      return;
    }
    this.at(1.05, () => {
      this.setMode("box");
      this.hooks.box?.();
    });
    this.at(3.4, () => {
      if (S.mode === "box" && ch.st === "happy") ch.set("idle");
    });
  }

  chipPos(c, u) {
    const S = this.S,
      gx = S.gx[0],
      gy = S.gy[0];
    if (this.rm) return [lerp(c.x0, gx, u), lerp(c.y0, gy, u)];
    const r = c.r0 * pow(1 - u, 1.35),
      th = c.th0 + SPIN * 2.3 * PI * pow(u, 1.25);
    const flat = lerp(1, 0.38, pow(u, 0.8));
    return [gx + cos(th) * r, gy + sin(th) * r * flat];
  }

  step() {
    const S = this.S,
      ch = this.ch,
      rnd = this.rnd,
      rm = this.rm;
    S.T += DT;
    const tm = S.timers;
    S.timers = [];
    for (const e of tm) e[0] <= S.T ? e[1]() : S.timers.push(e);
    const L = this.look();
    if (S.mode === "catch" && S.cur) {
      const dist = hypot(S.cur[0] - S.gx[0], S.cur[1] - S.gy[0]);
      S.bhGoal = 0.42 + 0.58 * cl(1 - (dist - 40) / 360);
    } else if (S.mode !== "swallow") S.bhGoal = 0;
    S.bh += (S.bhGoal - S.bh) * (1 - pow(S.bhGoal > S.bh ? 0.02 : 0.1, DT));
    ch.bh = rm ? 0 : S.bh;
    const ribOn = (S.mode === "catch" && S.cur) || (S.mode === "swallow" && S.bhGoal > 0);
    S.rib += ((ribOn ? 1 : 0) - S.rib) * (1 - pow(ribOn ? 0.03 : 0.001, DT));
    const k = rm ? 400 : 190,
      dd = rm ? 40 : 21;
    spr2(S.nw, L.w, k, dd);
    spr2(S.nh, L.h, k, dd);
    spr2(S.nr, L.r, k, dd);
    spr2(S.ny, L.y || 0, k, dd);
    spr2(S.gx, L.gx, k, dd);
    spr2(S.gy, L.gy, k, dd);
    spr2(S.gR, L.R, k * 0.9, dd);
    for (const v of ["catch", "box"]) {
      const want = (v === S.mode || (v === "catch" && S.mode === "swallow" && S.T - S.modeT < 0.05)) && S.T - S.modeT > 0.12 ? 1 : 0;
      S.a[v] += (want - S.a[v]) * (1 - pow(want ? 0.0005 : 0.00001, DT));
    }
    const starOn = S.mode === "catch" || S.mode === "swallow";
    S.starA += ((starOn ? 1 : 0) - S.starA) * (1 - pow(starOn ? 0.01 : 0.0005, DT));
    const cx = this.cx;
    if (S.starA > 0.01)
      for (const st of S.stars) {
        const dx = S.gx[0] - st.x,
          dy = S.gy[0] - st.y,
          d = hypot(dx, dy) || 1,
          v = (6 + (900 * S.bh) / max(60, d)) * st.z;
        st.x += (dx / d) * v * DT + (-dy / d) * v * 0.35 * DT * SPIN;
        st.y += (dy / d) * v * DT * 0.8 + (dx / d) * v * 0.35 * DT * SPIN;
        if (d < S.gR[0] * 1.5) {
          const side = rnd() < 0.5 ? -1 : 1;
          st.x = cx + side * (200 + rnd() * 100);
          st.y = rnd() * S.nh[0];
        }
      }
    if (S.cur && S.mode === "catch") ch.cur = [(S.cur[0] - S.gx[0]) / S.gR[0], (S.cur[1] - S.gy[0]) / S.gR[0]];
    ch.update(DT);
    // the disc, the sparks, the chips
    const bh = rm ? 0 : S.bh;
    for (const p of S.disc) p.a += SPIN * (2.4 / pow(p.r, 1.5)) * (0.35 + 1.9 * bh) * DT;
    for (const p of S.flow) {
      const pull = 0.35 + bh * 1.4 + (S.mode === "swallow" ? 1.2 : 0);
      p.r -= (0.55 + 2.4 / p.r) * pull * DT;
      p.a += SPIN * (0.6 + 3.6 / pow(p.r, 1.25)) * pull * DT;
      p.life += DT;
    }
    S.flow = S.flow.filter((p) => p.r > 1.05 && !(p.fade && S.T - p.fade > 0.35));
    for (const c of S.chips) {
      c.u = cl((S.T - c.t0) / c.dur);
      if (c.u > 0 && c.u < 0.92 && !rm && rnd() < 0.7) {
        const [x, y] = this.chipPos(c, c.u),
          R = S.gR[0];
        const dx = (x - S.gx[0]) / R,
          dy = (y - S.gy[0]) / R;
        S.flow.push({ r: hypot(dx, dy), r0: hypot(dx, dy), a: atan2(dy, dx), flat: 1, c: rnd(), life: 0 });
      }
      if (c.u >= 1 && !c.eaten) {
        c.eaten = true;
        this.eaten(c);
      }
    }
    S.chips = S.chips.filter((c) => !c.gone);
    for (const s of S.shocks) s.u = (S.T - s.t0) / 0.55;
    S.shocks = S.shocks.filter((s) => s.u < 1);
    S.flash = max(0, S.flash - DT * 3.2);
    // Back at rest and still: done.
    // Opening onto a tab: the real notch takes over as soon as it's that size.
    const landed = this.to && S.rest === this.to;
    const near = landed ? 2 : 0.6;
    const still = S.mode === "rest" && abs(S.nw[0] - L.w) < near && abs(S.nh[0] - L.h) < near && abs(S.gR[0] - L.R) < near / 2 && S.starA < (landed ? 0.15 : 0.02) && !S.flow.length;
    S.calm = still ? S.calm + DT : 0;
  }

  /** Steps to `now` (ms) and draws. False once it's all back at rest. */
  frame(now) {
    if (!this.S) return false;
    const dt = this.last ? min(0.1, (now - this.last) / 1000) : DT;
    this.last = now;
    this.acc += dt;
    while (this.acc >= DT) {
      this.acc -= DT;
      this.step();
    }
    if (this.S.calm > (this.to && this.S.rest === this.to ? 0 : 0.25)) {
      this.S = null;
      this.last = 0;
      this.acc = 0;
      this.c.setTransform(1, 0, 0, 1, 0, 0);
      this.c.clearRect(0, 0, this.cv.width, this.cv.height);
      this.hooks.rest?.();
      return false;
    }
    this.render();
    return true;
  }

  /** The shape now (for the page's black box and the mouse area). */
  shape() {
    const S = this.S;
    if (!S) return null;
    return { w: S.nw[0], h: S.nh[0], r: max(0, S.nr[0]), y: S.ny[0], gx: S.gx[0], gy: S.gy[0], R: S.gR[0], a: S.a, bh: S.bh, mode: S.mode };
  }

  render() {
    const S = this.S,
      ch = this.ch,
      cv = this.cv,
      c = this.c;
    const W = cv.clientWidth,
      H = cv.clientHeight,
      dpr = devicePixelRatio || 1;
    // Not laid out yet (shown on the next frame): nothing to draw into.
    if (!W || !H) return;
    if (cv.width !== Math.round(W * dpr) || cv.height !== Math.round(H * dpr)) {
      cv.width = Math.round(W * dpr);
      cv.height = Math.round(H * dpr);
    }
    const k = dpr,
      cx = W / 2;
    c.setTransform(k, 0, 0, k, 0, 0);
    c.clearRect(0, 0, W, H);
    const gx = S.gx[0],
      gy = S.gy[0],
      R = S.gR[0],
      bh = this.rm ? 0 : S.bh,
      T = S.T;
    const tilt = 0.22,
      ra = -0.1,
      DOFF = 0.3;
    const P = (pr, pa, flat = tilt) => {
      const x = cos(pa) * pr,
        y = sin(pa) * pr * flat + DOFF * (1 - abs(cos(pa)));
      return [gx + (x * cos(ra) - y * sin(ra)) * R, gy + (x * sin(ra) + y * cos(ra)) * R];
    };
    const hot = mix(mix(PAL.c3, WH, 0.75), [255, 246, 228], 0.5),
      mid = mix(PAL.c3, PAL.c1, 0.5),
      cool = mix(PAL.c1, PAL.c2, 0.4);
    const dcol = (t, a) => rgba(t < 0.35 ? mix(hot, mid, t / 0.35) : mix(mid, cool, cl((t - 0.35) / 0.65)), a);
    const spinT = (r) => (SPIN * T * (0.5 + 1.6 * bh) * 2.2) / pow(r, 1.5);
    const swirl = (a, r) => 0.62 + 0.38 * sin(4 * (a - spinT(r)) + r * 6.3);
    const dopp = (a) => 1 + 0.75 * -cos(a);
    const layers = bh > 0.015;
    // stars inside the notch, drifting into Glow
    if (S.starA > 0.01) {
      const nw = S.nw[0],
        nh = S.nh[0],
        nr = max(0, S.nr[0]);
      c.save();
      c.beginPath();
      c.roundRect(cx - nw / 2, 0, nw, nh, [0, 0, nr, nr]);
      c.clip();
      for (const [x0, cc] of [
        [cx - nw / 2 + 40, PAL.c2],
        [cx + nw / 2 - 40, PAL.c1],
      ]) {
        const g = c.createRadialGradient(x0, nh * 0.6, 0, x0, nh * 0.6, 170);
        g.addColorStop(0, rgba(cc, 0.13 * S.starA));
        g.addColorStop(1, rgba(cc, 0));
        c.fillStyle = g;
        c.fillRect(x0 - 170, 0, 340, nh);
      }
      for (const st of S.stars) {
        const tw = 0.55 + 0.45 * sin(T * (1.3 + st.z * 2) + st.tw),
          rad = 0.6 + st.z * 1.1;
        const words = S.a.catch > 0.05 && (st.x < cx - nw / 2 + 250 || st.x > cx + nw / 2 - 260) && st.y < nh - 18 ? 1 - 0.75 * S.a.catch : 1;
        c.fillStyle = rgba(mix(WH, PAL.c3, 0.25 * (1 - st.z)), S.starA * (0.25 + 0.6 * st.z) * tw * words);
        c.beginPath();
        c.arc(st.x, st.y, rad, 0, TAU);
        c.fill();
      }
      c.restore();
    }
    if (bh > 0.015) {
      const g = c.createRadialGradient(gx, gy, R * 1.1, gx, gy, R * 2.4);
      g.addColorStop(0, rgba([4, 3, 8], 0.9 * bh));
      g.addColorStop(1, "rgba(4,3,8,0)");
      c.fillStyle = g;
      c.beginPath();
      c.arc(gx, gy, R * 2.4, 0, TAU);
      c.fill();
    }
    const { LB, LF } = this;
    if (layers) {
      for (const L of [LB, LF]) {
        if (L.width !== cv.width || L.height !== cv.height) {
          L.width = cv.width;
          L.height = cv.height;
        }
        const x = L.getContext("2d");
        x.setTransform(k, 0, 0, k, 0, 0);
        x.clearRect(0, 0, W, H);
        x.globalCompositeOperation = "lighter";
        x.lineCap = "butt";
      }
      const b = LB.getContext("2d"),
        f = LF.getContext("2d");
      let g = b.createRadialGradient(gx, gy, R * 0.8, gx, gy, R * 5);
      g.addColorStop(0, rgba(mid, 0.18 * bh));
      g.addColorStop(0.4, rgba(cool, 0.07 * bh));
      g.addColorStop(1, rgba(cool, 0));
      b.fillStyle = g;
      b.fillRect(gx - 5 * R, gy - 5 * R, 10 * R, 10 * R);
      // the flat disc: far half behind Glow, near half in front
      const NR = 34,
        r0 = 1.45,
        r1 = 5.4,
        SEG = 40;
      for (let i = 0; i < NR; i++) {
        const r = r0 + ((r1 - r0) * i) / (NR - 1),
          t = (r - r0) / (r1 - r0),
          fall = sm(0, 0.05, t) * (1 - sm(0.25, 1, t)) * (1.5 - t * 0.9);
        for (let j = 0; j < SEG; j++) {
          const a0 = (j / SEG) * TAU,
            a1 = ((j + 1) / SEG) * TAU,
            am = (a0 + a1) / 2,
            x = sin(am) > 0 ? f : b;
          const over = x === f && abs(cos(am) * r) < 1.15 ? 0.55 : 1;
          x.strokeStyle = dcol(t, bh * 0.25 * over * fall * swirl(am, r) * dopp(am));
          x.lineWidth = ((r1 - r0) / NR) * R * 1.5;
          x.beginPath();
          for (let q = 0; q <= 3; q++) {
            const [px, py] = P(r, lerp(a0, a1, q / 3));
            q ? x.lineTo(px, py) : x.moveTo(px, py);
          }
          x.stroke();
        }
      }
      // the far side of the disc, bent up over Glow's head, and a thin copy under it
      const arc = (x, ra0, ra1, n, top, alpha) => {
        for (let i = 0; i < n; i++) {
          const rr = ra0 + ((ra1 - ra0) * i) / n,
            t = i / n,
            A = alpha * pow(1 - t, 1.3);
          for (let j = 0; j < 24; j++) {
            const a0 = (top ? PI : 0) + (j / 24) * PI,
              a1 = a0 + PI / 24,
              am = (a0 + a1) / 2;
            x.strokeStyle = dcol(t * 0.6, bh * A * swirl(am, 1.6 + t) * dopp(am));
            x.lineWidth = ((ra1 - ra0) / n) * R * 1.6;
            x.beginPath();
            x.ellipse(gx, gy, rr * R, rr * R * (top ? 1.02 : 0.96), ra, a0, a1);
            x.stroke();
          }
        }
      };
      arc(b, 1.42, 2.6, 16, true, 0.3);
      arc(b, 1.37, 1.7, 7, false, 0.22);
      b.strokeStyle = rgba(hot, 0.6 * bh);
      b.lineWidth = 1.2;
      b.beginPath();
      b.arc(gx, gy, 1.34 * R * (ch.v?.sc || 1), 0, TAU);
      b.stroke();
      for (const p of S.disc) {
        const x = sin(p.a) > 0 ? f : b,
          [px, py] = P(p.r, p.a),
          rad = (0.05 + p.w) * R * 0.55;
        g = x.createRadialGradient(px, py, 0, px, py, rad);
        g.addColorStop(0, dcol(cl((p.r - 1.4) / 2.4), 0.55 * bh * dopp(p.a) * 0.6));
        g.addColorStop(1, dcol(1, 0));
        x.fillStyle = g;
        x.fillRect(px - rad, py - rad, rad * 2, rad * 2);
      }
      // the stream: light torn off toward the file, spiralling into the disc
      let src = null;
      if (S.mode === "swallow") {
        const fl = S.chips.find((q) => !q.eaten && q.u > 0);
        if (fl) src = this.chipPos(fl, fl.u);
      } else if (S.cur) src = S.cur;
      if (src) S.ribSrc = src;
      else src = S.ribSrc;
      if (src && S.rib > 0.01) {
        let dx = (src[0] - gx) / R,
          dy = (src[1] - gy) / R;
        const cr = cos(-ra),
          sr = sin(-ra);
        [dx, dy] = [dx * cr - dy * sr, dx * sr + dy * cr];
        const R0 = cl(hypot(dx, dy), 2.6, 14),
          A0 = atan2(dy, dx);
        for (const [off, rk, wk] of [
          [0, 1, 1],
          [0.22, 0.93, 0.55],
        ]) {
          const pts = [];
          for (let q = 0; q <= 56; q++) {
            const u = q / 56;
            pts.push([P(lerp(R0 * rk, 2.1, pow(u, 0.75)), A0 + off * (1 - u) + SPIN * 2.1 * pow(u, 1.35), lerp(1, tilt, pow(u, 0.55))), u]);
          }
          f.lineCap = "round";
          for (const [w, a] of [
            [9, 0.07],
            [4.5, 0.16],
            [1.8, 0.45],
          ]) {
            for (let q = 1; q < pts.length; q++) {
              const u = pts[q][1];
              f.strokeStyle = dcol(0.75 - 0.6 * u, a * S.rib * bh * wk * sm(0, 0.22, u));
              f.lineWidth = ((w * wk * R) / 21) * (1 - 0.45 * u);
              f.beginPath();
              f.moveTo(pts[q - 1][0][0], pts[q - 1][0][1]);
              f.lineTo(pts[q][0][0], pts[q][0][1]);
              f.stroke();
            }
          }
          for (let i = 0; i < 9; i++) {
            const u = (T * (0.35 + 0.5 * bh) + i / 9 + off) % 1,
              q = min(55, floor(u * 56)),
              [px, py] = pts[q][0],
              rad = (3.2 * R) / 21;
            g = f.createRadialGradient(px, py, 0, px, py, rad);
            g.addColorStop(0, rgba(hot, 0.8 * S.rib * bh * wk * sm(0, 0.2, u)));
            g.addColorStop(1, rgba(hot, 0));
            f.fillStyle = g;
            f.fillRect(px - rad, py - rad, rad * 2, rad * 2);
          }
        }
      }
      for (const p of S.flow) {
        const fl = lerp(tilt, p.flat, cl((p.r - 1.4) / max(0.1, p.r0 - 1.4))),
          [px, py] = P(p.r, p.a, fl),
          rad = (2.6 * R) / 21;
        g = f.createRadialGradient(px, py, 0, px, py, rad);
        g.addColorStop(0, dcol(0.2 + p.c * 0.6, 0.7 * cl(p.life / 0.15) * cl((p.r - 1.05) / 0.5)));
        g.addColorStop(1, dcol(1, 0));
        f.fillStyle = g;
        f.fillRect(px - rad, py - rad, rad * 2, rad * 2);
      }
    }
    const bloom = (L) => {
      c.save();
      c.setTransform(1, 0, 0, 1, 0, 0);
      c.globalCompositeOperation = "lighter";
      c.filter = `blur(${(R * 0.4 * k).toFixed(1)}px)`;
      c.globalAlpha = 0.8;
      c.drawImage(L, 0, 0);
      c.filter = "none";
      c.globalAlpha = 0.9;
      c.drawImage(L, 0, 0);
      c.restore();
    };
    if (layers) bloom(LB);
    c.save();
    c.translate(gx, gy);
    c.scale(R, R);
    ch.draw(c, R * k);
    c.restore();
    if (layers) bloom(LF);
    for (const ci of S.chips) {
      if (ci.u <= 0 && S.T < ci.t0) {
        this.drawChip(ci, ci.x0, ci.y0, 0, 1, 1, 1);
        continue;
      }
      const u = ci.u;
      if (ci.gone || u >= 1) continue;
      const [x, y] = this.chipPos(ci, u),
        [x2, y2] = this.chipPos(ci, min(1, u + 0.02));
      const tan = atan2(y2 - y, x2 - x),
        rot = this.rm ? 0 : lerp(0, tan, sm(0, 0.35, u));
      const kk = this.rm ? 1 - u : pow(1 - u, 1.15) * 0.95 + 0.05;
      const sx = this.rm ? 1 : 1 + 1.7 * u * u,
        sy = this.rm ? 1 : 1 - 0.72 * u * u;
      this.drawChip(ci, x, y, rot, kk * sx, kk * sy, u > 0.8 ? 1 - (u - 0.8) / 0.2 : 1);
    }
    if (S.flash > 0) {
      const g = c.createRadialGradient(gx, gy, 0, gx, gy, 2.6 * R);
      g.addColorStop(0, rgba(WH, 0.55 * S.flash));
      g.addColorStop(1, rgba(WH, 0));
      c.fillStyle = g;
      c.fillRect(gx - 3 * R, gy - 3 * R, 6 * R, 6 * R);
    }
    for (const s of S.shocks) {
      const rr = lerp(1.2, 6, eout(s.u));
      c.save();
      c.globalCompositeOperation = "lighter";
      c.filter = `blur(${(3 + 5 * s.u) * k}px)`;
      c.strokeStyle = rgba(mix(PAL.c3, WH, 0.4), 0.8 * (1 - s.u));
      c.lineWidth = 6 * (1 - s.u) + 2;
      c.beginPath();
      c.ellipse(gx, gy, rr * R, rr * R * 0.5, -0.1, 0, TAU);
      c.stroke();
      c.restore();
    }
    c.setTransform(1, 0, 0, 1, 0, 0);
  }

  drawChip(ci, x, y, rot, sx, sy, alpha) {
    const c = this.c,
      f = ci.f;
    c.save();
    c.globalAlpha = alpha;
    c.translate(x, y);
    c.rotate(rot);
    c.scale(sx, sy);
    c.font = "600 13px 'Segoe UI', sans-serif";
    const name = f.name.length > 30 ? f.name.slice(0, 29) + "…" : f.name;
    const tw = c.measureText(name).width;
    const w = 48 + tw + 16,
      h = 44;
    c.translate(-w / 2, -h / 2);
    c.fillStyle = "rgba(22,20,30,.96)";
    c.beginPath();
    c.roundRect(0, 0, w, h, 12);
    c.fill();
    c.fillStyle = "#f4f2f7";
    c.beginPath();
    c.roundRect(10, 6, 25, 32, [3, 8, 3, 3]);
    c.fill();
    c.fillStyle = f.col || "#565a6b";
    c.beginPath();
    c.roundRect(6, 22, 26, 11, 2);
    c.fill();
    c.fillStyle = "#fff";
    c.font = "800 8.5px 'Segoe UI', sans-serif";
    c.fillText(f.tag || "FILE", 9, 30.5);
    c.fillStyle = "#f4f1fb";
    c.font = "600 13px 'Segoe UI', sans-serif";
    c.fillText(name, 46, 27);
    c.restore();
  }
}
