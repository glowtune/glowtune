//! Automix v2 inside the live engine (the Player), next to the current
//! handover. Two parts:
//!
//! ```text
//!  1. the spot: in the old song's last ~75 s, every bar is measured as it is
//!     captured (the service plays ahead of what you hear). When a one-bar
//!     break shows up with the old song still at full energy, "cut now" goes
//!     to the app, which presses Next: the blend then starts 2 beats into the
//!     bar before the break and ends right where the old song was cut.
//!  2. the plan: once the new song's first seconds are in, both are studied.
//!     Close tempos (≤ 4 %), keys that get along and singers that don't talk
//!     over each other: a layered blend. Otherwise the current handover.
//! ```

use std::collections::VecDeque;
use std::thread::JoinHandle;

use super::{analysis, plan, render};
use crate::player::Frame;

/// Bars in a layered blend (8 felt right; 16 was long and crowded).
pub const LAYER_BARS: usize = 8;
/// The blend starts this many beats into the bar before the break, and the
/// new song comes in at the same beat of its bar. Picked by ear (2026-12-04:
/// `b-2beats-later` over the bar line and over the video's later cue).
pub const LAYER_LEAD_BEATS: usize = 2;
/// Largest tempo change for a layered blend: both songs play at full, so a
/// bigger change is easy to hear. (The approved mix used 0.8 %.)
const LAYER_MAX_STRETCH: f64 = 0.04;
/// Seconds of the old song studied for its beat grid when the watch starts.
const GRID_SECS: usize = 20;
/// Seconds of the new song the plan needs before the blend starts.
pub const B_STUDY_SECS: f32 = 15.0;

/// Watches the old song's end for a good place to cut.
pub struct SpotWatch {
    job: Option<JoinHandle<Option<(f64, u64)>>>,
    /// Frames per beat and the absolute index of a downbeat.
    grid: Option<(f64, u64)>,
    /// Mean power of each beat since the grid's downbeat.
    beats: Vec<f32>,
    /// Gave up (no beat, or fell behind playback).
    dead: bool,
    /// Found one already (one per song).
    fired: bool,
}

/// A place to cut the old song.
#[derive(Debug, Clone, Copy)]
pub struct Spot {
    /// Absolute index where the blend starts (a bar before the break).
    pub start: u64,
    /// Blend length (frames).
    pub len: usize,
    /// How clear the break is (dB).
    pub depth: f32,
    pub bpm: f32,
}

fn power(x: impl Iterator<Item = Frame>, n: usize) -> f32 {
    let sum: f32 = x.map(|f| (f[0] * f[0] + f[1] * f[1]) * 0.5).sum();
    sum / n.max(1) as f32
}

impl SpotWatch {
    /// Starts from the newest `GRID_SECS` of `buf` (absolute index `base`).
    pub fn start(buf: &VecDeque<Frame>, base: u64, sr: u32) -> Self {
        let n = (GRID_SECS * sr as usize).min(buf.len());
        let from = buf.len() - n;
        let frames: Vec<Frame> = buf.range(from..).copied().collect();
        let at = base + from as u64;
        let job = std::thread::Builder::new()
            .name("glowtune-automix-grid".into())
            .spawn(move || {
                let t = crate::tempo::estimate(&frames, sr)?;
                if t.confidence < analysis::GRID_CONFIDENCE {
                    return None;
                }
                let (down, _) = crate::tempo::downbeat(&frames, sr, &t)?;
                Some((t.period, at + down as u64))
            })
            .ok();
        Self {
            job,
            grid: None,
            beats: Vec::new(),
            dead: false,
            fired: false,
        }
    }

    /// Measures any bars completed since the last call; returns a spot when
    /// cutting right now makes a good blend.
    pub fn update(&mut self, buf: &VecDeque<Frame>, base: u64, sr: u32) -> Option<Spot> {
        if self.dead || self.fired {
            return None;
        }
        if self.grid.is_none() {
            let job = self.job.as_ref()?;
            if !job.is_finished() {
                return None;
            }
            match self.job.take().and_then(|j| j.join().ok()).flatten() {
                Some(g) => {
                    tracing::info!(
                        "automix: old song's beat for the break watch: {:.1} BPM",
                        60.0 * sr as f64 / g.0
                    );
                    self.grid = Some(g);
                }
                None => {
                    tracing::info!("automix: the old song has no steady beat, no spot to look for");
                    self.dead = true;
                    return None;
                }
            }
        }
        let (period, origin) = self.grid?;
        let newest = base + buf.len() as u64;
        let mut added = false;
        loop {
            let k = self.beats.len() as f64;
            let s = origin as f64 + k * period;
            let e = s + period;
            if e as u64 > newest {
                break;
            }
            if (s as u64) < base {
                self.dead = true;
                return None;
            }
            let (s, e) = ((s as u64 - base) as usize, (e as u64 - base) as usize);
            self.beats.push(power(buf.range(s..e).copied(), e - s));
            added = true;
        }
        let n = self.beats.len();
        if !added || n < 64 {
            return None;
        }
        // Once per 8 bars, how loud the last bars were (for the log).
        if n.is_multiple_of(32) {
            let bar = |k: usize| {
                let p = self.beats[k..k + 4].iter().sum::<f32>() / 4.0;
                format!("{:.1}", 10.0 * (p + 1e-12).log10())
            };
            let last: Vec<String> = (n / 4 - 8..n / 4).map(|b| bar(b * 4)).collect();
            tracing::debug!("automix: last 8 bars (dB): {}", last.join(" "));
        }
        // The blend that a cut right now would make: LAYER_BARS bars from
        // LAYER_LEAD_BEATS into the bar before a break, ending at the newest
        // complete beat.
        let lead = LAYER_LEAD_BEATS as i64;
        let start = n as i64 - (LAYER_BARS * 4) as i64 - lead;
        let found = plan::break_starts(&self.beats, LAYER_BARS)
            .into_iter()
            .find(|(s, _)| *s == start)?;
        self.fired = true;
        Some(Spot {
            start: (origin as f64 + (start + lead) as f64 * period) as u64,
            len: (LAYER_BARS as f64 * 4.0 * period) as usize,
            depth: found.1,
            bpm: (60.0 * sr as f64 / period) as f32,
        })
    }
}

/// A layered blend ready to start (absolute frame indexes).
#[derive(Debug, Clone, Copy)]
pub struct LayerPlan {
    pub start: u64,
    pub len: usize,
    pub beat: f64,
    pub b_down: f64,
    pub speed: f64,
    pub a_bpm: f32,
    pub b_bpm: f32,
    pub b_gain: f32,
    pub a_mids_out: f64,
    pub bars: usize,
}

impl LayerPlan {
    /// The mixer for it.
    pub fn blender(&self, sr: u32) -> render::Blender {
        let p = plan::Plan {
            kind: plan::Kind::Layer,
            a_start: 0.0,
            len: self.len,
            b_cue: 0.0,
            speed: self.speed,
            beat: self.beat,
            bars: self.bars,
            swap: 1.0 / self.bars as f64,
            a_mids_out: self.a_mids_out,
            b_mids_in: 1.0 / self.bars as f64,
            b_gain: self.b_gain,
            score: 0.0,
            notes: Vec::new(),
        };
        render::Blender::new(&p, sr)
    }
}

/// Studies the old song's end (`a`, from absolute index `a_from`, cut at
/// `a_end`) and the new song's start (`b`, from `b_from`). `spot`: where the
/// spot watch wanted the blend to start; `vocals`: sung lines, absolute.
/// `Err` says why it isn't layered (for the log).
#[allow(clippy::too_many_arguments)]
pub fn plan_layered(
    a: &[Frame],
    a_from: u64,
    a_end: u64,
    b: &[Frame],
    b_from: u64,
    sr: u32,
    spot: Option<u64>,
    vocals: &[(u64, u64)],
) -> Result<(LayerPlan, String), String> {
    let an_a = analysis::analyze(a, sr);
    let an_b = analysis::analyze(b, sr);
    let ga = an_a
        .usable_grid()
        .ok_or("the old song has no clear beat at its end")?;
    let gb = an_b
        .usable_grid()
        .ok_or("the new song has no clear beat at its start")?;
    let speed = [0.5, 1.0, 2.0]
        .into_iter()
        .map(|k| gb.period * k / ga.period)
        .min_by(|x, y| x.ln().abs().total_cmp(&y.ln().abs()))
        .unwrap_or(1.0);
    if speed.ln().abs() > LAYER_MAX_STRETCH.ln_1p() {
        return Err(format!(
            "tempos {:.0} and {:.0} BPM are more than 4 % apart",
            ga.bpm(sr),
            gb.bpm(sr)
        ));
    }
    // Keys: from 15–30 s of sound they are often unsure. Only a clear clash
    // (both sure, more than a step apart on the Camelot wheel) says no.
    let sure = |k: &Option<analysis::Key>| k.filter(|k| k.confidence > 0.15);
    let key_note = match (sure(&an_a.key), sure(&an_b.key)) {
        (Some(x), Some(y)) if x.distance(&y) > 1 => {
            return Err(format!("keys {} and {} clash", x.camelot(), y.camelot()));
        }
        (Some(x), Some(y)) => format!("keys {} → {}", x.camelot(), y.camelot()),
        _ => format!(
            "keys unsure ({} → {})",
            an_a.key.map_or("?".into(), |k| k.camelot()),
            an_b.key.map_or("?".into(), |k| k.camelot())
        ),
    };
    let len = LAYER_BARS as f64 * ga.bar();
    let end = (a_end - a_from) as f64;
    // Start: the spot (snapped to the grid), or the last bar line from
    // which the whole blend fits before the cut.
    let last = ((end - len - ga.downbeat) / ga.period).floor() as i64;
    let wanted = spot
        .filter(|s| *s >= a_from)
        .map(|s| ((s - a_from) as f64 - ga.downbeat) / ga.period)
        .map(|k| k.round() as i64)
        .unwrap_or(last)
        .min(last);
    let a_start = ga.downbeat + wanted as f64 * ga.period;
    if a_start < 0.0 {
        return Err("not enough of the old song was captured for 8 bars".into());
    }
    // The new song comes in at the same beat of a bar as the old song is at
    // (LAYER_LEAD_BEATS, from the spot), so downbeats meet: the first such
    // beat once it is audible. That can lie in the bar before the window's
    // first downbeat (the study starts past the silence before the song).
    let phase = wanted.rem_euclid(analysis::BEATS_PER_BAR as i64) as f64;
    let first =
        ((an_b.audible.0 as f64 - gb.downbeat - phase * gb.period) / gb.bar()).ceil() as i64;
    let grid_cue = gb.bar_at(first) + phase * gb.period;
    // Then by ear: where the two songs' hits really land together, within
    // a little over half a beat of the grids' guess (live, the two grids
    // were half a beat apart between them: heard as "early").
    let (b_cue, nudge) =
        analysis::line_up_hits(&a[a_start as usize..], b, grid_cue, speed, ga.period, sr);
    tracing::info!(
        "automix: layered from frame {:.0} of the old song's capture, the new song from {:.0} (beat {} of the bar; hits lined up {:+.0} ms, clarity {:.2})",
        a_from as f64 + a_start,
        b_from as f64 + b_cue,
        phase as i64 + 1,
        (b_cue - grid_cue) * 1000.0 / sr as f64,
        nudge.map_or(0.0, |n| n.1)
    );
    // Singers (synced lyrics), in each window's frames.
    let rel = |from: u64| -> Vec<(f64, f64)> {
        vocals
            .iter()
            .map(|&(s, e)| (s as f64 - from as f64, e as f64 - from as f64))
            .collect()
    };
    let (va, vb) = (rel(a_from), rel(b_from));
    let count =
        |v: &[(f64, f64)], n: usize| v.iter().filter(|l| l.1 > 0.0 && l.0 < n as f64).count();
    tracing::info!(
        "automix: sung lines in the studied sound: old song {}, new song {}",
        count(&va, a.len()),
        count(&vb, b.len())
    );
    let side_a = plan::Side {
        analysis: &an_a,
        frames: a.len(),
        vocals: &va,
    };
    let side_b = plan::Side {
        analysis: &an_b,
        frames: b.len(),
        vocals: &vb,
    };
    let (a_out, _, clash, _) =
        plan::layer_vocals(&side_a, &side_b, a_start, b_cue, len, speed, LAYER_BARS, sr);
    // 1G (approved) had 1.2 s by the lyrics file; live lyrics can be timed a
    // little differently, so allow some room.
    if clash > 3.0 {
        return Err(format!(
            "both singers would sing over each other for {clash:.1} s"
        ));
    }
    let b_gain = 10f32
        .powf((an_a.loudness_db - an_b.loudness_db) / 20.0)
        .clamp(0.708, 1.334);
    let why = format!(
        "{:.0} → {:.0} BPM (new song at {:.3}×), {key_note}, old singer leaves at {:.0} % ({}), new song {:+.1} dB",
        ga.bpm(sr),
        gb.bpm(sr),
        speed,
        a_out * 100.0,
        if vocals.is_empty() {
            "no lyrics, by bar 3"
        } else {
            "between two lines"
        },
        20.0 * b_gain.log10()
    );
    Ok((
        LayerPlan {
            start: a_from + a_start as u64,
            len: len.round() as usize,
            beat: ga.period,
            b_down: b_from as f64 + b_cue,
            speed,
            a_bpm: ga.bpm(sr),
            b_bpm: gb.bpm(sr),
            b_gain,
            a_mids_out: a_out,
            bars: LAYER_BARS,
        },
        why,
    ))
}
