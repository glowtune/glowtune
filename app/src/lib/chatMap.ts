// The little night map on a "shared place" card in the Messages lyrics: our
// own drawing of a street map (blocks with building footprints, parks, a
// river, side streets, main roads with casings, one expressway, made-up
// street names), with a route along the streets that draws itself while the
// line is sung, a "you" dot with a soft halo, and a round marker with a note
// at the end. No map service; the same seed always draws the same streets.
import type { Rgb } from "./lyricKit";

export type MapInk = { land: Rgb; park: Rgb; water: Rgb; route: Rgb };

const NAMES = ["Harbor Ave", "Linden St", "Vale Rd", "Marlow St", "Echo Ave", "Juniper Rd", "Calder St", "Rook Ave", "Fenwick St", "Ardent Way", "Bellamy St", "Quarry Rd"];

/** Well-mixed random numbers from a seed (small seeds included). */
function rand(seed: number) {
  let s = (Math.abs(Math.floor(seed * 2654435761)) % 2147483646) + 1;
  const next = () => ((s = (s * 16807) % 2147483647) - 1) / 2147483646;
  next();
  next();
  return next;
}
const C = (c: Rgb | number[], a = 1) => `rgba(${c.map((v) => Math.round(Math.max(0, Math.min(255, v)))).join(",")},${a})`;
const add = (c: Rgb, d: number): Rgb => [c[0] + d, c[1] + d, c[2] + d];
type Pt = [number, number];

export function chatMap(canvas: HTMLCanvasElement, seed: number, title: string) {
  const dpr = Math.min(2, devicePixelRatio || 1);
  const W = Math.round((canvas.clientWidth || 380) * dpr),
    H = Math.round((canvas.clientHeight || 170) * dpr),
    u = dpr;
  canvas.width = W;
  canvas.height = H;
  const g = canvas.getContext("2d")!;
  const r = rand(seed * 977 + 13);
  const base = document.createElement("canvas");
  base.width = W;
  base.height = H;
  const b = base.getContext("2d")!;

  // Streets: irregular spacing, some of them main roads.
  type Street = { v: number; main: boolean };
  const streets = (span: number, lo: number, hi: number) => {
    const out: Street[] = [];
    for (let v = -r() * lo; v < span + hi; v += lo + r() * (hi - lo)) out.push({ v, main: false });
    for (let k = 2 + Math.floor(r() * 2); k < out.length; k += 3 + Math.floor(r() * 2)) out[k].main = true;
    return out;
  };
  const xs = streets(W, 38 * u, 62 * u),
    ys = streets(H, 30 * u, 46 * u);
  const name = () => NAMES[Math.floor(r() * NAMES.length)];
  const river = { y: H * (0.18 + r() * 0.64), amp: 8 * u + r() * 10 * u, w: 16 * u + r() * 8 * u, ph: r() * 6 };
  const riverY = (x: number) => river.y + Math.sin(x / (110 * u) + river.ph) * river.amp + (x / W - 0.5) * 30 * u;
  const hwy = { y0: H * r(), y1: H * r(), bend: (r() - 0.5) * H * 0.8 };
  const hwyAt = (k: number): Pt => [-40 * u + k * (W + 80 * u), hwy.y0 + (hwy.y1 - hwy.y0) * k + hwy.bend * 4 * k * (1 - k)];
  const labels: [string, number, number][] = [];
  const mh = ys.find((s) => s.main && s.v > 20 * u && s.v < H - 20 * u),
    mv = xs.find((s) => s.main && s.v > W * 0.55 && s.v < W - 20 * u);
  if (mh) labels.push([name(), W * (0.08 + r() * 0.3), mh.v]);
  if (mv) labels.push([name(), mv.v, H * (0.25 + r() * 0.3)]);

  function drawBase(ink: MapInk) {
    const block = add(ink.land, 7),
      building = add(ink.land, 16),
      minor = add(ink.land, 34),
      main = add(ink.land, 58),
      casing = add(ink.land, -6);
    b.fillStyle = C(ink.land);
    b.fillRect(0, 0, W, H);
    // Blocks: buildings, sometimes a park.
    for (let i = 0; i + 1 < xs.length; i++)
      for (let j = 0; j + 1 < ys.length; j++) {
        const x0 = xs[i].v + 3.5 * u,
          x1 = xs[i + 1].v - 3.5 * u,
          y0 = ys[j].v + 3.5 * u,
          y1 = ys[j + 1].v - 3.5 * u;
        if (x1 - x0 < 8 || y1 - y0 < 8) continue;
        const rr = rand((i + 1) * 131 + (j + 1) * 7 + seed * 31);
        if (rr() < 0.09) {
          b.fillStyle = C(ink.park);
          b.beginPath();
          b.roundRect(x0, y0, x1 - x0, y1 - y0, 4 * u);
          b.fill();
          continue;
        }
        b.fillStyle = C(block);
        b.beginPath();
        b.roundRect(x0, y0, x1 - x0, y1 - y0, 3 * u);
        b.fill();
        b.fillStyle = C(building);
        const cols = 1 + Math.floor(rr() * 3),
          rows = 1 + Math.floor(rr() * 2);
        const gw = (x1 - x0) / cols,
          gh = (y1 - y0) / rows;
        for (let a = 0; a < cols; a++)
          for (let c = 0; c < rows; c++)
            if (rr() < 0.8) b.fillRect(x0 + a * gw + 1.5 * u, y0 + c * gh + 1.5 * u, gw - 3 * u - rr() * 4 * u, gh - 3 * u - rr() * 4 * u);
      }
    // The river.
    b.fillStyle = C(ink.water);
    b.beginPath();
    for (let x = -10; x <= W + 10; x += 6) b.lineTo(x, riverY(x) - river.w / 2);
    for (let x = W + 10; x >= -10; x -= 6) b.lineTo(x, riverY(x) + river.w / 2);
    b.fill();
    // Roads: casings first, then fills; side streets, main roads, the expressway.
    const road = (isMain: boolean, width: number, col: Rgb, withCasing: boolean) => {
      b.lineCap = "butt";
      for (const pass of withCasing ? [0, 1] : [1]) {
        b.strokeStyle = pass ? C(col) : C(casing);
        b.lineWidth = pass ? width : width + 3 * u;
        for (const s of xs)
          if (s.main === isMain) {
            b.beginPath();
            b.moveTo(s.v, -5);
            b.lineTo(s.v, H + 5);
            b.stroke();
          }
        for (const s of ys)
          if (s.main === isMain) {
            b.beginPath();
            b.moveTo(-5, s.v);
            b.lineTo(W + 5, s.v);
            b.stroke();
          }
      }
    };
    road(false, 2.6 * u, minor, false);
    road(true, 5 * u, main, true);
    b.lineCap = "round";
    b.lineJoin = "round";
    for (const [w, col, a] of [
      [9 * u, casing, 1],
      [6 * u, [150, 122, 80] as Rgb, 0.75],
    ] as [number, Rgb, number][]) {
      b.strokeStyle = C(col, a);
      b.lineWidth = w;
      b.beginPath();
      for (let k = 0; k <= 1.0001; k += 0.02) b.lineTo(...hwyAt(k));
      b.stroke();
    }
    // Street names along two main roads, with a halo so they read.
    b.font = `600 ${9.5 * u}px "Instrument Sans Variable", system-ui, sans-serif`;
    b.textBaseline = "middle";
    labels.forEach(([text, x, y], k) => {
      b.save();
      b.translate(x, y);
      b.rotate(k === 1 ? -Math.PI / 2 : 0);
      b.strokeStyle = C(main);
      b.lineWidth = 3 * u;
      b.strokeText(text, 0, 0);
      b.fillStyle = "rgba(190,192,200,1)";
      b.fillText(text, 0, 0);
      b.restore();
    });
  }

  // The route: along the streets, every turn a real turn.
  const inside = (arr: Street[], lo: number, hi: number) => arr.map((_, i) => i).filter((i) => arr[i].v > lo && arr[i].v < hi);
  const cx = inside(xs, W * 0.08, W * 0.9),
    cy = inside(ys, H * 0.18, H * 0.85);
  let ix = cx[0] ?? 0,
    iy = cy[Math.floor(r() * cy.length)] ?? 0;
  const pts: Pt[] = [[xs[ix].v, ys[iy].v]];
  for (let k = 0; k < 5; k++) {
    if (k % 2 === 0) ix = Math.min(cx[cx.length - 1] ?? ix, ix + 2 + Math.floor(r() * 2));
    else {
      const opts = cy.filter((j) => Math.abs(j - iy) >= 1 && Math.abs(j - iy) <= 2);
      iy = opts[Math.floor(r() * opts.length)] ?? iy;
    }
    pts.push([xs[ix].v, ys[iy].v]);
  }
  const lens = pts.slice(1).map((p, i) => Math.hypot(p[0] - pts[i][0], p[1] - pts[i][1]));
  const total = lens.reduce((a, c) => a + c, 0) || 1;
  function along(k: number): { i: number; p: Pt } {
    let d = k * total;
    for (let i = 0; i < lens.length; i++) {
      if (d <= lens[i] || i === lens.length - 1) {
        const f = lens[i] ? Math.min(1, d / lens[i]) : 1;
        return { i, p: [pts[i][0] + (pts[i + 1][0] - pts[i][0]) * f, pts[i][1] + (pts[i + 1][1] - pts[i][1]) * f] };
      }
      d -= lens[i];
    }
    return { i: 0, p: pts[0] };
  }
  const path = (upto?: { i: number; p: Pt }) => {
    g.beginPath();
    g.moveTo(...pts[0]);
    if (!upto) return pts.slice(1).forEach((p) => g.lineTo(...p));
    for (let i = 1; i <= upto.i; i++) g.lineTo(...pts[i]);
    g.lineTo(...upto.p);
  };

  let inkShown: MapInk | null = null;
  return {
    /** Draws the map with the route `k` (0..1) of the way; `pulse` 0..1 breathes the halo. */
    draw(k: number, ink: MapInk, pulse: number) {
      if (ink !== inkShown) {
        inkShown = ink;
        drawBase(ink);
      }
      const me = ink.route;
      const head = along(Math.max(0, Math.min(1, k)));
      g.drawImage(base, 0, 0);
      g.lineCap = g.lineJoin = "round";
      // The whole trip, faint; the part already sung, solid with a casing.
      g.strokeStyle = C(me.map((v) => v * 0.45), 0.95);
      g.lineWidth = 7.5 * u;
      path();
      g.stroke();
      g.strokeStyle = C(me, 0.6);
      g.lineWidth = 4.5 * u;
      path();
      g.stroke();
      g.strokeStyle = C(me.map((v) => v * 0.55));
      g.lineWidth = 8 * u;
      path(head);
      g.stroke();
      g.strokeStyle = C(me);
      g.lineWidth = 5 * u;
      path(head);
      g.stroke();
      // Start: a small ring.
      g.fillStyle = C(add(ink.land, -6));
      g.beginPath();
      g.arc(...pts[0], 5.5 * u, 0, 7);
      g.fill();
      g.fillStyle = "#fff";
      g.beginPath();
      g.arc(...pts[0], 3.5 * u, 0, 7);
      g.fill();
      // The end: a round marker on a short stem, a note inside, the song's name beside it.
      const [ex, ey] = pts[pts.length - 1];
      const R = 12 * u,
        top = ey - 20 * u;
      g.fillStyle = "rgba(0,0,0,0.35)";
      g.beginPath();
      g.ellipse(ex, ey + u, 5 * u, 2 * u, 0, 0, 7);
      g.fill();
      g.strokeStyle = "#fff";
      g.lineWidth = 2.2 * u;
      g.beginPath();
      g.moveTo(ex, ey);
      g.lineTo(ex, top + R);
      g.stroke();
      g.fillStyle = "#fff";
      g.beginPath();
      g.arc(ex, top, R + 2 * u, 0, 7);
      g.fill();
      g.fillStyle = C(me.map((v) => v * 0.85));
      g.beginPath();
      g.arc(ex, top, R, 0, 7);
      g.fill();
      g.fillStyle = "#fff";
      g.beginPath();
      g.ellipse(ex - 2.5 * u, top + 4 * u, 3.2 * u, 2.5 * u, -0.4, 0, 7);
      g.fill();
      g.fillRect(ex + 0.3 * u, top - 6 * u, 1.8 * u, 10 * u);
      g.beginPath();
      g.moveTo(ex + 0.3 * u, top - 6 * u);
      g.quadraticCurveTo(ex + 6 * u, top - 4 * u, ex + 5 * u, top + 0.5 * u);
      g.lineTo(ex + 2 * u, top - 3 * u);
      g.fill();
      g.font = `650 ${11.5 * u}px "Instrument Sans Variable", system-ui, sans-serif`;
      g.textBaseline = "middle";
      const right = ex < W * 0.7;
      g.textAlign = right ? "left" : "right";
      const lx = ex + (right ? R + 7 * u : -R - 7 * u);
      g.strokeStyle = C(ink.land, 0.9);
      g.lineWidth = 3.5 * u;
      g.strokeText(title, lx, top);
      g.fillStyle = "#fff";
      g.fillText(title, lx, top);
      g.textAlign = "left";
      // You: a white-rimmed dot with a soft halo.
      const [hx, hy] = head.p;
      g.fillStyle = C(me, 0.18 + 0.1 * pulse);
      g.beginPath();
      g.arc(hx, hy, (14 + 4 * pulse) * u, 0, 7);
      g.fill();
      g.shadowColor = "rgba(0,0,0,0.5)";
      g.shadowBlur = 6 * u;
      g.fillStyle = "#fff";
      g.beginPath();
      g.arc(hx, hy, 8 * u, 0, 7);
      g.fill();
      g.shadowBlur = 0;
      g.fillStyle = C(me);
      g.beginPath();
      g.arc(hx, hy, 5.5 * u, 0, 7);
      g.fill();
    },
  };
}
