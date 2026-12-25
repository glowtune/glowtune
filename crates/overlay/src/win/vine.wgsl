// The rose vine round the screen's edge: grey metal pictures (see vine.rs),
// laid over the glow. Premultiplied, gamma-space values like glow.wgsl's.

struct Uniforms {
    rect: vec4<f32>,   // strip x, y, w, h (physical px, monitor space)
    state: vec4<f32>,  // grown 0..1, fade 0..1, swaying clock (s), sway strength
    flash: vec4<f32>,  // the song's colour (gamma-space), beat 0..1
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var smooth_: sampler;
@group(0) @binding(2) var sprites: texture_2d_array<f32>;
@group(0) @binding(3) var stems: texture_2d_array<f32>;

fn place(p: vec2<f32>) -> vec4<f32> {
    let q = (p - u.rect.xy) / u.rect.zw * 2.0 - 1.0;
    return vec4(q.x, -q.y, 0.0, 1.0);
}

// Polished metal: a touch cool; on the beat its bright spots catch the
// song's colour for a moment.
fn metal(texel: vec2<f32>, a: f32) -> vec4<f32> {
    let grey = texel.x / max(texel.y, 0.001);
    let lit = grey * grey * u.flash.w;
    let color = grey * vec3(0.978, 1.0, 1.04) + u.flash.rgb * lit * 0.25 + vec3(lit * 0.12);
    let alpha = texel.y * a;
    return vec4(min(color, vec3(1.0)) * alpha, alpha);
}

struct StemOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) along: f32,
    @location(2) @interpolate(flat) layer: u32,
};

@vertex
fn stem_vs(
    @location(0) p: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) along: f32,
    @location(3) layer: u32,
) -> StemOut {
    return StemOut(place(p), uv, along, layer);
}

@fragment
fn stem_fs(in: StemOut) -> @location(0) vec4<f32> {
    let texel = textureSample(stems, smooth_, in.uv, in.layer).rg;
    let grown = clamp((u.state.x * 1.004 - in.along) / 0.004, 0.0, 1.0);
    return metal(texel, grown * u.state.y);
}

struct SpriteOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) alpha: f32,
    @location(2) @interpolate(flat) layer: u32,
    @location(3) @interpolate(flat) shadow: f32,
};

@vertex
fn sprite_vs(
    @builtin(vertex_index) i: u32,
    @location(0) at: vec4<f32>,    // x, y, size, turn
    @location(1) hold: vec4<f32>,  // held at (fractions), flip ±1, along 0..1
    @location(2) sway: vec4<f32>,  // how far, speed, phase, shade (0 = the picture itself)
    @location(3) drop: vec2<f32>,  // moved by (the shadow)
    @location(4) layer: u32,
) -> SpriteOut {
    let c = vec2(f32(i & 1u), f32(i >> 1u));
    let w = clamp((u.state.x * 1.12 - hold.w) / 0.12, 0.0, 1.0);
    let open = 1.0 - pow(1.0 - w, 4.0);
    let a = at.w + sway.x * u.state.w * sin(u.state.z * sway.y + sway.z);
    let q = (c - hold.xy) * at.z * open * vec2(hold.z, 1.0);
    let turned = vec2(q.x * cos(a) - q.y * sin(a), q.x * sin(a) + q.y * cos(a));
    let shown = select(min(open * 3.0, 1.0), sway.w * open, sway.w > 0.0);
    return SpriteOut(place(at.xy + drop + turned), c, shown * u.state.y, layer, sway.w);
}

@fragment
fn sprite_fs(in: SpriteOut) -> @location(0) vec4<f32> {
    let texel = textureSample(sprites, smooth_, in.uv, in.layer).rg;
    if (in.shadow == 0.0) { return metal(texel, in.alpha); }
    // A soft shadow: the same picture, small, looked at five times.
    var a = 0.0;
    for (var i = 0; i < 5; i++) {
        let t = f32(i) * 1.2566;
        let o = vec2(cos(t), sin(t)) * 0.022;
        a += textureSampleLevel(sprites, smooth_, clamp(in.uv + o, vec2(0.0), vec2(1.0)), in.layer, 3.0).g;
    }
    return vec4(0.0, 0.0, 0.0, a * 0.2 * in.alpha);
}
