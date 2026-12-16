<script lang="ts">
  // "ASCII cover" wallpaper: the cover that's playing, typed out across the
  // screen in text characters, as tall as the screen with its sides fading
  // into a soft copy of itself. Dark parts stay empty or get light marks
  // ( . , : ), bright parts heavy ones ( # % @ ), each character in the
  // cover's own colour there. The picture drifts slowly, as if under water;
  // characters near an edge flicker between two marks; on the kick a ring
  // runs out from the middle and lifts the characters it passes. A new song
  // types itself in, top to bottom, each character scrambling for a moment.
  //
  //   cover ──► texture (two: the old one and the new one, for the swap)
  //   marks ──► a one-row atlas drawn once per size
  //   one WebGL pass at screen size, ~30 frames a second
  //
  // When the scene is covered, the song is paused or motion is off, it stops
  // after one still frame.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  let {
    src,
    running,
    beat = true,
  }: {
    /** The cover. */
    src: string | null;
    running: boolean;
    beat?: boolean;
  } = $props();

  let cv: HTMLCanvasElement | undefined = $state();

  // From light to heavy; index 0 (a space) leaves the darkest parts empty.
  const RAMP = " .,:;-~=+*ixo%#@";
  /** The text size, in CSS pixels. */
  const TEXT_PX = 11;

  const FS = `precision highp float;
uniform sampler2D oldArt, newArt, glyphs;
uniform vec2 res, cell, scaleOld, scaleNew, lvOld, lvNew; uniform float t, kick, swap, nGlyph, calm;
float h(vec2 p){ return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
// (Corners from floor() of their own points, not i + 1: see SilkWall's noise.)
float n(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(h(i), h(floor(p + vec2(1, 0))), f.x), mix(h(floor(p + vec2(0, 1))), h(floor(p + vec2(1, 1))), f.x), f.y); }
// The cover as tall as the screen; its sides fade into a soft, dimmer copy
// of itself filling the rest (like the other cover wallpapers).
// (Each cover texture holds the cover on its left half, a blurred copy on its right.)
vec4 art(sampler2D tex, vec2 uv, vec2 scale){
  vec2 f = clamp((uv - .5) * (scale / max(scale.x, scale.y)) + .5, .01, .99);
  vec3 back = texture2D(tex, vec2(.5 + f.x * .5, 1. - f.y)).rgb * .6;
  vec2 q = (uv - .5) * scale + .5;
  if (q.x < 0. || q.x > 1. || q.y < 0. || q.y > 1.) return vec4(back, 0.);
  vec3 front = texture2D(tex, vec2(clamp(q.x, .004, .996) * .5, 1. - q.y)).rgb;
  float k = smoothstep(0., .14, q.x) * smoothstep(1., .86, q.x);
  return vec4(mix(back, front, k), k);
}
void main(){
  vec2 px = gl_FragCoord.xy;
  vec2 id = floor(px / cell);
  vec2 inCell = fract(px / cell);
  vec2 uv = (id + .5) * cell / res;
  // Under water: the picture drifts a little.
  vec2 drift = vec2(n(uv * 3. + vec2(t * .07, 0.)) - .5, n(uv * 3. + vec2(5.2, t * .06)) - .5) * .012 * calm;
  // The kick's ring, running out from the middle.
  vec2 c = (uv - .5) * vec2(res.x / res.y, 1.);
  // (Squared by hand: pow() of a negative number is undefined, and on a
  // Mac's GPU it gave NaN, which turned the whole screen black.)
  float rd = (length(c) - (1. - kick) * .95) * 9.;
  float ring = exp(-rd * rd) * kick;
  uv += drift + normalize(c + 1e-4) * ring * .006;
  // A new cover types itself in, top to bottom, each character scrambling first.
  float r = h(id);
  float at = (1. - uv.y) * .7 + r * .3;
  float done = step(at, swap);
  float scramble = (step(at, swap + .06) - done) * calm;
  vec4 got = done > .5 ? art(newArt, uv, scaleNew) : art(oldArt, uv, scaleOld);
  vec3 col = got.rgb;
  // How bright it looks: strong colours (a red on black) count as bright too.
  float lum = mix(dot(col, vec3(.3, .59, .11)), max(col.r, max(col.g, col.b)), .6);
  vec2 lv = done > .5 ? lvNew : lvOld;
  // The soft copy at the sides stays light (fewer, lighter marks).
  float b = pow(smoothstep(lv.x, lv.y, lum), .8) * mix(.5, 1., got.a);
  b += ((n(id * .7 + t * 1.3) - .5) * .07 + ring * .35) * calm;
  float g = clamp(floor(b * nGlyph), 0., nGlyph - 1.);
  if (scramble > .5) g = 3. + floor(h(id + floor(t * 20.)) * (nGlyph - 3.));
  float mask = texture2D(glyphs, vec2((g + inCell.x) / nGlyph, 1. - inCell.y)).a;
  // The cover's own colour there, a little richer, lifted so it reads.
  vec3 ink = mix(col, vec3(dot(col, vec3(.33))), -.35);
  ink = ink / max(max(ink.r, ink.g), max(ink.b, .25)) * (.7 + .4 * b);
  if (scramble > .5) ink = vec3(.85, .9, 1.);
  // A faint wash of the cover behind the characters, so the screen isn't black.
  gl_FragColor = vec4(ink * mask + col * .1 + ring * mask * .25, 1.);
}`;

  onMount(() => {
    const canvas = cv!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    const gl = canvas.getContext("webgl", { antialias: false, alpha: false });
    let raf = 0,
      last = 0,
      clock = Math.random() * 100;
    let kickAt = -1e9,
      kickPow = 0,
      swapAt = -1e9;
    let shownSrc: string | null = null,
      loads = 0;
    let aspOld = 1,
      aspNew = 1;
    let lvOld: [number, number] = [0, 1],
      lvNew: [number, number] = [0, 1];

    let U: Record<string, WebGLUniformLocation | null> = {};
    const T: { old: WebGLTexture | null; new: WebGLTexture | null; glyphs: WebGLTexture | null } = { old: null, new: null, glyphs: null };
    const texture = () => {
      const x = gl!.createTexture();
      gl!.bindTexture(gl!.TEXTURE_2D, x);
      gl!.texParameteri(gl!.TEXTURE_2D, gl!.TEXTURE_WRAP_S, gl!.CLAMP_TO_EDGE);
      gl!.texParameteri(gl!.TEXTURE_2D, gl!.TEXTURE_WRAP_T, gl!.CLAMP_TO_EDGE);
      gl!.texParameteri(gl!.TEXTURE_2D, gl!.TEXTURE_MIN_FILTER, gl!.LINEAR);
      gl!.texParameteri(gl!.TEXTURE_2D, gl!.TEXTURE_MAG_FILTER, gl!.LINEAR);
      gl!.texImage2D(gl!.TEXTURE_2D, 0, gl!.RGBA, 1, 1, 0, gl!.RGBA, gl!.UNSIGNED_BYTE, new Uint8Array([0, 0, 0, 255]));
      return x;
    };
    if (gl) {
      const sh = (type: number, text: string) => {
        const s = gl.createShader(type)!;
        gl.shaderSource(s, text);
        gl.compileShader(s);
        return s;
      };
      const prog = gl.createProgram()!;
      gl.attachShader(prog, sh(gl.VERTEX_SHADER, "attribute vec2 p; void main(){ gl_Position = vec4(p, 0., 1.); }"));
      gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, FS));
      gl.linkProgram(prog);
      gl.useProgram(prog);
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
      const loc = gl.getAttribLocation(prog, "p");
      gl.enableVertexAttribArray(loc);
      gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
      U = Object.fromEntries(
        ["oldArt", "newArt", "glyphs", "res", "cell", "scaleOld", "scaleNew", "lvOld", "lvNew", "t", "kick", "swap", "nGlyph", "calm"].map((k) => [k, gl.getUniformLocation(prog, k)]),
      );
      T.old = texture();
      T.new = texture();
      T.glyphs = texture();
      gl.uniform1i(U.oldArt, 0);
      gl.uniform1i(U.newArt, 1);
      gl.uniform1i(U.glyphs, 2);
    }

    /** The marks, one row, drawn at the screen's pixel size. */
    function atlas(dpr: number) {
      if (!gl) return;
      const px = TEXT_PX * dpr;
      const font = `600 ${px}px "Cascadia Mono", Consolas, ui-monospace, monospace`;
      const c = document.createElement("canvas");
      const g = c.getContext("2d")!;
      g.font = font;
      const w = Math.ceil(g.measureText("M").width),
        h = Math.ceil(px * 1.18);
      c.width = w * RAMP.length;
      c.height = h;
      g.font = font;
      g.textBaseline = "middle";
      g.textAlign = "center";
      g.fillStyle = "#fff";
      [...RAMP].forEach((ch, i) => g.fillText(ch, i * w + w / 2, h / 2 + px * 0.05));
      gl.bindTexture(gl.TEXTURE_2D, T.glyphs);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, c);
      gl.uniform1f(U.nGlyph, RAMP.length);
      gl.uniform2f(U.cell, w, h);
    }
    let dprShown = 0;
    function size() {
      if (!gl) return;
      const dpr = Math.min(2, devicePixelRatio || 1);
      canvas.width = Math.max(1, Math.round(canvas.offsetWidth * dpr));
      canvas.height = Math.max(1, Math.round(canvas.offsetHeight * dpr));
      gl.viewport(0, 0, canvas.width, canvas.height);
      if (dpr !== dprShown) {
        dprShown = dpr;
        atlas(dpr);
      }
    }
    /** The cover as tall as the screen (its sides fading into a soft copy). */
    const scale = (asp: number): [number, number] => {
      const a = canvas.width / Math.max(1, canvas.height) / asp;
      return a > 1 ? [a, 1] : [1, 1 / a];
    };

    /** The cover on the left half, a blurred copy on the right (for the sides). */
    /** The cover's own dark and light points (luminance, 0..1): the marks span
     *  them, so a dark photo uses the whole ramp too. */
    function levels(c: HTMLCanvasElement): [number, number] {
      const s = document.createElement("canvas"); s.width = s.height = 32;
      const g = s.getContext("2d")!; g.drawImage(c, 0, 0, 512, 512, 0, 0, 32, 32);
      const d = g.getImageData(0, 0, 32, 32).data; const l: number[] = [];
      for (let i = 0; i < d.length; i += 4) l.push((0.4 * (0.3 * d[i] + 0.59 * d[i + 1] + 0.11 * d[i + 2]) + 0.6 * Math.max(d[i], d[i + 1], d[i + 2])) / 255);
      l.sort((a, b) => a - b);
      const lo = l[Math.floor(l.length * 0.04)], hi = l[Math.floor(l.length * 0.97)];
      return [Math.min(lo, 0.25), Math.max(hi, lo + 0.25)];
    }
    function sheet(img: HTMLImageElement) {
      const c = document.createElement("canvas"); c.width = 1024; c.height = 512;
      const g = c.getContext("2d")!;
      g.drawImage(img, 0, 0, 512, 512);
      g.save(); g.beginPath(); g.rect(512, 0, 512, 512); g.clip();
      if (Reflect.has(g, "filter")) {
        g.filter = "blur(40px) saturate(1.2)"; g.drawImage(img, 512 - 80, -80, 672, 672);
      } else {
        // Safari's engine (macOS) has no canvas filters: blur by shrinking the
        // cover to a few pixels and stretching it back, smoothly.
        const tiny = document.createElement("canvas"); tiny.width = tiny.height = 12;
        const t = tiny.getContext("2d")!;
        t.imageSmoothingQuality = "high"; t.drawImage(img, 0, 0, 12, 12);
        g.imageSmoothingEnabled = true; g.imageSmoothingQuality = "high";
        g.drawImage(tiny, 512 - 80, -80, 672, 672);
      }
      g.restore();
      return c;
    }

    function load(url: string | null) {
      if (!gl || !url || url === shownSrc) return;
      shownSrc = url;
      const img = new Image();
      img.crossOrigin = "anonymous";
      img.src = url;
      img
        .decode()
        .then(() => {
          if (!gl || shownSrc !== url) return;
          // The old cover stays as "old"; the new one types itself in over it.
          const first = loads++ === 0;
          [T.old, T.new] = [T.new, T.old];
          aspOld = aspNew;
          gl.bindTexture(gl.TEXTURE_2D, T.new);
          const sh = sheet(img);
          lvOld = lvNew;
          lvNew = levels(sh);
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, sh);
          aspNew = img.naturalWidth / Math.max(1, img.naturalHeight);
          swapAt = first || !alive() ? -1e9 : performance.now();
          draw(performance.now());
          wake();
        })
        .catch(() => {});
    }

    function draw(now: number) {
      if (!gl) return;
      const calm = reduced.matches ? 0 : 1;
      const k = beat && running && calm ? Math.max(0, 1 - (now - kickAt) / 900) * kickPow : 0;
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, T.old);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, T.new);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, T.glyphs);
      gl.uniform2f(U.res, canvas.width, canvas.height);
      gl.uniform1f(U.t, clock);
      gl.uniform1f(U.kick, k);
      gl.uniform1f(U.calm, calm);
      gl.uniform1f(U.swap, calm ? Math.min(1.2, (now - swapAt) / 1600) : 1.2);
      gl.uniform2fv(U.scaleOld, scale(aspOld));
      gl.uniform2fv(U.scaleNew, scale(aspNew));
      gl.uniform2fv(U.lvOld, lvOld);
      gl.uniform2fv(U.lvNew, lvNew);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }

    const alive = () => running && !reduced.matches;
    function frame(now: number) {
      raf = 0;
      if (now - last >= 1000 / 30) {
        const dt = last ? Math.min(0.1, (now - last) / 1000) : 0;
        last = now;
        clock += dt;
        draw(now);
      }
      // Keep going while it moves, or while a new cover is still typing in.
      if (alive() || now - swapAt < 1700) raf = requestAnimationFrame(frame);
      else last = 0;
    }
    const wake = () => {
      if (!raf) raf = requestAnimationFrame(frame);
    };

    const ro = new ResizeObserver(() => {
      size();
      draw(performance.now());
    });
    ro.observe(canvas);
    size();

    const kicks = getCurrentWindow().listen<number>("kick", (e) => {
      if (!beat || !running || reduced.matches) return;
      kickAt = performance.now();
      kickPow = Math.max(0.4, Math.min(1, e.payload));
    });
    const stop = $effect.root(() => {
      $effect(() => {
        load(src);
      });
      $effect(() => {
        void running;
        void beat;
        draw(performance.now());
        wake();
      });
      $effect(() => {
        invoke("want_kicks", { on: beat && running && !reduced.matches }).catch(() => {});
      });
    });

    return () => {
      stop();
      invoke("want_kicks", { on: false }).catch(() => {});
      kicks.then((f) => f());
      cancelAnimationFrame(raf);
      ro.disconnect();
      gl?.getExtension("WEBGL_lose_context")?.loseContext();
    };
  });
</script>

<div class="ascii">
  <canvas bind:this={cv} aria-hidden="true"></canvas>
</div>

<style>
  .ascii {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: #050407;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
</style>
