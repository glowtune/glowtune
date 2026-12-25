<script lang="ts">
  // Two bright wallpapers made from the album cover itself, each drawn by one
  // WebGL shader. Both keep the whole cover in view (fitted to the screen's
  // height, its sides melting into a soft blurred copy of itself, like the
  // Aurora wallpaper), and both stay light and open: a dark cover is lifted
  // toward its own lively colours instead of going black.
  //
  //   caustics   the cover seen through slowly moving water: the picture
  //              wobbles a little and nets of sunlight slide across it. The
  //              light brightens on the kick.
  //   thinfilm   a soap-bubble sheen drifting over the cover, its colour
  //              bands following the cover's own shapes, tinted toward the
  //              song's colours. Brightens a touch on the kick.
  //
  // One pass at half the screen's size, at most 30 frames a second, one
  // still frame while the song is paused, the scene is covered or motion is
  // off. A new song's cover fades in over the old one. Nothing is stored.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { kickEnvelope, lyricColors } from "./lyricKit";
  import FittedCover from "./FittedCover.svelte";

  export type LightLook = "caustics" | "thinfilm";
  let {
    colors,
    src,
    running,
    look,
    beat = true,
  }: {
    /** The song's colours (hex). */
    colors: string[];
    /** The cover. */
    src: string | null;
    running: boolean;
    look: LightLook;
    beat?: boolean;
  } = $props();

  let canvas: HTMLCanvasElement | undefined = $state();
  let glOk = $state(true);

  const VS = `#version 300 es
void main(){ vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2)); gl_Position = vec4(p * 2. - 1., 0., 1.); }`;

  const FS = `#version 300 es
precision highp float;
uniform sampler2D uSa; uniform sampler2D uSb;
uniform vec2 uRes; uniform float uT, uKick, uMode, uMix, uAspA, uAspB, uLiftA, uLiftB;
uniform vec3 uA1, uA2, uB1, uB2;
out vec4 o;
const float TAU = 6.28318530718;
float luma(vec3 c){ return dot(c, vec3(.2126, .7152, .0722)); }

// Dark covers are opened up: a lightness floor, and the darkest parts take
// the cover's own lively colours.
vec3 openUp(vec3 c, float lift, vec3 ta, vec3 tb){
  float l = luma(c);
  float l2 = mix(l, .42 + .58 * l, lift);
  vec3 scaled = c * (l2 / max(l, .06));
  vec3 tint = mix(ta, tb, smoothstep(.0, .5, l));
  vec3 lit = tint * (l2 / max(luma(tint), .25));
  vec3 r = mix(scaled, lit, smoothstep(.24, .0, l) * lift);
  float lr = luma(r);
  r = mix(vec3(lr), r, 1. + .25 * lift);
  return clamp(r, 0., 1.);
}

// The whole cover, fitted to the height; its sides melt into a soft copy.
vec3 artSide(sampler2D s, vec2 q, float asp, float lod){
  vec2 uv = vec2(.5 + q.x / asp, .5 + q.y);
  float edge = abs(uv.x - .5);
  vec3 sharp = textureLod(s, uv, lod).rgb;
  vec3 soft = textureLod(s, vec2(.5 + (uv.x - .5) * .55, .5 + (uv.y - .5) * .55), 6.2).rgb;
  return mix(sharp, soft, smoothstep(.47, .66, edge));
}
vec3 art(vec2 q, float lod){
  vec3 b = openUp(artSide(uSb, q, uAspB, lod), uLiftB, uB1, uB2);
  if (uMix >= .999) return b;
  vec3 a = openUp(artSide(uSa, q, uAspA, lod), uLiftA, uA1, uA2);
  return mix(a, b, uMix);
}
vec3 accent1(){ return mix(uA1, uB1, uMix); }
vec3 accent2(){ return mix(uA2, uB2, uMix); }

float h(vec2 p, float t){
  float a = sin(p.x * 2.1 + t * .6 + sin(p.y * 1.7 - t * .4) * 1.3);
  float b = sin(p.y * 2.4 - t * .5 + cos(p.x * 1.9 + t * .45) * 1.2);
  float c = sin((p.x + p.y) * 1.6 + t * .35);
  return (a + b + c) / 3.;
}
vec2 grad(vec2 p, float t){ float e = .02; return vec2(h(p + vec2(e, 0), t) - h(p - vec2(e, 0), t), h(p + vec2(0, e), t) - h(p - vec2(0, e), t)) / (2. * e); }

// A net of light under rippling water: x = the bright lines, y = the body of the cells.
vec2 caustic(vec2 p, float t){
  vec2 i = p; float c = 1.; float inten = .005;
  for (int n = 0; n < 5; n++){
    float tt = t * (1. - (3.5 / float(n + 1)));
    i = p + vec2(cos(tt - i.x) + sin(tt + i.y), sin(tt - i.y) + cos(tt + i.x));
    c += 1. / length(vec2(p.x / (sin(i.x + tt) / inten), p.y / (cos(i.y + tt) / inten)));
  }
  c /= 5.; c = 1.17 - pow(c, 1.4);
  return vec2(pow(abs(c), 8.), clamp(c, 0., 1.));
}

// Slow folds of a soap film.
float film(vec2 p, float t){
  float a = sin(p.x * 1.25 + sin(p.y * 1.1 + t * .21) * 1.6 + t * .17);
  float b = sin(p.y * 1.6 + sin(p.x * .9 - t * .19) * 1.7 - t * .13);
  float c = sin((p.x - p.y) * 2.1 + sin((p.x + p.y) * 1.2 + t * .11) * 1.4 + t * .09);
  return .42 * a + .42 * b + .26 * c;
}

void main(){
  vec2 p = gl_FragCoord.xy / uRes; p.y = 1. - p.y;
  float asp = uRes.x / uRes.y;
  vec2 q = (p - .5) * vec2(asp, 1.);
  float t = uT;
  q.y += .02 * sin(t * .13);
  vec3 col;
  if (uMode < .5){
    vec2 g = grad(q * 5.4, t);
    vec3 base = art(q + g * (.011 + .008 * uKick), 1.1);
    vec2 cs = caustic(q * TAU * 1.15 + 120., t * .62);
    // The water shades the cover a touch, never into black.
    vec3 shaded = mix(pow(base, vec3(1.22)) * .92, base, smoothstep(.1, .62, cs.y));
    vec3 hl = mix(vec3(1.), min(base * 1.25 + .18, 1.), .34);
    float k = cs.x * (.78 + .5 * uKick);
    col = 1. - (1. - shaded) * (1. - hl * k);
    col += hl * cs.y * .05;
  } else {
    vec2 pw = q * 2.3;
    float d0 = film(pw, t);
    float e = .03;
    vec2 g = vec2(film(pw + vec2(e, 0), t) - film(pw - vec2(e, 0), t), film(pw + vec2(0, e), t) - film(pw - vec2(0, e), t)) / (2. * e);
    vec3 b0 = art(q, 3.2);
    float d = d0 * .9 + luma(b0) * .8 + t * .018 + uKick * .06;
    vec3 base = art(q + g * .007, 1.6);
    float ph = d * 2.3;
    vec3 irid = .5 + .5 * cos(TAU * (ph + vec3(0., .33, .67)));
    vec3 acc = mix(accent1(), accent2(), .5 + .5 * sin(ph * 3.3));
    irid = mix(irid, acc, .38);
    vec3 pearl = mix(irid, vec3(1.), .32);
    col = mix(base, base * (.6 + .62 * pearl), .55);
    float spec = pow(.5 + .5 * sin(d * 8. + t * .45), 14.) * (.16 + .16 * uKick);
    col += vec3(1., .98, .96) * spec;
    col += (pearl - .5) * .1;
  }
  o = vec4(clamp(col, 0., 1.), 1.);
}`;

  const smooth = (a: number, b: number, x: number) => {
    const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
    return t * t * (3 - 2 * t);
  };

  type Slot = { tex: WebGLTexture | null; asp: number; lift: number; c1: Float32Array; c2: Float32Array };

  onMount(() => {
    const cv = canvas!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    const ctx = cv.getContext("webgl2", { alpha: false, antialias: false, depth: false, stencil: false, powerPreference: "low-power" });
    if (!ctx) {
      glOk = false;
      return;
    }
    const gl: WebGL2RenderingContext = ctx;
    let raf = 0,
      last = 0,
      clock = Math.random() * 100;
    let kickAt = -1e9,
      kickPow = 0;
    let mixAt = 1,
      mixStart = 0;
    let latestColors = colors;
    let shownSrc: string | null = null;

    // ── program ───────────────────────────────────────────────────────────
    const sh = (type: number, text: string) => {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, text);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) console.warn("light wall shader:", gl.getShaderInfoLog(s));
      return s;
    };
    const prog = gl.createProgram()!;
    gl.attachShader(prog, sh(gl.VERTEX_SHADER, VS));
    gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, FS));
    gl.linkProgram(prog);
    gl.useProgram(prog);
    gl.bindVertexArray(gl.createVertexArray());
    const U: Record<string, WebGLUniformLocation | null> = Object.fromEntries(
      ["uSa", "uSb", "uRes", "uT", "uKick", "uMode", "uMix", "uAspA", "uAspB", "uLiftA", "uLiftB", "uA1", "uA2", "uB1", "uB2"].map((k) => [k, gl.getUniformLocation(prog, k)]),
    );
    gl.uniform1i(U.uSa, 0);
    gl.uniform1i(U.uSb, 1);

    const liveColours = (): [Float32Array, Float32Array] => {
      const c = lyricColors(latestColors);
      return [new Float32Array(c.main.map((v) => (v + (255 - v) * 0.1) / 255)), new Float32Array(c.second.map((v) => (v + (255 - v) * 0.2) / 255))];
    };
    const blank = (): Slot => {
      const t = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([235, 232, 240, 255]));
      const [c1, c2] = liveColours();
      return { tex: t, asp: 1, lift: 0, c1, c2 };
    };
    let slots: [Slot, Slot] = [blank(), blank()];

    /** Average brightness of a cover (24×24 copy); a middling guess if the picture can't be read. */
    function brightness(img: HTMLImageElement): number {
      try {
        const c = document.createElement("canvas");
        c.width = c.height = 24;
        const g = c.getContext("2d", { willReadFrequently: true })!;
        g.drawImage(img, 0, 0, 24, 24);
        const d = g.getImageData(0, 0, 24, 24).data;
        let sum = 0;
        for (let i = 0; i < d.length; i += 4) sum += 0.2126 * d[i] + 0.7152 * d[i + 1] + 0.0722 * d[i + 2];
        return sum / (d.length / 4) / 255;
      } catch {
        return 0.45;
      }
    }

    function load(url: string | null) {
      if (!url || url === shownSrc) return;
      shownSrc = url;
      const img = new Image();
      img.crossOrigin = "anonymous";
      img.src = url;
      img
        .decode()
        .then(() => {
          if (shownSrc !== url) return;
          slots = [slots[1], slots[0]];
          const s = slots[1];
          gl.bindTexture(gl.TEXTURE_2D, s.tex);
          gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
          gl.generateMipmap(gl.TEXTURE_2D);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.MIRRORED_REPEAT);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.MIRRORED_REPEAT);
          s.asp = Math.max(0.3, img.naturalWidth / Math.max(1, img.naturalHeight));
          s.lift = 1 - smooth(0.18, 0.52, brightness(img));
          [s.c1, s.c2] = liveColours();
          mixAt = 0;
          mixStart = performance.now();
          wake();
        })
        .catch(() => {});
    }

    function size() {
      const w = Math.max(64, Math.round(cv.offsetWidth / 2));
      const h = Math.max(64, Math.round(cv.offsetHeight / 2));
      if (cv.width !== w || cv.height !== h) {
        cv.width = w;
        cv.height = h;
      }
    }
    function draw(now: number) {
      size();
      gl.viewport(0, 0, cv.width, cv.height);
      mixAt = Math.min(1, (now - mixStart) / 1200);
      const kick = beat ? kickEnvelope((now - kickAt) / 1000, kickPow) : 0;
      const [a, b] = slots;
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, a.tex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, b.tex);
      gl.uniform2f(U.uRes, cv.width, cv.height);
      gl.uniform1f(U.uT, reduced.matches ? 3 : clock);
      gl.uniform1f(U.uKick, kick);
      gl.uniform1f(U.uMode, look === "caustics" ? 0 : 1);
      gl.uniform1f(U.uMix, mixAt);
      gl.uniform1f(U.uAspA, a.asp);
      gl.uniform1f(U.uAspB, b.asp);
      gl.uniform1f(U.uLiftA, a.lift);
      gl.uniform1f(U.uLiftB, b.lift);
      gl.uniform3fv(U.uA1, a.c1);
      gl.uniform3fv(U.uA2, a.c2);
      gl.uniform3fv(U.uB1, b.c1);
      gl.uniform3fv(U.uB2, b.c2);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }

    const alive = () => running && !reduced.matches;
    const busy = () => alive() || mixAt < 1 || performance.now() - kickAt < 600;
    function frame(now: number) {
      raf = 0;
      if (now - last >= 1000 / 30 - 2) {
        const dt = last ? Math.min(0.1, (now - last) / 1000) : 0;
        last = now;
        if (alive()) clock += dt;
        draw(now);
      }
      if (busy()) raf = requestAnimationFrame(frame);
      else last = 0;
    }
    function wake() {
      if (!raf && busy()) raf = requestAnimationFrame(frame);
    }

    const lost = (e: Event) => {
      e.preventDefault();
      cancelAnimationFrame(raf);
      raf = 0;
    };
    cv.addEventListener("webglcontextlost", lost);
    const ro = new ResizeObserver(() => draw(performance.now()));
    ro.observe(cv);

    const kicks = getCurrentWindow().listen<number>("kick", (e) => {
      if (!beat || !running || reduced.matches) return;
      kickAt = performance.now();
      kickPow = Math.max(0.35, Math.min(1, e.payload));
      wake();
    });
    const stop = $effect.root(() => {
      $effect(() => {
        latestColors = colors;
        // The song's colours for whichever cover is current.
        const [c1, c2] = liveColours();
        slots[1].c1 = c1;
        slots[1].c2 = c2;
      });
      $effect(() => {
        load(src);
      });
      $effect(() => {
        void look;
        void running;
        void beat;
        draw(performance.now());
        wake();
      });
      $effect(() => {
        invoke("want_kicks", { on: beat && running && !reduced.matches }).catch(() => {});
      });
    });

    draw(performance.now());
    return () => {
      stop();
      invoke("want_kicks", { on: false }).catch(() => {});
      kicks.then((f) => f());
      cancelAnimationFrame(raf);
      ro.disconnect();
      cv.removeEventListener("webglcontextlost", lost);
      gl.getExtension("WEBGL_lose_context")?.loseContext();
    };
  });
</script>

<div class="light">
  {#if !glOk}
    <FittedCover {src} dim={0.9} />
  {/if}
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
</div>

<style>
  .light {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: #ebe8f0;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    display: block;
  }
</style>
