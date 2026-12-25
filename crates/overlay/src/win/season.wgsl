// The Christmas garland and the Halloween branches round the screen's edge:
// small colour pictures (see season.rs) laid over the glow, with their lights.
// Premultiplied, gamma-space values like glow.wgsl's. On the beat things only
// get brighter; nothing grows.

struct Uniforms {
    rect: vec4<f32>,   // strip x, y, w, h (physical px, monitor space)
    state: vec4<f32>,  // grown 0..1, fade 0..1, clock (s), how far things swing
    screen: vec4<f32>, // w, h (px), one unit (px), beat 0..1
    bats: array<vec4<f32>, 5>, // x, y, tilt, how much of it shows
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var smooth_: sampler;
@group(0) @binding(2) var pictures: texture_2d_array<f32>;
@group(0) @binding(3) var branches: texture_2d_array<f32>;
@group(0) @binding(4) var round_: sampler;

const TAU = 6.2831853;

// `Kind` in season.rs.
const PICTURE = 0u;
const SHADOW = 1u;
const LIGHT = 2u;
const HALO = 3u;
const THREAD = 4u;
const LAMP = 5u;
const EYES = 6u;
const FLAKE = 7u;
const SPIDER = 8u;
const SILK = 9u;
const BAT = 10u;

fn place(p: vec2<f32>) -> vec4<f32> {
    let q = (p - u.rect.xy) / u.rect.zw * 2.0 - 1.0;
    return vec4(q.x, -q.y, 0.0, 1.0);
}

// ── branches ──

struct BranchOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) along: f32,
    @location(2) @interpolate(flat) layer: u32,
};

@vertex
fn branch_vs(
    @location(0) p: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) along: f32,
    @location(3) layer: u32,
) -> BranchOut {
    return BranchOut(place(p), uv, along, layer);
}

@fragment
fn branch_fs(in: BranchOut) -> @location(0) vec4<f32> {
    let texel = textureSample(branches, round_, in.uv, in.layer);
    let grown = clamp((u.state.x * 1.004 - in.along) / 0.004, 0.0, 1.0);
    return texel * grown * u.state.y;
}

// ── everything on them ──

struct ThingOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) alpha: f32,
    @location(2) @interpolate(flat) more: vec4<f32>,
    @location(3) @interpolate(flat) kind: u32,
    @location(4) @interpolate(flat) layer: u32,
};

fn turned(q: vec2<f32>, a: f32) -> vec2<f32> {
    return vec2(q.x * cos(a) - q.y * sin(a), q.x * sin(a) + q.y * cos(a));
}

/// A line from `a` to `b`, `wide` px, as a quad with a soft pixel at each side.
fn line(a: vec2<f32>, b: vec2<f32>, wide: f32, c: vec2<f32>) -> vec2<f32> {
    let d = normalize(b - a + vec2(0.0, 0.0001));
    return mix(a, b, c.y) + vec2(-d.y, d.x) * (c.x - 0.5) * (wide + 2.0);
}

/// A candle's flicker, brighter on the beat.
fn candle(phase: f32) -> f32 {
    let t = u.state.z;
    let f = 0.74 + 0.14 * sin(t * 7.3 + phase * 5.0) * sin(t * 2.9 + phase)
        + 0.12 * sin(t * 13.1 + phase * 3.0);
    return min(f + 0.3 * u.screen.w, 1.15);
}

@vertex
fn thing_vs(
    @builtin(vertex_index) i: u32,
    @location(0) at: vec4<f32>,    // x, y, size, turn
    @location(1) hold: vec4<f32>,  // held at (fractions), flip ±1, along 0..1
    @location(2) moves: vec4<f32>, // sway, phase, string (px)
    @location(3) more: vec4<f32>,
    @location(4) kind: u32,
    @location(5) layer: u32,
) -> ThingOut {
    let c = vec2(f32(i & 1u), f32(i >> 1u));
    let t = u.state.z;
    let unit = u.screen.z;
    let phase = moves.y;
    let w = clamp((u.state.x * 1.1 - hold.w) / 0.1, 0.0, 1.0);
    let open = 1.0 - pow(1.0 - w, 4.0);
    var size = at.z * open;
    var p = at.xy;
    var a = at.w;
    var alpha = u.state.y;
    var info = more;
    var picture = layer;

    // Hanging things swing like a pendulum, leaves just stir.
    if (moves.z > 0.0) {
        a += u.state.w * (0.075 * sin(t * 1.15 + phase) + 0.03 * sin(t * 2.3 + phase * 2.0));
        p += vec2(-sin(a), cos(a)) * moves.z * open;
    } else {
        a += u.state.w * moves.x * sin(t * 0.9 + phase);
    }

    switch (kind) {
        case SHADOW: {
            p += vec2(1.5, 3.0) * unit;
            alpha *= more.x;
        }
        case LIGHT: { alpha *= min(candle(phase), 1.0) * open; }
        case HALO: {
            p.y += (0.52 - hold.y) * size;
            size *= 1.7;
            alpha *= 0.36 * candle(phase) * open;
            info = vec4(1.0, 0.541, 0.122, 0.0);
            return ThingOut(place(p + (c - 0.5) * size), c, alpha, info, kind, layer);
        }
        case THREAD: {
            alpha *= min(open * 3.0, 1.0);
            return ThingOut(place(line(at.xy, p, more.w, c)), c, alpha, info, kind, layer);
        }
        case LAMP: {
            // Four groups take turns.
            let on = 0.34 + 0.66 * pow(0.5 + 0.5 * sin(t * 1.9 + phase), 1.6);
            info.y = min(on * 0.8 + 0.6 * u.screen.w * more.y, 1.0);
            size = at.z;
            alpha *= open;
        }
        case EYES: {
            size = at.z;
            alpha *= clamp(open * 10.0 - 9.0, 0.0, 1.0);
            // A quick blink every five seconds.
            let into = fract((t * 1.2 + phase) / TAU) * 5.236;
            info.w = min(abs(into - 0.08) / 0.08, 1.0);
        }
        case FLAKE: {
            let r = at.z;
            p = vec2(at.x * u.screen.x + sin(t * 0.6 + phase) * 16.0 * unit, fract(at.y + t * more.x) * u.screen.y);
            p.x = p.x - floor(p.x / u.screen.x) * u.screen.x;
            let far = min(min(p.x, u.screen.x - p.x), min(p.y, u.screen.y - p.y));
            alpha *= 0.85 * clamp(1.0 - far / (95.0 * unit), 0.0, 1.0) * u.state.x;
            size = 2.0 * r + 2.0;
        }
        case SPIDER, SILK: {
            let down = 120.0 + 34.0 * sin(t * 0.5) + 8.0 * sin(t * 1.7);
            p = at.xy + vec2(3.0 * sin(t * 0.8), down * open) * unit;
            size = at.z;
            alpha *= min(open * 3.0, 1.0);
            if (kind == SILK) {
                return ThingOut(place(line(vec2(at.x, 0.0), p, more.w, c)), c, alpha * 0.6, info, kind, layer);
            }
        }
        case BAT: {
            let b = u.bats[u32(more.x)];
            p = b.xy;
            a = b.z;
            alpha *= b.w * clamp(u.state.x * 10.0 - 9.0, 0.0, 1.0);
            // Eight pictures, wings down to wings up.
            picture = layer + u32(round((sin(t * 11.0 + phase) * 0.5 + 0.5) * 7.0));
        }
        default: {}
    }
    let q = (c - hold.xy) * size * vec2(hold.z, 1.0);
    return ThingOut(place(p + turned(q, a)), c, alpha, info, kind, picture);
}

/// A soft round light, `r` = 0 in the middle, 1 at its end.
fn spot(r: f32) -> f32 {
    return select(mix(1.0, 0.44, r * 4.0), 0.44 * (1.0 - (r - 0.25) / 0.75), r > 0.25) * step(r, 1.0);
}

/// `color` at `a`, laid over `under` (premultiplied).
fn over(under: vec4<f32>, color: vec3<f32>, a: f32) -> vec4<f32> {
    return vec4(color * a, a) + under * (1.0 - a);
}

/// Inside a round shape: 1, outside: 0, with a soft pixel between. `d` px.
fn inside(d: f32) -> f32 {
    return clamp(0.5 - d, 0.0, 1.0);
}

@fragment
fn thing_fs(in: ThingOut) -> @location(0) vec4<f32> {
    // (Looked up first: sampling isn't allowed inside branches.)
    let texel = textureSample(pictures, smooth_, in.uv, in.layer);
    let unit = u.screen.z;
    let c = in.uv - 0.5;
    switch (in.kind) {
        case SHADOW: {
            // Soft: the same picture, small, looked at five times.
            var a = 0.0;
            for (var i = 0; i < 5; i++) {
                let t = f32(i) * 1.2566;
                let o = vec2(cos(t), sin(t)) * 0.03;
                a += textureSampleLevel(pictures, smooth_, in.uv + o, in.layer, 3.0).a;
            }
            return vec4(0.0, 0.0, 0.0, a * 0.2 * in.alpha);
        }
        // Added to the pumpkin under it, never covering it.
        case LIGHT: { return vec4(texel.rgb * in.alpha, 0.0); }
        case HALO: {
            // Gone before the strip window ends, or it would be cut off there.
            let p = in.pos.xy + u.rect.xy;
            let far = min(min(p.x, u.screen.x - p.x), min(p.y, u.screen.y - p.y));
            let a = spot(length(c) * 2.0) * in.alpha * (1.0 - smoothstep(60.0, 112.0, far / unit));
            return vec4(in.more.rgb * a, a);
        }
        case THREAD, SILK: {
            let wide = in.more.w;
            let a = inside(abs(c.x) * (wide + 2.0) - wide * 0.5) * in.alpha;
            return vec4(in.more.rgb * a, a);
        }
        case LAMP: {
            let r = length(c) * 30.0;
            let warm = vec3(1.0, 0.776, 0.361);
            var out = over(vec4(0.0), warm, spot(r / 15.0) * in.more.y * 0.75);
            out = over(out, warm, inside((r - 2.5 * in.more.x) * unit));
            out = over(out, vec3(1.0, 0.984, 0.914), inside((r - 1.65 * in.more.x) * unit) * in.more.y);
            return out * in.alpha;
        }
        case EYES: {
            var out = vec4(0.0);
            for (var i = 0; i < 2; i++) {
                let d = f32(i) * 2.0 - 1.0;
                let q = c * 24.0 - vec2(d * 4.2, 0.0);
                let up = in.more.w + 0.005;
                out = over(out, in.more.rgb, spot(length(q) / 7.0) * 0.45 * in.more.w);
                let e = vec2(2.5, 2.1 * up);
                out = over(out, in.more.rgb, inside((length(turned(q, -d * 0.35) / e) - 1.0) * e.y * unit) * min(up * 2.0, 1.0));
                let k = vec2(0.7, 1.9 * up);
                out = over(out, vec3(0.078, 0.039, 0.024), inside((length(q / k) - 1.0) * min(k.x, k.y) * unit) * min(up * 2.0, 1.0));
            }
            return out * in.alpha;
        }
        case FLAKE: {
            // Its quad is the flake and one pixel round it.
            let r = 0.5 / fwidth(in.uv.x);
            let a = inside(length(c) * 2.0 * r - (r - 1.0)) * in.alpha;
            return vec4(a);
        }
        default: { return texel * in.alpha; }
    }
}
