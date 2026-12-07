//! Plays a planned transition: one frame of each song in, one mixed frame out.
//!
//! ```text
//!  beatmix (u = blend progress, 0..1):
//!     new highs   ↗ under a low-pass opening 2.5 → 20 kHz over the first half
//!     new mids    ↗ from b_mids_in (0, or once the old singer is done)
//!     bass        old ──────────┐ swap on the downbeat ┌────────── new
//!     old mids    ──────────────────── a_mids_out ↘ (between two lines)
//!     old highs   ─────────────── .55 ↘ .95
//!     sum capped at 1.2 (1.4 once one deck carries the bass), so the two
//!     songs never stack into a loud bump
//!
//!  rise: old song only; a high-pass climbs 20 → 700 Hz, half-beat
//!        echoes build, it swells ~3 dB, drops out for the last half beat,
//!        and the new song lands at full on the bar (the echoes ring on)
//!
//!  fade: equal power; the old bass leaves first, the new bass comes last
//!  echo-out: `dj::Fx` (the current engine's move)
//! ```
//! Each deck goes through a 3-band split (`dj::Bands`, Linkwitz–Riley: the
//! bands add back up to the song, so turning one down never cancels another).

use std::collections::VecDeque;
use std::f32::consts::FRAC_PI_2;

use super::plan::{Kind, Plan};
use crate::dj::{Bands, Biquad, Fx, Move};
use crate::player::Frame;

/// Filters are retuned every this many frames.
const RETUNE: usize = 32;

fn ramp(u: f64, from: f64, to: f64) -> f32 {
    if to <= from {
        return if u >= from { 1.0 } else { 0.0 };
    }
    ((u - from) / (to - from)).clamp(0.0, 1.0) as f32
}
fn fade_in(x: f32) -> f32 {
    (x * FRAC_PI_2).sin()
}
fn fade_out(x: f32) -> f32 {
    (x * FRAC_PI_2).cos()
}
fn log_glide(from: f32, to: f32, x: f32) -> f32 {
    from * (to / from).powf(x.clamp(0.0, 1.0))
}
fn add(a: Frame, b: Frame) -> Frame {
    [a[0] + b[0], a[1] + b[1]]
}
fn scale(a: Frame, g: f32) -> Frame {
    [a[0] * g, a[1] * g]
}

/// A simple feedback echo (for rise).
struct Echo {
    line: Vec<Frame>,
    at: usize,
    hp: Biquad,
    feedback: f32,
}

impl Echo {
    fn new(len: usize, sr: f32, feedback: f32) -> Self {
        let mut hp = Biquad::new();
        hp.set(true, 300.0, sr);
        Self {
            line: vec![[0.0; 2]; len.max(1)],
            at: 0,
            hp,
            feedback,
        }
    }
    /// Sends `x` in, returns what comes back.
    fn step(&mut self, x: Frame) -> Frame {
        let out = self.line[self.at];
        let back = self.hp.process(add(x, scale(out, self.feedback)));
        self.line[self.at] = back;
        self.at = (self.at + 1) % self.line.len();
        out
    }
}

/// The mixer for one transition.
pub struct Blender {
    plan: Plan,
    sr: f32,
    a: Bands,
    b: Bands,
    b_lp: Biquad,
    a_hp: [Biquad; 2],
    echo: Echo,
    fx: Option<Fx>,
    /// Frames the echo keeps ringing after the blend.
    pub tail: usize,
}

impl Blender {
    pub fn new(plan: &Plan, sample_rate: u32) -> Self {
        let sr = sample_rate as f32;
        let beat = if plan.beat > 0.0 {
            plan.beat as usize
        } else {
            sample_rate as usize / 2
        };
        let fx = (plan.kind == Kind::EchoOut).then(|| {
            Fx::new(
                Move::EchoOut,
                sample_rate,
                plan.len,
                Some((beat, (plan.len as f64 * 0.4) as usize)),
            )
        });
        Self {
            plan: plan.clone(),
            sr,
            a: Bands::new(sample_rate),
            b: Bands::new(sample_rate),
            b_lp: Biquad::new(),
            a_hp: [Biquad::new(), Biquad::new()],
            echo: Echo::new(beat / 2, sr, 0.5),
            fx,
            tail: if plan.kind == Kind::Rise { beat * 4 } else { 0 },
        }
    }

    /// One frame of the blend: `a` the old song, `b` the new one (already on
    /// the old song's beats, loudness-matched), `pos` in 0..len.
    pub fn frame(&mut self, a: Frame, b: Frame, pos: usize) -> Frame {
        let u = (pos as f64 + 0.5) / self.plan.len.max(1) as f64;
        match self.plan.kind {
            Kind::Beatmix => self.beatmix(a, b, u, pos),
            Kind::Fade => self.fade(a, b, u, pos),
            Kind::Layer => self.layer(a, b, u),
            Kind::Rise => self.rise(a, u, pos),
            Kind::EchoOut => match self.fx.as_mut() {
                Some(fx) => fx.frame(a, b, pos),
                None => b,
            },
        }
    }

    /// After the blend: `b` plus whatever still rings (rise's echoes).
    pub fn after(&mut self, b: Frame, k: usize) -> Frame {
        if k < self.tail {
            let fade = 1.0 - k as f32 / self.tail as f32;
            return add(b, scale(self.echo.step([0.0; 2]), fade));
        }
        b
    }

    fn beatmix(&mut self, a: Frame, b: Frame, u: f64, pos: usize) -> Frame {
        let p = &self.plan;
        let one = p.beat / p.len.max(1) as f64;
        let (al, am, ah) = self.a.split(a);
        let (bl, bm, bh) = self.b.split(b);
        // Bass: one deck at a time, swapped over one beat from the downbeat.
        let a_low = fade_out(ramp(u, p.swap, p.swap + one));
        let b_low = fade_in(ramp(u, p.swap, p.swap + one));
        let out_end = (p.a_mids_out + 0.25).min(1.0);
        let a_mid = fade_out(ramp(u, p.a_mids_out, out_end));
        let in_end = (p.b_mids_in + 0.3).min(1.0);
        let b_mid = fade_in(ramp(u, p.b_mids_in.min(in_end - one), in_end));
        let a_high = fade_out(ramp(u, 0.55, 0.95));
        let b_high = fade_in(ramp(u, 0.0, 0.25));
        if pos.is_multiple_of(RETUNE) {
            let x = ramp(u, 0.0, 0.5);
            self.b_lp.set(false, log_glide(2500.0, 20000.0, x), self.sr);
        }
        let bh = self.b_lp.process(bh);
        // Two songs at full would bump up the level: cap the sum.
        let cap = if u >= p.swap + one { 1.4 } else { 1.2 };
        let fit = |x: f32, y: f32| if x + y > cap { cap / (x + y) } else { 1.0 };
        let km = fit(a_mid, b_mid);
        let kh = fit(a_high, b_high);
        let mut out = [0.0; 2];
        for c in 0..2 {
            out[c] = al[c] * a_low
                + bl[c] * b_low
                + (am[c] * a_mid + bm[c] * b_mid) * km
                + (ah[c] * a_high + bh[c] * b_high) * kh;
        }
        out
    }

    /// Measured from a 16-bar DJ-style mix, band by band:
    ///
    /// ```text
    ///  bar          0    ½    1    2 ─────────────────────── 15   16
    ///  new highs    ↗ half ↗ full
    ///  new mids             ↗ full on bar 1 ────────────────────────────
    ///  new bass             ↗ full on bar 1 (bass swapped) ─────────────
    ///  old bass     full ──── ↘ gone
    ///  old mids     full ─────── ↘ −7 dB ──── ↘ gone (between two lines)
    ///  old highs    full ─────────────────────── ↘ gone over two bars
    /// ```
    fn layer(&mut self, a: Frame, b: Frame, u: f64) -> Frame {
        let bar = 1.0 / (self.plan.bars.max(1) as f64);
        let (al, am, ah) = self.a.split(a);
        let (bl, bm, bh) = self.b.split(b);
        // Highs first (about half up over bar 0), then everything at once on
        // bar 1, with the bass swapped there.
        let b_high =
            (0.55 * fade_in(ramp(u, 0.0, 0.5 * bar))).max(fade_in(ramp(u, 0.9 * bar, 1.1 * bar)));
        let b_rest = fade_in(ramp(u, 0.9 * bar, 1.15 * bar));
        let a_low = fade_out(ramp(u, 0.95 * bar, 1.6 * bar));
        // The old song leaves where its singer stops (`a_mids_out`, between
        // two lines): its mids over one bar, its highs over two. At 1.0 it
        // stays to the last bar, as in the video (which felt crowded).
        let out = self.plan.a_mids_out.min(1.0 - bar);
        let a_mid = (1.0 - 0.55 * ramp(u, 0.5 * bar, 2.0 * bar))
            * fade_out(ramp(u, out, (out + bar).min(1.0)));
        let a_high = fade_out(ramp(u, out, (out + 2.0 * bar).min(1.0)));
        let mut out = [0.0; 2];
        for c in 0..2 {
            out[c] = al[c] * a_low
                + am[c] * a_mid
                + ah[c] * a_high
                + bl[c] * b_rest
                + bm[c] * b_rest
                + bh[c] * b_high;
        }
        out
    }

    fn fade(&mut self, a: Frame, b: Frame, u: f64, pos: usize) -> Frame {
        let (al, am, ah) = self.a.split(a);
        let (bl, bm, bh) = self.b.split(b);
        let ga = fade_out(u as f32);
        let gb = fade_in(u as f32);
        let a_low = fade_out(ramp(u, 0.0, 0.6));
        let b_low = fade_in(ramp(u, self.plan.swap - 0.2, 1.0));
        if pos.is_multiple_of(RETUNE) {
            self.b_lp.set(
                false,
                log_glide(1200.0, 20000.0, ramp(u, 0.0, 0.6)),
                self.sr,
            );
        }
        let b_rest = self.b_lp.process(add(bm, bh));
        let mut out = [0.0; 2];
        for c in 0..2 {
            out[c] = (al[c] * a_low + am[c] + ah[c]) * ga + (bl[c] * b_low + b_rest[c]) * gb;
        }
        out
    }

    fn rise(&mut self, a: Frame, u: f64, pos: usize) -> Frame {
        if pos.is_multiple_of(RETUNE) {
            let hz = log_glide(20.0, 700.0, (u as f32).powf(1.5));
            for f in &mut self.a_hp {
                f.set(true, hz, self.sr);
            }
        }
        let once = self.a_hp[0].process(a);
        let lifted = self.a_hp[1].process(once);
        let swell = 1.0 + 0.4 * u as f32;
        // The last half beat: only the echoes, then the drop.
        let gap = self.plan.beat / 2.0 / self.plan.len.max(1) as f64;
        let dry = if u > 1.0 - gap { 0.0 } else { swell };
        let send = 0.65 * (u as f32).powi(2);
        let wet = self.echo.step(scale(lifted, send * dry.max(0.3)));
        add(scale(lifted, dry), wet)
    }
}

/// Renders a transition offline (demos and tests): `lead` frames of the old
/// song, the blend, then `tail` frames of the new song. Both songs whole;
/// the plan's positions are frames into them. Returns the sound and where
/// the blend starts in it.
pub fn render(
    a: &[Frame],
    b: &[Frame],
    plan: &Plan,
    sample_rate: u32,
    lead: usize,
    tail: usize,
) -> (Vec<Frame>, usize) {
    let start = plan.a_start.round() as usize;
    let from = start.saturating_sub(lead);
    let mut out: Vec<Frame> = a[from..start.min(a.len())].to_vec();
    let mix_at = out.len();
    let mut blender = Blender::new(plan, sample_rate);
    let buf: VecDeque<Frame> = b.iter().copied().collect();
    let mut b_src = crate::stretch::Source::new(sample_rate, plan.b_cue);
    let mut b_plain = plan.b_cue.round() as usize;
    let stretched = (plan.speed - 1.0).abs() > 1e-6;
    let mut next_b = |rate: f64| -> Frame {
        let f = if stretched {
            b_src.next(&buf, 0, rate).unwrap_or([0.0; 2])
        } else {
            let f = b.get(b_plain).copied().unwrap_or([0.0; 2]);
            b_plain += 1;
            f
        };
        scale(f, plan.b_gain)
    };
    // The rise keeps the new song silent until its drop.
    let b_waits = plan.kind == Kind::Rise;
    for pos in 0..plan.len {
        let af = a.get(start + pos).copied().unwrap_or([0.0; 2]);
        let bf = if b_waits {
            [0.0; 2]
        } else {
            next_b(plan.speed)
        };
        out.push(blender.frame(af, bf, pos));
    }
    // Then the new song eases back to its own tempo over 6 s.
    let ease = sample_rate as usize * 6;
    for k in 0..tail {
        let rate = if k < ease {
            plan.speed + (1.0 - plan.speed) * (k as f64 / ease as f64)
        } else {
            1.0
        };
        let bf = next_b(rate);
        out.push(blender.after(bf, k));
    }
    (out, mix_at)
}

/// The new song alone as the blend plays it (on the old song's beats), for
/// checking that the beats really stay together.
pub fn stretched(b: &[Frame], plan: &Plan, sample_rate: u32) -> Vec<Frame> {
    let buf: VecDeque<Frame> = b.iter().copied().collect();
    let mut src = crate::stretch::Source::new(sample_rate, plan.b_cue);
    (0..plan.len)
        .map(|_| src.next(&buf, 0, plan.speed).unwrap_or([0.0; 2]))
        .collect()
}
