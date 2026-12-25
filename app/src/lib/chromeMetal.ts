// "Chrome" lyrics, the drawing: a word's shape (chromeShape.ts) under a
// photographer's studio of soft lights, and the flares on its points. Only
// the reflections move; the shape itself is made once.

const VS = `#version 300 es
in vec2 a; uniform vec4 box; uniform vec2 res; out vec2 uv; out vec2 px;
void main(){ px=(a-.5)*box.zw; vec2 p=box.xy+a*box.zw; uv=a; gl_Position=vec4(p/res*vec2(2,-2)+vec2(-1,1),0,1); }`;

const METAL = `#version 300 es
precision highp float; in vec2 uv; in vec2 px; out vec4 o;
uniform sampler2D H; uniform vec2 size; uniform float time,scale,alpha,seed,depth; uniform vec3 tint;
float h1(vec2 p){ p=fract(p*vec2(123.34,456.21)); p+=dot(p,p+45.32); return fract(p.x*p.y); }
float vn(vec2 p){ vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f); return mix(mix(h1(i),h1(i+vec2(1,0)),f.x),mix(h1(i+vec2(0,1)),h1(i+vec2(1,1)),f.x),f.y); }
// a dark room, a wide softbox above, a strip on each side, a bright floor
float room(vec3 r){
  r.y+=(.5-uv.y)*.75; r.x+=(uv.x-.5)*.5;
  float y=r.y+.10*sin(r.x*3.1+time*.35), x=r.x+.08*sin(r.y*4.+time*.27), v=.09;
  v+=.95*smoothstep(.30,.40,y)*(1.-smoothstep(.70,.93,y));
  v+=.55*(1.-smoothstep(-.62,-.22,y));
  v+=.85*(1.-smoothstep(.03,.10,abs(x-.62-.1*sin(time*.4))))*smoothstep(-.7,-.1,y);
  v+=.60*(1.-smoothstep(.02,.07,abs(x+.70)))*smoothstep(-.8,.1,y);
  v-=.35*(1.-smoothstep(0.,.05,abs(y+.08)));
  v+=.16*smoothstep(-.02,.26,y);
  return max(v,0.);
}
void main(){
  float d=texture(H,uv).r*scale, a=smoothstep(-.6,.6,d), dark=smoothstep(-9.*depth,1.,d)*(1.-a)*.5;
  if(a+dark<.004){ o=vec4(0); return; }
  vec2 e=1.15/size;
  vec2 g=vec2(texture(H,uv+vec2(e.x,0)).g-texture(H,uv-vec2(e.x,0)).g, texture(H,uv+vec2(0,e.y)).g-texture(H,uv-vec2(0,e.y)).g)/2.3;
  vec3 n=normalize(vec3(-g.x,g.y,.62)), v=normalize(vec3(px*-.00012,1.));
  float L=room(reflect(-v,n)), brushed=.94+.06*vn(px*vec2(.05,1.6)+seed);
  vec3 col=mix(vec3(.93,.96,1.),vec3(1.),L)*L*brushed;
  col+=.10*tint*(1.-min(L,1.)); col=pow(max(col,0.),vec3(.92));
  col+=vec3(.8)*(1.-smoothstep(.6,2.4,abs(d-1.4)))*(.35+.65*smoothstep(-.4,.7,n.y));
  o=(vec4(min(col,1.)*a,a)+vec4(0,0,0,dark)*(1.-a))*alpha;
}`;

const FLARE = `#version 300 es
precision highp float; in vec2 uv; in vec2 px; out vec4 o; uniform float alpha; uniform vec3 tint;
void main(){
  vec2 p=(uv-.5)*2.; float r=length(p);
  float a=.0045/(abs(p.x)+.004)*pow(max(0.,1.-abs(p.y)),3.)+.0045/(abs(p.y)+.004)*pow(max(0.,1.-abs(p.x)),3.);
  vec2 q=vec2(p.x+p.y,p.x-p.y)*.7071;
  a+=.45*(.003/(abs(q.x)+.004)*pow(max(0.,1.-abs(q.y)*2.),3.)+.003/(abs(q.y)+.004)*pow(max(0.,1.-abs(q.x)*2.),3.));
  float g=exp(-r*r*70.)*1.1+exp(-r*5.)*.18;
  vec3 c=vec3(min(a,1.))+g*mix(vec3(1.),tint,.35);
  c*=(1.-smoothstep(.5,1.,r))*alpha; o=vec4(c,max(c.r,max(c.g,c.b))*.6);
}`;

export type Word = { tex: WebGLTexture; w: number; h: number };
type Program = { p: WebGLProgram; u: Record<string, WebGLUniformLocation | null> };

/** Null when this PC can't draw it. */
export function metal(canvas: HTMLCanvasElement) {
  const gl = canvas.getContext("webgl2", { alpha: true, premultipliedAlpha: true, antialias: false, depth: false });
  if (!gl) return null;
  gl.getExtension("OES_texture_float_linear");
  const program = (fs: string): Program => {
    const p = gl.createProgram()!;
    for (const [type, src] of [
      [gl.VERTEX_SHADER, VS],
      [gl.FRAGMENT_SHADER, fs],
    ] as const) {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, src);
      gl.compileShader(s);
      gl.attachShader(p, s);
    }
    gl.bindAttribLocation(p, 0, "a");
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error(`chrome: ${gl.getProgramInfoLog(p)}`);
    const u: Program["u"] = {};
    for (const n of ["box", "res", "size", "time", "scale", "alpha", "seed", "depth", "tint"]) u[n] = gl.getUniformLocation(p, n);
    return { p, u };
  };
  const M = program(METAL),
    F = program(FLARE);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  gl.enable(gl.BLEND);

  const place = (q: Program, x: number, y: number, w: number, h: number) => {
    gl.useProgram(q.p);
    gl.uniform4f(q.u.box, x, y, w, h);
    gl.uniform2f(q.u.res, canvas.width, canvas.height);
  };
  return {
    word(data: Float32Array, w: number, h: number): Word {
      const tex = gl.createTexture()!;
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG16F, w, h, 0, gl.RG, gl.FLOAT, data);
      for (const [k, v] of [
        [gl.TEXTURE_MIN_FILTER, gl.LINEAR],
        [gl.TEXTURE_MAG_FILTER, gl.LINEAR],
        [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE],
        [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE],
      ])
        gl.texParameteri(gl.TEXTURE_2D, k, v);
      return { tex, w, h };
    },
    free: (s: Word) => gl.deleteTexture(s.tex),
    clear() {
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
    },
    /** In canvas px. `depth` = how big it stands, for the dark round it. */
    draw(s: Word, x: number, y: number, w: number, h: number, o: { tint: number[]; time: number; alpha: number; seed: number; depth: number }) {
      place(M, x, y, w, h);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.bindTexture(gl.TEXTURE_2D, s.tex);
      gl.uniform2f(M.u.size, s.w, s.h);
      gl.uniform1f(M.u.scale, w / s.w);
      gl.uniform1f(M.u.time, o.time);
      gl.uniform1f(M.u.alpha, o.alpha);
      gl.uniform1f(M.u.seed, o.seed);
      gl.uniform1f(M.u.depth, o.depth);
      gl.uniform3f(M.u.tint, o.tint[0], o.tint[1], o.tint[2]);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    },
    flare(x: number, y: number, r: number, alpha: number) {
      place(F, x - r, y - r, r * 2, r * 2);
      gl.blendFunc(gl.ONE, gl.ONE);
      gl.uniform1f(F.u.alpha, alpha);
      gl.uniform3f(F.u.tint, 0.81, 0.89, 1);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    },
    end: () => gl.getExtension("WEBGL_lose_context")?.loseContext(),
  };
}
export type Metal = NonNullable<ReturnType<typeof metal>>;
