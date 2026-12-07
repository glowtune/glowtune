//! What Automix learns from a stretch of a song, from the sound alone:
//! no song data from any service, so it works the same for every app.
//!
//! ```text
//!  window (the old song's end, or the new song's start)
//!    ├─ beat grid: tempo + bar 1 (tempo.rs)
//!    ├─ key: chroma → major/minor profiles → Camelot ("8A")
//!    ├─ bars: loudness of every bar → phrases (4 bars vs the 4 before,
//!    │        ≥ 2 dB apart: a drop or chorus (+), a breakdown or outro (−))
//!    ├─ loudness (gated), where the sound starts and ends
//!    └─ how it ends: fades out, stops dead, or rings out
//! ```
//! Ideas from LastWave's Automix (its approach, not its code; GPL-3).

use crate::player::Frame;
use crate::tempo;

/// Beats to a bar (Automix assumes 4/4).
pub const BEATS_PER_BAR: usize = 4;
/// A phrase starts where the next 4 bars are this much louder or quieter
/// than the 4 before.
const PHRASE_DB: f32 = 2.0;
/// Below this the beat grid isn't trusted for a beatmix.
pub const GRID_CONFIDENCE: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// Frames per beat.
    pub period: f64,
    /// First downbeat (bar 1), frames into the window.
    pub downbeat: f64,
    /// 0..1, how clearly the beat repeats (tempo.rs's scale).
    pub confidence: f32,
}

impl Grid {
    pub fn bpm(&self, sr: u32) -> f32 {
        (60.0 * sr as f64 / self.period) as f32
    }
    pub fn bar(&self) -> f64 {
        self.period * BEATS_PER_BAR as f64
    }
    /// Start of bar `i` (may be negative = before the window).
    pub fn bar_at(&self, i: i64) -> f64 {
        self.downbeat + i as f64 * self.bar()
    }
}

/// A musical key as Camelot code: 1..=12 and A (minor) or B (major).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    pub number: u8,
    pub minor: bool,
    /// 0..1: how clearly this key beats the next best one.
    pub confidence: f32,
}

impl Key {
    pub fn camelot(&self) -> String {
        format!("{}{}", self.number, if self.minor { "A" } else { "B" })
    }

    /// 0 = same key, 1 = a neighbour on the Camelot wheel (mixes well),
    /// 2+ = they clash.
    pub fn distance(&self, other: &Key) -> u8 {
        let d = (self.number as i32 - other.number as i32).rem_euclid(12);
        let steps = d.min(12 - d) as u8;
        match (steps, self.minor == other.minor) {
            (0, true) => 0,
            (0, false) | (1, true) => 1,
            (s, true) => s,
            (s, false) => s + 1,
        }
    }
}

/// How a song's end sounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ending {
    /// Gets quieter over seconds; the fade starts at this frame.
    FadeOut { from: usize },
    /// Loud right up to the end.
    HardStop,
    /// A last hit that rings out (decays over a few seconds).
    Rings { from: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Phrase {
    /// Bar index (on the grid) where it starts.
    pub bar: i64,
    /// dB of the next 4 bars minus the 4 before: + = drop / chorus.
    pub change_db: f32,
}

#[derive(Debug, Clone)]
pub struct Analysis {
    pub grid: Option<Grid>,
    pub key: Option<Key>,
    /// Loudness of each bar (dB), bar 0 = the first downbeat.
    pub bar_db: Vec<f32>,
    /// Mean power of each beat (linear), beat 0 = the first downbeat.
    pub beat_power: Vec<f32>,
    pub phrases: Vec<Phrase>,
    /// Gated loudness of the whole window (dB, mean power).
    pub loudness_db: f32,
    /// First and last audible frame (+1).
    pub audible: (usize, usize),
    pub ending: Ending,
}

impl Analysis {
    pub fn usable_grid(&self) -> Option<Grid> {
        self.grid.filter(|g| g.confidence >= GRID_CONFIDENCE)
    }

    /// The phrase starting at bar `bar`, if any.
    pub fn phrase_at(&self, bar: i64) -> Option<Phrase> {
        self.phrases.iter().copied().find(|p| p.bar == bar)
    }

    /// The usual loudness of a bar (median, dB).
    pub fn typical_bar_db(&self) -> f32 {
        let mut v = self.bar_db.clone();
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(-120.0)
    }

    /// Where a quiet outro starts (bar index): from a drop of ≥ 6 dB, the bars
    /// to the end stay ≥ 5 dB under the usual level on average (none near it). A DJ leaves before
    /// it instead of playing seconds of near-silence.
    pub fn quiet_outro(&self) -> Option<i64> {
        let typical = self.typical_bar_db();
        self.phrases
            .iter()
            .filter(|p| p.change_db <= -6.0)
            .find(|p| {
                let from = p.bar as usize;
                let rest = self.bar_db.get(from..).unwrap_or(&[]);
                !rest.is_empty()
                    && rest.iter().sum::<f32>() / (rest.len() as f32) < typical - 5.0
                    && rest.iter().all(|d| *d < typical - 2.0)
            })
            .map(|p| p.bar)
    }
}

fn mean_square(x: &[Frame]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    x.iter()
        .map(|f| (f[0] * f[0] + f[1] * f[1]) * 0.5)
        .sum::<f32>()
        / x.len() as f32
}

fn db(power: f32) -> f32 {
    10.0 * (power + 1e-12).log10()
}

/// Studies `frames` (stereo, `sr` Hz).
pub fn analyze(frames: &[Frame], sr: u32) -> Analysis {
    let audible = audible(frames, sr);
    let grid = grid(frames, sr);
    let bar_db = grid.map_or_else(Vec::new, |g| bar_levels(frames, &g));
    let beat_power = grid.map_or_else(Vec::new, |g| beat_powers(frames, &g));
    let phrases = phrases(&bar_db);
    Analysis {
        grid,
        key: key(&frames[audible.0..audible.1], sr),
        bar_db,
        beat_power,
        phrases,
        loudness_db: loudness(frames, sr),
        audible,
        ending: ending(frames, sr, audible.1),
    }
}

/// Loudness: mean power of 400 ms blocks, ignoring blocks 20 dB below the
/// loudest part (pauses, a quiet intro).
pub fn loudness(frames: &[Frame], sr: u32) -> f32 {
    let block = (sr as usize * 2) / 5;
    let powers: Vec<f32> = frames.chunks(block).map(mean_square).collect();
    let top = powers.iter().copied().fold(0.0, f32::max);
    let gated: Vec<f32> = powers.into_iter().filter(|p| *p > top * 0.01).collect();
    if gated.is_empty() {
        return -120.0;
    }
    db(gated.iter().sum::<f32>() / gated.len() as f32)
}

/// Where sound starts and ends: blocks above −50 dB, or 35 dB under the peak.
fn audible(frames: &[Frame], sr: u32) -> (usize, usize) {
    let block = sr as usize / 50;
    let powers: Vec<f32> = frames.chunks(block).map(mean_square).collect();
    let top = powers.iter().copied().fold(0.0, f32::max);
    let floor = (top * 10f32.powf(-3.5)).max(1e-5);
    let first = powers.iter().position(|p| *p > floor).unwrap_or(0);
    let last = powers
        .iter()
        .rposition(|p| *p > floor)
        .map_or(powers.len(), |i| i + 1);
    (first * block, (last * block).min(frames.len()))
}

/// The beat grid: tempo.rs (the current engine's, which the approved
/// handover uses), over the whole window. A fine-tune on low-band onsets
/// was tried and dropped: kick detection on real songs (808s, dhol) was too
/// noisy to trust, and the two songs' hits already lined up within ±10 ms.
fn grid(frames: &[Frame], sr: u32) -> Option<Grid> {
    let t = tempo::estimate(frames, sr)?;
    let (down, _) = tempo::downbeat(frames, sr, &t)?;
    Some(Grid {
        period: t.period,
        downbeat: down,
        confidence: t.confidence,
    })
}

/// Onset envelope in 5 ms steps (rises of loudness), of the band under
/// `lowpass_hz` (`None` = the full band), mean removed. `at(i)` gives the
/// frame for output frame `i` (to read a song at another speed).
fn onset_envelope(
    n: usize,
    at: impl Fn(usize) -> Frame,
    lowpass_hz: Option<f32>,
    sr: u32,
) -> Vec<f32> {
    let k = lowpass_hz.map(|hz| 1.0 - (-std::f32::consts::TAU * hz / sr as f32).exp());
    let step = sr as usize / 200;
    let (mut l1, mut l2, mut acc) = (0.0f32, 0.0f32, 0.0f32);
    let mut env = Vec::with_capacity(n / step);
    for i in 0..n {
        let f = at(i);
        let m = (f[0] + f[1]) * 0.5;
        let v = match k {
            Some(k) => {
                l1 += k * (m - l1);
                l2 += k * (l1 - l2);
                l2
            }
            None => m,
        };
        acc += v * v;
        if (i + 1) % step == 0 {
            env.push((acc / step as f32 + 1e-9).ln());
            acc = 0.0;
        }
    }
    let mut d = vec![0.0; env.len()];
    for i in 1..env.len() {
        d[i] = (env[i] - env[i - 1]).max(0.0);
    }
    let mean = d.iter().sum::<f32>() / d.len().max(1) as f32;
    d.iter().map(|v| v - mean).collect()
}

/// Lines up the new song's hits with the old song's by ear, not by grid:
/// `a` plays from its frame 0, `b` from `b_from` at `speed`. Returns how far
/// to move `b_from` (frames of `b`, within ±`max_lag` frames of output) so
/// both songs' kicks and hits land together, and how clearly that won (0..1:
/// the best match over the second best one).
///
/// Why: each song's grid phase comes from its own onsets, and on busy songs
/// (dembow snares, dhol, 8th-note hats) it can sit 100–150 ms off its kicks.
/// Two such errors in opposite directions put the songs half a beat apart
/// (heard live as "early").
pub fn hit_lag(
    a: &[Frame],
    b: &[Frame],
    b_from: f64,
    speed: f64,
    max_lag: usize,
    sr: u32,
) -> Option<(f64, f32)> {
    let step = sr as usize / 200;
    let n = (12 * sr as usize).min(a.len());
    let fits = |n: usize| b_from + n as f64 * speed < b.len() as f64;
    let n = if fits(n) {
        n
    } else {
        ((b.len() as f64 - b_from) / speed).max(0.0) as usize - 1
    };
    if n < 4 * sr as usize || b_from < 0.0 {
        return None;
    }
    let read_b = |i: usize| b[(b_from + i as f64 * speed) as usize];
    let lags = (max_lag / step) as i64;
    let mut total = vec![0.0f32; (2 * lags + 1) as usize];
    for band in [Some(120.0), None] {
        let ea = onset_envelope(n, |i| a[i], band, sr);
        let eb = onset_envelope(n, read_b, band, sr);
        let corr: Vec<f32> = (-lags..=lags)
            .map(|lag| {
                let mut s = 0.0;
                for (i, x) in ea.iter().enumerate() {
                    let j = i as i64 + lag;
                    if j >= 0 && (j as usize) < eb.len() {
                        s += x * eb[j as usize];
                    }
                }
                s
            })
            .collect();
        let top = corr.iter().copied().fold(1e-9, f32::max);
        for (t, c) in total.iter_mut().zip(&corr) {
            *t += c / top;
        }
    }
    // Onsets are sharp, so the raw match swings wildly from one 5 ms step to
    // the next: judge each lag by its ±15 ms neighbourhood.
    let raw = total.clone();
    for (i, t) in total.iter_mut().enumerate() {
        let (mut s, mut w) = (0.0, 0.0);
        for d in -3i64..=3 {
            let j = i as i64 + d;
            if j >= 0 && (j as usize) < raw.len() {
                let k = 4.0 - d.abs() as f32;
                s += raw[j as usize] * k;
                w += k;
            }
        }
        *t = s / w;
    }
    let best = (0..total.len()).max_by(|x, y| total[*x].total_cmp(&total[*y]))?;
    // The best peak elsewhere (a local maximum 50 ms or more away).
    let second = (1..total.len() - 1)
        .filter(|&i| i.abs_diff(best) >= 10 && total[i] >= total[i - 1] && total[i] >= total[i + 1])
        .map(|i| total[i])
        .fold(0.0f32, f32::max);
    let lag = best as i64 - lags;
    // B's hit at output step i + lag goes with A's at i: a negative lag (B
    // early) starts B that much earlier in its own song, so its hits come later.
    let shift = lag as f64 * step as f64 * speed;
    Some((
        shift,
        ((total[best] - second) / total[best].max(1e-9)).clamp(0.0, 1.0),
    ))
}

/// The new song's cue moved so its hits land on the old song's (see
/// `hit_lag`), searching up to 0.6 of a beat (`period`, output frames).
/// Kept only when it is clear *and* stable: looked at again from the moved
/// cue, the match must say "here" (within a tenth of a beat). Songs full of
/// 8th notes match nearly as well half a beat off, and then the answer
/// keeps jumping: the grids' guess stays. Returns the cue and the move.
pub fn line_up_hits(
    a: &[Frame],
    b: &[Frame],
    cue: f64,
    speed: f64,
    period: f64,
    sr: u32,
) -> (f64, Option<(f64, f32)>) {
    let max_lag = (period * 0.6) as usize;
    let Some((shift, clarity)) = hit_lag(a, b, cue, speed, max_lag, sr) else {
        return (cue, None);
    };
    let moved = cue + shift;
    let stable = moved >= 0.0
        && clarity >= 0.05
        && hit_lag(a, b, moved, speed, max_lag, sr)
            .is_some_and(|(again, _)| again.abs() < period * speed * 0.1);
    if stable {
        (moved, Some((shift, clarity)))
    } else {
        (cue, Some((0.0, clarity)))
    }
}

/// Mean power of every beat from the first downbeat on.
pub fn beat_powers(frames: &[Frame], g: &Grid) -> Vec<f32> {
    let mut out = Vec::new();
    let mut k = 0.0;
    loop {
        let s = g.downbeat + k * g.period;
        let e = s + g.period;
        if e as usize > frames.len() {
            return out;
        }
        out.push(mean_square(&frames[s as usize..e as usize]));
        k += 1.0;
    }
}

fn bar_levels(frames: &[Frame], g: &Grid) -> Vec<f32> {
    let mut out = Vec::new();
    let mut i = 0i64;
    loop {
        let s = g.bar_at(i);
        let e = g.bar_at(i + 1);
        if e as usize > frames.len() {
            return out;
        }
        out.push(db(mean_square(&frames[s as usize..e as usize])));
        i += 1;
    }
}

/// Phrase starts: bars where the 4 bars from here differ from the 4 before
/// by ≥ 2 dB (the strongest bar of a run of such bars).
fn phrases(bar_db: &[f32]) -> Vec<Phrase> {
    let n = bar_db.len();
    let change = |i: usize| -> Option<f32> {
        if i < 4 || i + 4 > n {
            return None;
        }
        let mean = |r: &[f32]| r.iter().sum::<f32>() / r.len() as f32;
        Some(mean(&bar_db[i..i + 4]) - mean(&bar_db[i - 4..i]))
    };
    let mut out: Vec<Phrase> = Vec::new();
    for i in 4..n.saturating_sub(3) {
        let Some(c) = change(i) else { continue };
        if c.abs() < PHRASE_DB {
            continue;
        }
        let peak = [i.wrapping_sub(1), i + 1]
            .into_iter()
            .filter_map(change)
            .all(|o| o.abs() <= c.abs() || o.signum() != c.signum());
        if peak {
            out.push(Phrase {
                bar: i as i64,
                change_db: c,
            });
        }
    }
    out
}

const MAJOR: [f32; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR: [f32; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];
/// Camelot number of the major key on each pitch class (C = 0).
const CAMELOT_MAJOR: [u8; 12] = [8, 3, 10, 5, 12, 7, 2, 9, 4, 11, 6, 1];

/// The key, from a chromagram (8192-point FFT, 65 Hz – 2 kHz) matched
/// against the Krumhansl–Kessler major and minor profiles.
pub fn key(frames: &[Frame], sr: u32) -> Option<Key> {
    const N: usize = 8192;
    if frames.len() < N * 4 {
        return None;
    }
    let mut planner = realfft::RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(N);
    let mut input = fft.make_input_vec();
    let mut spectrum = fft.make_output_vec();
    let mut scratch = fft.make_scratch_vec();
    let hz = sr as f32 / N as f32;
    let lo = (65.0 / hz) as usize;
    let hi = ((2100.0 / hz) as usize).min(N / 2);
    let class: Vec<usize> = (0..=hi)
        .map(|b| {
            let f = (b.max(1)) as f32 * hz;
            let midi = 69.0 + 12.0 * (f / 440.0).log2();
            (midi.round() as i32).rem_euclid(12) as usize
        })
        .collect();
    let mut chroma = [0.0f32; 12];
    for start in (0..frames.len() - N).step_by(N / 2) {
        for (i, x) in input.iter_mut().enumerate() {
            let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos();
            let f = frames[start + i];
            *x = (f[0] + f[1]) * 0.5 * w;
        }
        fft.process_with_scratch(&mut input, &mut spectrum, &mut scratch)
            .ok()?;
        let mut frame = [0.0f32; 12];
        for b in lo..hi {
            frame[class[b]] += spectrum[b].norm().sqrt();
        }
        let total: f32 = frame.iter().sum();
        if total > 1e-3 {
            for (c, v) in chroma.iter_mut().zip(frame) {
                *c += v / total;
            }
        }
    }
    let corr = |profile: &[f32; 12], tonic: usize| -> f32 {
        let p: Vec<f32> = (0..12).map(|i| profile[(i + 12 - tonic) % 12]).collect();
        let mp = p.iter().sum::<f32>() / 12.0;
        let mc = chroma.iter().sum::<f32>() / 12.0;
        let (mut num, mut dp, mut dc) = (0.0, 0.0, 0.0);
        for i in 0..12 {
            num += (p[i] - mp) * (chroma[i] - mc);
            dp += (p[i] - mp).powi(2);
            dc += (chroma[i] - mc).powi(2);
        }
        num / (dp * dc).sqrt().max(1e-9)
    };
    let mut scores: Vec<(f32, usize, bool)> = (0..12)
        .flat_map(|t| [(corr(&MAJOR, t), t, false), (corr(&MINOR, t), t, true)])
        .collect();
    scores.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (best, tonic, minor) = scores[0];
    // The relative major/minor shares every note: don't count it as rival.
    let rival = scores[1..]
        .iter()
        .find(|s| {
            let relative = if minor {
                (tonic + 3) % 12
            } else {
                (tonic + 9) % 12
            };
            !(s.1 == relative && s.2 != minor)
        })
        .map_or(0.0, |s| s.0);
    let number = if minor {
        CAMELOT_MAJOR[(tonic + 3) % 12]
    } else {
        CAMELOT_MAJOR[tonic]
    };
    Some(Key {
        number,
        minor,
        confidence: ((best - rival) * 4.0).clamp(0.0, 1.0) * best.clamp(0.0, 1.0),
    })
}

/// How the window's sound ends (look at its last 12 s).
fn ending(frames: &[Frame], sr: u32, end: usize) -> Ending {
    let block = sr as usize / 10;
    let from = end.saturating_sub(12 * sr as usize);
    let levels: Vec<f32> = frames[from..end]
        .chunks(block)
        .map(|b| db(mean_square(b)))
        .collect();
    if levels.len() < 20 {
        return Ending::HardStop;
    }
    let n = levels.len();
    let loud = levels[..n - 10].iter().copied().fold(f32::MIN, f32::max);
    // Last block still within 6 dB of the loud part: it stops dead.
    if levels[n - 2] > loud - 6.0 {
        return Ending::HardStop;
    }
    // Walk back from the end while it keeps getting louder.
    let mut start = n - 1;
    while start > 0 && levels[start - 1] >= levels[start] - 1.5 {
        start -= 1;
    }
    let secs = (n - start) as f32 / 10.0;
    let at = from + start * block;
    if secs >= 4.0 {
        Ending::FadeOut { from: at }
    } else {
        Ending::Rings { from: at }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camelot_neighbours_mix_and_far_keys_clash() {
        let k = |number, minor| Key {
            number,
            minor,
            confidence: 1.0,
        };
        assert_eq!(k(8, true).distance(&k(8, true)), 0);
        assert_eq!(k(8, true).distance(&k(9, true)), 1);
        assert_eq!(k(12, true).distance(&k(1, true)), 1);
        assert_eq!(k(8, true).distance(&k(8, false)), 1);
        assert!(k(8, true).distance(&k(3, true)) >= 2);
        assert_eq!(k(5, false).camelot(), "5B");
    }

    #[test]
    fn a_c_major_chord_reads_as_8b_and_a_minor_as_8a() {
        let sr = 48000;
        let tone = |notes: &[f32]| -> Vec<Frame> {
            (0..sr as usize * 3)
                .map(|i| {
                    let t = i as f32 / sr as f32;
                    let v: f32 = notes
                        .iter()
                        .map(|f| (std::f32::consts::TAU * f * t).sin())
                        .sum::<f32>()
                        * 0.1;
                    [v, v]
                })
                .collect()
        };
        // C E G with a low C, and A C E with a low A.
        let c = key(&tone(&[130.8, 261.6, 329.6, 392.0, 523.3]), sr).unwrap();
        assert_eq!(c.camelot(), "8B");
        let a = key(&tone(&[110.0, 220.0, 261.6, 329.6, 440.0]), sr).unwrap();
        assert_eq!(a.camelot(), "8A");
    }

    #[test]
    fn hits_line_up_by_ear_even_with_off_beat_hats() {
        let sr = 48000u32;
        // Kicks on the beat (120 BPM) and a bright hat on every off-beat.
        let song = |first: f32| -> Vec<Frame> {
            let mut x = crate::tempo::tests::kicks(120.0, 16.0, first);
            let mut at = first + 0.25;
            while ((at + 0.01) * sr as f32) < x.len() as f32 {
                let s = (at * sr as f32) as usize;
                for i in 0..480 {
                    let v = if i % 2 == 0 { 0.3 } else { -0.3 } * (-(i as f32) / 100.0).exp();
                    x[s + i][0] += v;
                    x[s + i][1] += v;
                }
                at += 0.5;
            }
            x
        };
        let a = song(0.5);
        // The new song's hits come 180 ms after the old song's.
        let b = song(0.68);
        let (shift, clarity) = hit_lag(&a, &b, 0.0, 1.0, 14_400, sr).unwrap();
        assert!(
            (shift - 0.18 * sr as f64).abs() < 480.0,
            "moved by {shift} frames, clarity {clarity}"
        );
        assert!(clarity > 0.05);
    }

    #[test]
    fn a_steady_click_track_gets_a_locked_grid_and_bars() {
        let sr = 48000u32;
        let period = sr as f64 * 60.0 / 123.0;
        let len = sr as usize * 30;
        let mut x = vec![[0.0f32; 2]; len];
        let mut beat = 0;
        let mut at = 0.25 * sr as f64;
        while (at as usize) < len {
            let s = at as usize;
            // Kick every beat, a louder one on bar 1.
            let gain = if beat % 4 == 0 { 1.0 } else { 0.5 };
            for i in 0..2400.min(len - s) {
                let env = (-(i as f32) / 600.0).exp();
                let v = gain * env * (std::f32::consts::TAU * 60.0 * i as f32 / sr as f32).sin();
                x[s + i] = [v, v];
            }
            beat += 1;
            at += period;
        }
        let a = analyze(&x, sr);
        let g = a.grid.expect("grid");
        assert!((g.bpm(sr) - 123.0).abs() < 0.2, "{}", g.bpm(sr));
        assert!(!a.bar_db.is_empty());
    }
}
