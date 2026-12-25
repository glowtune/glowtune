// Liquid glass: what's behind the window, softly blurred, bent near the edges
// like the rim of a thick lens. The page draws its tint and edge light on top.
//
// Lens adapted from Lyricod (https://github.com/Indarkdust/Lyricod-App), by
// duuuck, Apache License 2.0. Changed: worked out per pixel in the shader (no
// map picture), the bend of each colour differs a little.
//
//   shrink ─► blur across ─► blur down ─► bend (into the window)

cbuffer Glass : register(b0) {
    float4 from;  // where the pass reads: x, y, w, h in the source (0..1)
    float4 size;  // the pass's own size in px; zw = one source pixel (0..1)
    float4 blur;  // step (0..1) x, y; sigma in steps; tap count
    float4 win;   // window w, h; margin around it in the blurred picture; its shrink
    float4 lens;  // radius, bend, band (px), saturation
    float4 edge;  // x: how far the glass goes on above its top (px), unseen
};
Texture2D pic : register(t0);
SamplerState smp : register(s0);

struct V { float4 pos : SV_Position; };

V vs(uint i : SV_VertexID) {
    V o;
    o.pos = float4(i == 1 ? 3 : -1, i == 2 ? -3 : 1, 0, 1);
    return o;
}

float4 shrink(V v) : SV_Target {
    float2 at = from.xy + v.pos.xy / size.xy * from.zw;
    float2 o = from.zw / size.xy * 0.25;
    return 0.25 * (pic.Sample(smp, at + o) + pic.Sample(smp, at - o)
        + pic.Sample(smp, at + float2(o.x, -o.y)) + pic.Sample(smp, at + float2(-o.x, o.y)));
}

float4 soften(V v) : SV_Target {
    float2 at = v.pos.xy / size.xy;
    float4 sum = pic.Sample(smp, at);
    float all = 1;
    // Two neighbours per sample: the linear filter mixes them.
    for (int i = 1; i <= (int)blur.w; i++) {
        float a = i * 2 - 1, b = i * 2;
        float wa = exp(-a * a / (2 * blur.z * blur.z)), wb = exp(-b * b / (2 * blur.z * blur.z));
        float w = wa + wb, o = (a * wa + b * wb) / max(w, 1e-6);
        sum += w * (pic.Sample(smp, at + blur.xy * o) + pic.Sample(smp, at - blur.xy * o));
        all += 2 * w;
    }
    return sum / all;
}

float4 bend(V v) : SV_Target {
    float2 half_ = (win.xy + float2(0, edge.x)) * 0.5;
    float2 p = v.pos.xy + float2(0, edge.x) - half_;
    // The window's own rounded outline, one pixel soft.
    float r = min(lens.x, min(half_.x, half_.y));
    float2 q = abs(p) - half_ + r;
    float d = min(max(q.x, q.y), 0) + length(max(q, 0)) - r;
    float mask = saturate(0.5 - d);
    if (mask <= 0) return 0;

    // How deep inside the glass, and which way is out.
    float band = min(lens.z, min(half_.x, half_.y));
    float R = max(r, band);
    float2 c = abs(p) - (half_ - R);
    float2 o = max(c, 0);
    float co = length(o);
    float depth = R - co - min(max(c.x, c.y), 0);
    float2 n = co > 0 ? o / co * sign(p) : 0;
    float u = saturate(1 - depth / band);
    float s = 1 - sqrt(max(1 - u * u, 0));

    float2 scale = size.zw / win.w; // window px -> the blurred picture, 0..1
    float2 base = v.pos.xy + win.z;
    float3 col;
    col.r = pic.Sample(smp, (base - n * s * lens.y * 0.93) * scale).r;
    col.g = pic.Sample(smp, (base - n * s * lens.y) * scale).g;
    col.b = pic.Sample(smp, (base - n * s * lens.y * 1.07) * scale).b;
    float grey = dot(col, float3(0.213, 0.715, 0.072));
    col = saturate(lerp(grey.xxx, col, lens.w));
    return float4(col * mask, mask);
}
