<script lang="ts">
  // "Aurora" wallpaper: the whole album cover, fitted to the screen's height
  // (its sides fading into a soft, blurred copy of itself), with sheets of
  // silk waving slowly across it, behind the lyrics and the layout. The silk
  // is mostly clear: a soft body and satin sheens where the light catches its
  // folds, tinted a little toward the song's lively colour. Round snowflakes
  // drift down through it and a fine frost glints in the cloth. On the kick
  // the sheen brightens a touch. A new song's cover fades in over the old one.
  //
  //   silk + snow ──► one WebGL pass at half the screen size, ~30 frames a
  //                   second, stretched by the compositor
  //   cover       ──► FittedCover (drawn once per cover), no script per frame
  //
  // When the scene is covered, the song is paused or motion is off, the silk
  // stops after one still frame.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { kickEnvelope, lyricColors } from "./lyricKit";
  import FittedCover from "./FittedCover.svelte";

  let {
    colors,
    src,
    running,
    beat = true,
  }: {
    /** The song's colours (hex). */
    colors: string[];
    /** The cover. */
    src: string | null;
    running: boolean;
    beat?: boolean;
  } = $props();

  let silk: HTMLCanvasElement | undefined = $state();

  const FS = `precision highp float;
uniform vec2 res; uniform float t, kick; uniform vec3 tint;
float h(vec2 p){ return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
vec2 h2(vec2 p){ return vec2(h(p), h(p + 17.3)); }
float n(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(h(i), h(i + vec2(1, 0)), f.x), mix(h(i + vec2(0, 1)), h(i + vec2(1, 1)), f.x), f.y); }
float fbm(vec2 p){ float v = 0., a = .5; for (int i = 0; i < 3; i++){ v += a * n(p); p = p * 2.03 + vec2(1.7, 9.2); a *= .5; } return v; }
// One sheet of silk: a wide soft band waving across the screen. Inside it the
// cloth folds, and the light catches the folds as broad satin sheens with a
// thin bright edge. x: how much cloth is here, y: how much light it catches.
vec2 sheet(vec2 q, float base, float amp, float width, float speed, float seed){
  float x = q.x;
  float yc = base + amp * sin(x * 1.25 + t * speed + seed) + amp * .45 * sin(x * 2.7 - t * speed * 1.3 + seed * 2.)
           + .06 * (fbm(vec2(x * .9 + seed, t * .03)) - .5);
  float d = (q.y - yc) / width;
  float body = exp(-d * d * 1.7);
  float v = d * 2.2 + .9 * sin(x * 1.6 + t * speed * 1.7 + seed * 3.) + .7 * fbm(vec2(x * 1.8 + seed, d * .8 + t * .025));
  float s = .5 + .5 * sin(v * 3.14159);
  float turn = .55 + .45 * sin(x * .8 - t * speed * .6 + seed);
  float sheen = (pow(s, 3.) * .55 + pow(s, 26.) * .6) * turn;
  return vec2(body, sheen * body);
}
// Round flakes on a grid of cells, one chance per cell.
float flakes(vec2 p, float cell, float chance, float size){
  vec2 c = floor(p / cell), f = fract(p / cell);
  float r = h(c);
  vec2 at = .2 + .6 * h2(c + 3.1);
  float d = length(f - at) * cell;
  float rad = size * (.6 + .8 * h(c + 9.7));
  return step(1. - chance, r) * smoothstep(rad + .9, rad - .4, d) * (.6 + .4 * sin(t * (1.2 + 2. * r) + r * 40.));
}
void main(){
  vec2 uv = gl_FragCoord.xy / res;
  vec2 q = vec2(uv.x * res.x / res.y, uv.y);
  vec2 a1 = sheet(q, .70, .07, .15, .16, 1.3);
  vec2 a2 = sheet(q, .26, .06, .12, -.12, 4.1);
  vec2 a3 = sheet(q, .48, .12, .07, .09, 7.7) * vec2(.6, .5);
  float body = clamp(a1.x + a2.x + a3.x, 0., 1.);
  float sheen = a1.y + a2.y + a3.y;
  // Snow drifts down and sways; most of it rides in the silk.
  vec2 fp = gl_FragCoord.xy + vec2(8. * sin(t * .25), t * 9.);
  float fall = flakes(fp, 26., .22, 1.3) + .7 * flakes(fp * 1.7 + 50., 26., .18, 1.);
  float frost = flakes(gl_FragCoord.xy + vec2(t * 5., t * 2.), 6., .1, .45);
  float snowy = fall * (.3 + .7 * body) * .8 + frost * body * .7;
  float a = clamp(.75 * (body * .07 + sheen * (.36 + .14 * kick) + snowy), 0., .85);
  vec3 col = mix(tint, vec3(1.), clamp(sheen * 1.4 + snowy, 0., 1.));
  gl_FragColor = vec4(col * a, a);
}`;

  onMount(() => {
    const cv = silk!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    const gl = cv.getContext("webgl", { premultipliedAlpha: true, alpha: true, antialias: false });
    let raf = 0,
      last = 0,
      clock = Math.random() * 100;
    let kickAt = -1e9,
      kickPow = 0;
    let tint = new Float32Array([1, 0.9, 0.95]);
    let want = tint;

    let U: Record<string, WebGLUniformLocation | null> = {};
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
      U = Object.fromEntries(["res", "t", "kick", "tint"].map((k) => [k, gl.getUniformLocation(prog, k)]));
    }
    function size() {
      if (!gl) return;
      cv.width = Math.max(1, Math.ceil(cv.offsetWidth / 2));
      cv.height = Math.max(1, Math.ceil(cv.offsetHeight / 2));
      gl.viewport(0, 0, cv.width, cv.height);
    }
    function draw(kick: number) {
      if (!gl) return;
      gl.uniform2f(U.res, cv.width, cv.height);
      gl.uniform1f(U.t, clock);
      gl.uniform1f(U.kick, kick);
      gl.uniform3fv(U.tint, tint);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }

    const alive = () => running && !reduced.matches;
    function frame(now: number) {
      raf = 0;
      if (now - last >= 1000 / 30) {
        const dt = last ? Math.min(0.1, (now - last) / 1000) : 0;
        last = now;
        clock += dt;
        // The tint eases over to the new song's.
        const k = 1 - Math.exp(-dt / 0.6);
        tint = tint.map((v, i) => v + (want[i] - v) * k);
        draw(beat ? kickEnvelope((now - kickAt) / 1000, kickPow) : 0);
      }
      if (alive()) raf = requestAnimationFrame(frame);
      else last = 0;
    }
    const wake = () => {
      if (!raf) raf = requestAnimationFrame(frame);
    };

    const ro = new ResizeObserver(() => {
      size();
      draw(0);
    });
    ro.observe(cv);
    size();

    const kicks = getCurrentWindow().listen<number>("kick", (e) => {
      if (!beat || !running || reduced.matches) return;
      kickAt = performance.now();
      kickPow = Math.max(0.35, Math.min(1, e.payload));
    });
    const stop = $effect.root(() => {
      // The silk's tint: the song's lively colour, lifted toward white.
      $effect(() => {
        const c = lyricColors(colors);
        want = new Float32Array(c.main.map((v) => (v + (255 - v) * 0.45) / 255));
        if (!alive()) tint = want;
        draw(0);
        wake();
      });
      $effect(() => {
        void running;
        void beat;
        draw(0);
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

<div class="aurora">
  <FittedCover {src} />
  <canvas bind:this={silk} aria-hidden="true"></canvas>
  <div class="shade"></div>
</div>

<style>
  .aurora {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: #050407;
  }
  .aurora > * {
    position: absolute;
    inset: 0;
  }
  canvas {
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
  .shade {
    pointer-events: none;
    background: radial-gradient(130% 100% at 50% 45%, rgba(3, 2, 8, 0.05) 35%, rgba(3, 2, 8, 0.5) 100%);
  }
</style>
