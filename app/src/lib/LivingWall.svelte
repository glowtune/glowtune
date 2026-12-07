<script lang="ts">
  // "Living cover" wallpaper: the whole album cover, fitted to the screen's
  // height (nothing cut off), melting at its sides into a soft, blurred copy
  // of itself that fills the rest of the screen. It's never quite still: it
  // drifts and zooms very slowly, like a camera moving over a photo, and
  // breathes a little on the kick. Soft smoke in the song's own
  // colours rolls across it. A new song's cover fades in over the old one.
  //
  //   cover ──► FittedCover (drawn once per cover into plain canvases)
  //   drift ──► one CSS animation of zoom and pan (60 s each way); the
  //             compositor does it, no script per frame
  //   kick  ──► a small zoom breath and thicker smoke for a moment
  //   smoke ──► WebGL noise drawn at a third of the size and stretched,
  //             ~30 frames a second
  //
  // When the scene is covered, the song is paused or motion is off: the
  // animations pause and the smoke stops after one still frame.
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

  let smoke: HTMLCanvasElement | undefined = $state();
  let breath: HTMLDivElement | undefined = $state();

  // A little film grain hides how soft a cover gets at full screen. Made
  // once per app run.
  let grainUrl = "";
  function grain() {
    if (grainUrl) return grainUrl;
    const c = document.createElement("canvas");
    c.width = c.height = 160;
    const g = c.getContext("2d")!;
    const im = g.createImageData(160, 160);
    for (let i = 0; i < im.data.length; i += 4) {
      const v = Math.random() * 255;
      im.data[i] = im.data[i + 1] = im.data[i + 2] = v;
      im.data[i + 3] = 255;
    }
    g.putImageData(im, 0, 0);
    return (grainUrl = c.toDataURL());
  }

  const FS = `precision mediump float;
uniform vec2 res; uniform float t, kick; uniform vec3 c1, c2;
float h(vec2 p){ return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float n(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(h(i), h(i + vec2(1, 0)), f.x), mix(h(i + vec2(0, 1)), h(i + vec2(1, 1)), f.x), f.y); }
float fbm(vec2 p){ float v = 0., a = .5; for (int i = 0; i < 5; i++){ v += a * n(p); p = p * 2.02 + vec2(1.7, 9.2); a *= .5; } return v; }
void main(){
  vec2 uv = gl_FragCoord.xy / res;
  vec2 p = uv * vec2(res.x / res.y, 1.) * 1.8;
  vec2 q = vec2(fbm(p + vec2(0., t * .025)), fbm(p + vec2(5.2, 1.3) - t * .018));
  float f = fbm(p + 2.4 * q + vec2(t * .035, -t * .012));
  float wisps = smoothstep(.42, .9, f);
  float low = mix(.45, 1., smoothstep(.85, .05, uv.y));
  vec3 col = mix(c2, c1, smoothstep(.3, .8, q.x));
  float a = wisps * low * (.42 + .25 * kick);
  gl_FragColor = vec4(col * a, a);
}`;

  onMount(() => {
    const cv = smoke!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    const gl = cv.getContext("webgl", { premultipliedAlpha: true, alpha: true, antialias: false });
    let raf = 0,
      last = 0,
      clock = Math.random() * 100;
    let kickAt = -1e9,
      kickPow = 0;
    let cols = [new Float32Array([1, 0.8, 0.9]), new Float32Array([0.6, 0.5, 0.7])];
    let want = cols;

    // ── smoke ─────────────────────────────────────────────────────────────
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
      U = Object.fromEntries(["res", "t", "kick", "c1", "c2"].map((k) => [k, gl.getUniformLocation(prog, k)]));
    }
    function size() {
      if (!gl) return;
      cv.width = Math.max(1, Math.ceil(cv.offsetWidth / 3));
      cv.height = Math.max(1, Math.ceil(cv.offsetHeight / 3));
      gl.viewport(0, 0, cv.width, cv.height);
    }
    function draw(kick: number) {
      if (!gl) return;
      gl.uniform2f(U.res, cv.width, cv.height);
      gl.uniform1f(U.t, reduced.matches ? 0 : clock);
      gl.uniform1f(U.kick, kick);
      gl.uniform3fv(U.c1, cols[0]);
      gl.uniform3fv(U.c2, cols[1]);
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
        // Colours ease over to the new song's.
        const k = 1 - Math.exp(-dt / 0.6);
        cols = cols.map((c, i) => c.map((v, j) => v + (want[i][j] - v) * k));
        const kick = beat ? kickEnvelope((now - kickAt) / 1000, kickPow) : 0;
        // The breath: a small zoom on the kick (on its own layer).
        if (breath) breath.style.scale = String(1 + 0.012 * kick);
        draw(kick);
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
      // The smoke in the song's colours: its lively colour and a paler one.
      $effect(() => {
        const c = lyricColors(colors);
        want = [new Float32Array(c.main.map((v) => (v + (255 - v) * 0.2) / 255)), new Float32Array(c.second.map((v) => (v + (255 - v) * 0.3) / 255))];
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

<div class="living" class:still={!running}>
  <!-- The drift (one compositor animation) and the kick breath (`scale`,
       set per frame) share one layer; the cover inside is plain canvases. -->
  <div class="move" bind:this={breath}>
    <FittedCover {src} />
  </div>
  <canvas bind:this={smoke} aria-hidden="true"></canvas>
  <div class="grain" style:background-image="url({grain()})"></div>
</div>

<style>
  .living {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: #050407;
  }
  .living > * {
    position: absolute;
    inset: 0;
  }
  /* The drift: one slow path of zoom and pan that never quite repeats
     within a song (60 s each way). */
  .move {
    animation: drift 60s ease-in-out infinite alternate;
    will-change: transform;
  }
  @keyframes drift {
    0% {
      transform: scale(1) translate(-1.2%, 0.8%);
    }
    35% {
      transform: scale(1.03) translate(1%, -0.4%);
    }
    70% {
      transform: scale(1.05) translate(-0.3%, -0.8%);
    }
    100% {
      transform: scale(1.02) translate(1.2%, 0.5%);
    }
  }
  canvas {
    width: 100%;
    height: 100%;
    mix-blend-mode: screen;
    pointer-events: none;
  }
  /* Grain jumps about like film (moved, not repainted). */
  .grain {
    inset: -160px !important;
    opacity: 0.06;
    mix-blend-mode: overlay;
    background-size: 160px 160px;
    animation: grain 0.5s steps(1) infinite;
    pointer-events: none;
  }
  @keyframes grain {
    0% {
      transform: translate(0, 0);
    }
    20% {
      transform: translate(-53px, 31px);
    }
    40% {
      transform: translate(71px, -47px);
    }
    60% {
      transform: translate(-29px, -83px);
    }
    80% {
      transform: translate(97px, 59px);
    }
  }
  .still .move,
  .still .grain {
    animation-play-state: paused;
  }
  @media (prefers-reduced-motion: reduce) {
    .move,
    .grain {
      animation: none;
    }
    .move {
      transform: scale(1.02);
    }
  }
</style>
