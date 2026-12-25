// The notch's light: a bright line along the top edge that spreads out from
// the notch, and a wave shaped like the notch running out over the screen.
//
// Drawn in the page's px (`rect.zw` = physical px per page px), measured from
// the top left of the notch's screen, so it looks the same at any scale.
// `part` picks what a window draws: 0 the edge line (a strip along the top),
// 1 the wave (the whole screen, only for the second or so it runs).

struct Uniforms {
    rect: vec4<f32>,  // window x, y in the screen (physical px), scale, part
    space: vec4<f32>, // screen w, h, time (s), island 0/1
    notch: vec4<f32>, // centre x, top, w, h
    first: vec4<f32>, // colour, notch corner radius
    second: vec4<f32>, // colour, how far the line has spread
    level: vec4<f32>, // line 0..1, wave radius, wave 0..1, filled up to (px + 1; 0 = all)
};

@group(0) @binding(0) var<uniform> u: Uniforms;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = array(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(p[i], 0.0, 1.0);
}

fn round_rect(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - h + vec2(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - r;
}

// The nearer of two shapes, melting together over `k`.
fn melt(x: f32, y: f32, k: f32) -> f32 {
    let h = max(k - abs(x - y), 0.0) / k;
    return min(x, y) - h * h * k * 0.25;
}

fn bump(x: f32, w: f32) -> f32 {
    return exp(-x * x / w);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = (pos.xy + u.rect.xy) / u.rect.z;
    let size = u.space.xy;
    let t = u.space.z;
    let island = u.space.w > 0.5;
    let cx = u.notch.x;
    // The notch reaches above the screen, so its top never glows; the island
    // is a whole pill.
    let up = select(200.0, 0.0, island);
    let c = vec2(cx, u.notch.y + (u.notch.w - up) * 0.5);
    let h = vec2(u.notch.z * 0.5, (u.notch.w + up) * 0.5);
    let n = round_rect(p - c, h, u.first.w);
    let col = mix(u.first.rgb, u.second.rgb, 0.5 + 0.5 * sin((p.x - cx) / size.x * 9.0 - t * 1.3));

    var v = 0.0;
    if (u.rect.w < 0.5) {
        // The line, with a slow bright spot travelling along it.
        let d = select(melt(n, p.y, 26.0), n, island);
        let s = abs(p.x - cx);
        let spread = u.second.w;
        let reach = 1.0 - smoothstep(spread * 0.55, spread, s + max(p.y - u.notch.w, 0.0));
        let spot = pow(0.5 + 0.5 * sin(s * 0.012 - t * 2.6), 6.0);
        let o = max(d, 0.0);
        // The volume: lit from the left up to there.
        let lit = select(1.0, 1.0 - smoothstep(-10.0, 70.0, p.x + 1.0 - u.level.w), u.level.w > 0.0);
        v = (bump(o, 3.2) * (0.85 + 0.5 * spot) + exp(-o / 7.0) * 0.34
            + exp(-o / 30.0) * (0.13 + 0.1 * spot)) * step(-1.0, d) * reach * lit * u.level.x;
    } else {
        // The wave: the notch's own outline, growing. Two lines, a soft
        // trail behind them, a few glints.
        let r = u.level.y;
        let ang = atan2(p.y - u.notch.y, p.x - cx);
        let w = n + (sin(ang * 3.0 + t * 1.1) + 0.6 * sin(ang * 7.0 - t * 1.7)) * r * 0.006;
        let g = 0.55 + 0.45 * pow(0.5 + 0.5 * sin(ang * 5.0 + t * 1.9), 3.0);
        let x = w - r;
        let line = 1.6 + r * 0.0016;
        let trail = select(0.0, exp(x / (40.0 + r * 0.12)) * 0.13, x < 0.0);
        v = (bump(x, 2.0 * line * line) * g + bump(x + 9.0 + r * 0.012, 5.0) * 0.4 * g
            + exp(-abs(x) / (9.0 + r * 0.02)) * 0.3 + trail) * u.level.z;
    }
    let k = clamp(v, 0.0, 1.0);
    let light = mix(col, vec3(1.0), clamp(v * 0.75 - 0.3, 0.0, 0.85));
    return vec4(light * k, k * 0.96);
}
