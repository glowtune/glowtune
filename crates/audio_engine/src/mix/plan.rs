//! Picks the transition: which move, where it starts in the old song, where
//! the new song comes in, how long it lasts.
//!
//! ```text
//!  both beat grids trusted, tempos close enough?
//!   ├─ yes: beatmix. Try 16 / 8 / 4 bars (keys that clash get the short
//!   │       ones), every start bar near the old song's end and every cue in
//!   │       the new song's first 8 bars; score each (table below); best wins
//!   └─ no, or every beatmix has singers talking over each other:
//!          echo-out (old song has a beat) or a fade shaped by its ending
//!
//!  score (in "dB of phrase change", LastWave's units)
//!    + up to 8   the mix starts where the old song's section changes
//!    + up to 8   the new song's drop / chorus lands as the mix ends
//!    − 1.5       each bar of the old song's outro cut off
//!    − 0.75      each bar of the new song's intro skipped
//!    − 2         each step shorter than the length the keys allow
//!    − 4 / s     both singing at once (from the synced lyrics)
//!    − 6         the old singer cut off mid-line
//!    − 3 / 10 %  of tempo stretch beyond 6 %
//! ```
//! "A confidently wrong beatmix sounds worse than a clean fade": when in
//! doubt it fades. Ideas from LastWave's TransitionPlanner (not its code).

use super::analysis::{Analysis, Ending, Grid};

/// The move a transition uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Beats locked; the new song enters on its mids, bass swapped on a
    /// downbeat, the old song's mids leave between lines.
    Beatmix,
    /// The old song's last beat echoes out while the new one comes in.
    EchoOut,
    /// The old song lifts off (high-pass rising, echoes building), and the
    /// new one drops in at full on the bar.
    Rise,
    /// A fade that follows how the old song ends.
    Fade,
    /// Both songs together for the whole blend, like a DJ mix: the new song
    /// is in at full within a bar or two, the
    /// old one keeps its highs and half its mids over it, then leaves.
    Layer,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Beatmix => "beatmix",
            Kind::EchoOut => "echo-out",
            Kind::Rise => "rise",
            Kind::Fade => "fade",
            Kind::Layer => "layered blend",
        }
    }
}

/// What the listener picked in Settings ("Auto" lets the planner choose).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Auto,
    Fade,
    Rise,
    Echo,
    /// Both songs together (DJ-style), when they fit.
    Layer,
}

/// One song's side of a transition: a window of its sound, studied, and
/// the times its singer sings (frames into the window, from synced lyrics).
pub struct Side<'a> {
    pub analysis: &'a Analysis,
    pub frames: usize,
    pub vocals: &'a [(f64, f64)],
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// The longest blend the delay allows (seconds).
    pub max_secs: f32,
    /// Largest tempo change for a beatmix. LastWave allows 6 %; the current
    /// engine 33 %, which makes a voice sound dragged or rushed. 10 %.
    pub max_ratio: f64,
    /// Only try this many bars (demos), instead of 16, 8 and 4.
    pub only_bars: Option<usize>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_secs: 45.0,
            max_ratio: 1.10,
            only_bars: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub kind: Kind,
    /// Old song: where the blend starts (frames into its window).
    pub a_start: f64,
    /// Blend length (output frames).
    pub len: usize,
    /// New song: where it comes in (frames into its window).
    pub b_cue: f64,
    /// New-song frames per output frame (its beats onto the old ones).
    pub speed: f64,
    /// One beat of the old song (frames), 0 without a beat.
    pub beat: f64,
    pub bars: usize,
    /// Blend progress (0..1) where the bass swaps, on a downbeat.
    pub swap: f64,
    /// Where the old song's mids (its singer) start to leave.
    pub a_mids_out: f64,
    /// Where the new song's mids start to come in.
    pub b_mids_in: f64,
    /// Gain on the new song so both sound equally loud (−3 .. +2.5 dB).
    pub b_gain: f32,
    pub score: f32,
    /// Why it chose this (for the log and the mix view).
    pub notes: Vec<String>,
}

/// Seconds of a plan, for messages.
fn secs(frames: f64, sr: u32) -> f64 {
    frames / sr as f64
}

/// Seconds where `a` sings in [a0, a1) while `b` sings in [b0, b1) of the
/// same output time, given each side's (start, length) in its own frames.
fn overlap(vocals: &[(f64, f64)], from: f64, to: f64) -> Vec<(f64, f64)> {
    vocals
        .iter()
        .filter_map(|&(s, e)| {
            let (s, e) = (s.max(from), e.min(to));
            (e > s).then_some((s, e))
        })
        .collect()
}

fn singing_at(vocals: &[(f64, f64)], t: f64) -> bool {
    vocals.iter().any(|&(s, e)| t >= s && t < e)
}

/// Loudness match for the new song.
fn trim(a: &Analysis, b: &Analysis) -> f32 {
    10f32
        .powf((a.loudness_db - b.loudness_db) / 20.0)
        .clamp(0.708, 1.334)
}

/// The new song's beats onto the old one's: 0.5×, 1× or 2× its tempo,
/// whichever is closest.
fn speed_for(a: &Grid, b: &Grid) -> f64 {
    [0.5, 1.0, 2.0]
        .into_iter()
        .map(|k| b.period * k / a.period)
        .min_by(|x, y| x.ln().abs().total_cmp(&y.ln().abs()))
        .unwrap_or(1.0)
}

pub fn plan(a: &Side, b: &Side, style: Style, limits: Limits, sr: u32) -> Plan {
    let b_gain = trim(a.analysis, b.analysis);
    let beatmix = match style {
        Style::Auto => beatmix(a, b, limits, sr, b_gain, false),
        Style::Layer => beatmix(a, b, limits, sr, b_gain, true),
        _ => Err("another style was picked".to_string()),
    };
    match (style, beatmix) {
        (Style::Auto | Style::Layer, Ok(p)) => p,
        (Style::Rise, _) => rise(a, b, sr, b_gain).unwrap_or_else(|why| {
            let mut p = fade(a, b, sr, b_gain);
            p.notes.insert(0, format!("no rise: {why}"));
            p
        }),
        (Style::Fade, _) => fade(a, b, sr, b_gain),
        (style, why) => {
            let why = why.err().unwrap_or_default();
            let echo = echo(a, b, sr, b_gain);
            let mut p = match (style, echo) {
                (Style::Echo | Style::Auto | Style::Layer, Some(p)) => p,
                _ => fade(a, b, sr, b_gain),
            };
            if matches!(style, Style::Auto | Style::Layer) {
                p.notes.insert(0, format!("no beatmix: {why}"));
            }
            p
        }
    }
}

fn beatmix(
    a: &Side,
    b: &Side,
    limits: Limits,
    sr: u32,
    b_gain: f32,
    layered: bool,
) -> Result<Plan, String> {
    let ga = a
        .analysis
        .usable_grid()
        .ok_or("the old song has no clear beat at its end")?;
    let gb = b
        .analysis
        .usable_grid()
        .ok_or("the new song has no clear beat at its start")?;
    let speed = speed_for(&ga, &gb);
    if speed.max(1.0 / speed) > limits.max_ratio {
        return Err(format!(
            "the tempos are too far apart ({:.0} and {:.0} BPM)",
            ga.bpm(sr),
            gb.bpm(sr)
        ));
    }
    let keys = match (a.analysis.key, b.analysis.key) {
        (Some(x), Some(y)) if x.confidence > 0.15 && y.confidence > 0.15 => {
            Some((x.distance(&y), x.camelot(), y.camelot()))
        }
        _ => None,
    };
    // How long the keys let it be: same or neighbouring keys can blend for
    // 16 bars; clashing keys get the short mix.
    // Layered: both songs at full for most of it, so 8 bars at most
    // (16 felt long and crowded), and it needs keys that get along.
    let preferred = match keys {
        Some((d, ..)) if d >= 2 => 4,
        _ if layered => 8,
        _ => 16,
    };
    if layered && preferred < 8 {
        return Err("the keys clash: two songs on top of each other would sound off".into());
    }
    let a_end_full = a.analysis.audible.1 as f64;
    let a_end = match a.analysis.quiet_outro() {
        Some(o) => ga.bar_at(o + 4).min(a_end_full),
        None => a_end_full,
    };
    let stretch_pen = ((speed.ln().abs() - 0.06f64.ln_1p()).max(0.0) / 0.1 * 3.0) as f32;
    let b_start = b.analysis.audible.0 as f64;
    let bar_a = ga.bar();
    let first_b_bar = ((b_start - gb.downbeat) / gb.bar()).ceil() as i64;
    let mut best: Option<Plan> = None;
    let mut rejected_vocals = None;
    for bars in [16usize, 8, 4] {
        if limits.only_bars.is_some_and(|n| n != bars) {
            continue;
        }
        let len = bars as f64 * bar_a;
        if secs(len, sr) > limits.max_secs as f64 + 0.01 {
            continue;
        }
        let short_pen = 2.0
            * [16, 8, 4]
                .iter()
                .filter(|&&n| n > bars && n <= preferred)
                .count() as f32;
        let over_pen = if bars > preferred { 6.0 } else { 0.0 };
        // Old song: the last 12 bars the blend can start on.
        let last = ((a_end - len - ga.downbeat) / bar_a).floor() as i64;
        for i in (last - 12..=last).rev() {
            let a_start = ga.bar_at(i);
            if a_start < a.analysis.audible.0 as f64 {
                break;
            }
            let outro_bars = ((a_end - (a_start + len)) / bar_a).max(0.0) as f32;
            let start_bonus = a
                .analysis
                .phrase_at(i)
                .map_or(0.0, |p| p.change_db.abs().min(8.0));
            for skip in 0..=8i64 {
                let j = first_b_bar + skip;
                let b_cue = gb.bar_at(j);
                let b_end = b_cue + len * speed;
                if b_cue < 0.0 || b_end > b.frames as f64 {
                    continue;
                }
                // Which of B's bars is playing when the blend ends.
                let b_bar_at_end = j + (len * speed / gb.bar()).round() as i64;
                let drop_bonus = b
                    .analysis
                    .phrase_at(b_bar_at_end)
                    .filter(|p| p.change_db > 0.0)
                    .map_or(0.0, |p| (p.change_db * 2.0).min(8.0));
                let (a_out, b_in, clash, cut_line) = if layered {
                    layer_vocals(a, b, a_start, b_cue, len, speed, bars, sr)
                } else {
                    vocal_plan(a, b, a_start, b_cue, len, speed, bars, ga.period, sr)
                };
                if clash > 1.5 {
                    rejected_vocals = Some(clash);
                    continue;
                }
                let dip = energy_dip(
                    a.analysis, b.analysis, &gb, i, j, bars, len, speed, a_out, b_in,
                );
                let score = start_bonus + drop_bonus
                    - dip
                    - 1.5 * outro_bars
                    - 0.75 * skip as f32
                    - short_pen
                    - over_pen
                    - 4.0 * clash as f32
                    - if cut_line { 6.0 } else { 0.0 }
                    - stretch_pen;
                if best.as_ref().is_some_and(|p| p.score >= score) {
                    continue;
                }
                let mut notes = vec![format!(
                    "{bars} bars ({:.1} s), {:.1} into {:.1} BPM (new song at {:.3}×)",
                    secs(len, sr),
                    ga.bpm(sr),
                    gb.bpm(sr),
                    speed
                )];
                match &keys {
                    Some((d, ka, kb)) => notes.push(format!(
                        "keys {ka} → {kb}: {}",
                        match d {
                            0 => "same key",
                            1 => "neighbours, mix well",
                            _ => "clash, short mix",
                        }
                    )),
                    None => notes.push("key unclear".into()),
                }
                if start_bonus > 0.0 {
                    notes.push(format!("starts on a section change (+{start_bonus:.1})"));
                }
                if drop_bonus > 0.0 {
                    notes.push(format!(
                        "new song's drop lands as it ends (+{drop_bonus:.1})"
                    ));
                }
                if outro_bars > 0.5 {
                    notes.push(format!("cuts {outro_bars:.0} bars of outro"));
                }
                if skip > 0 {
                    notes.push(format!("skips {skip} intro bars"));
                }
                if clash > 0.05 {
                    notes.push(format!("{clash:.1} s of both singing"));
                }
                if dip > 0.5 {
                    notes.push(format!("gets quieter in the middle (−{dip:.1})"));
                }
                best = Some(Plan {
                    kind: if layered { Kind::Layer } else { Kind::Beatmix },
                    a_start,
                    len: len.round() as usize,
                    b_cue,
                    speed,
                    beat: ga.period,
                    bars,
                    swap: if layered {
                        1.0 / bars as f64
                    } else {
                        (bars / 2) as f64 / bars as f64
                    },
                    a_mids_out: a_out,
                    b_mids_in: b_in,
                    b_gain,
                    score,
                    notes,
                });
            }
        }
    }
    best.ok_or_else(|| match rejected_vocals {
        Some(c) => format!("every beatmix had both singers at once ({c:.1} s)"),
        None => "no blend fits before the old song ends".into(),
    })
}

/// Where the old singer leaves and the new one may come in, and what's left
/// of both singing at once. Times are blend progress (0..1).
#[allow(clippy::too_many_arguments)]
fn vocal_plan(
    a: &Side,
    b: &Side,
    a_start: f64,
    b_cue: f64,
    len: f64,
    speed: f64,
    bars: usize,
    beat: f64,
    sr: u32,
) -> (f64, f64, f64, bool) {
    let beats = bars * 4;
    let a_at = |u: f64| a_start + u * len;
    let b_at = |u: f64| b_cue + u * len * speed;
    // The old mids leave on a beat in 45..85 % where no line is being sung;
    // without lyrics, at 60 %.
    let a_out = if a.vocals.is_empty() {
        0.6
    } else {
        (beats * 45 / 100..=beats * 85 / 100)
            .map(|k| k as f64 / beats as f64)
            .find(|&u| !singing_at(a.vocals, a_at(u)))
            .unwrap_or(0.85)
    };
    let cut_line = !a.vocals.is_empty() && singing_at(a.vocals, a_at(a_out));
    // The old singer is heard until its mids are mostly gone (+ 25 %).
    let a_heard_until = (a_out + 0.25).min(1.0);
    // The new mids come in at 0 (entering on its mids, like a DJ), unless
    // its singer would start over the old one: then from where it's free.
    let b_sings_before = |u: f64| {
        overlap(b.vocals, b_at(0.0), b_at(u))
            .iter()
            .map(|(s, e)| e - s)
            .sum::<f64>()
            > 0.0
    };
    let b_in = if b.vocals.is_empty() || !b_sings_before(a_heard_until) {
        0.0
    } else {
        // Hold the new mids back until the old singer is gone, but bring
        // them in by the bass swap at the latest... unless that clashes too.
        (a_out - beat / len).max(0.0)
    };
    // What's still sung over each other: old voice heard [0, a_heard_until),
    // new voice heard from b_in + 15 %.
    let from = (b_in + 0.15).min(1.0);
    let mut clash = 0.0;
    let steps = 200;
    for k in 0..steps {
        let u = (k as f64 + 0.5) / steps as f64;
        if u >= from
            && u < a_heard_until
            && singing_at(a.vocals, a_at(u))
            && singing_at(b.vocals, b_at(u))
        {
            clash += len / steps as f64;
        }
    }
    (a_out, b_in, clash / sr as f64, cut_line)
}

/// The old song's last beat echoes out (needs its beat).
fn echo(a: &Side, b: &Side, sr: u32, b_gain: f32) -> Option<Plan> {
    let ga = a.analysis.usable_grid()?;
    // About two bars, 4..8 s.
    let len = (2.0 * ga.bar()).clamp(4.0 * sr as f64, 8.0 * sr as f64);
    let a_end = a.analysis.audible.1 as f64;
    // Cut on the last bar line from which the echo still fits, after the
    // singer finishes a line.
    let mut i = ((a_end - len * 0.4 - ga.downbeat) / ga.bar()).floor() as i64;
    if let Some(o) = a.analysis.quiet_outro() {
        i = i.min(o);
    }
    while i > 0 && singing_at(a.vocals, ga.bar_at(i)) {
        i -= 1;
    }
    let cut = ga.bar_at(i);
    let a_start = cut - len * 0.4;
    if a_start < 0.0 {
        return None;
    }
    let cue = short_cue(b, len * 0.6);
    Some(Plan {
        kind: Kind::EchoOut,
        a_start,
        len: len as usize,
        b_cue: cue.0,
        speed: 1.0,
        beat: ga.period,
        bars: 0,
        swap: 0.4,
        a_mids_out: 0.4,
        b_mids_in: 0.0,
        b_gain,
        score: 0.0,
        notes: [format!(
            "echo-out on a bar line, {:.0} BPM, {:.1} s",
            ga.bpm(sr),
            secs(len, sr)
        )]
        .into_iter()
        .chain(cue.1)
        .collect(),
    })
}

/// The old song lifts off over its last 4 bars; the new one drops in at
/// full on the bar, at its drop when one is in reach.
fn rise(a: &Side, b: &Side, sr: u32, b_gain: f32) -> Result<Plan, String> {
    let ga = a
        .analysis
        .usable_grid()
        .ok_or("the old song has no clear beat at its end")?;
    let bars = if ga.bpm(sr) < 100.0 { 2 } else { 4 };
    let mut notes_outro = false;
    let len = bars as f64 * ga.bar();
    let a_end = a.analysis.audible.1 as f64;
    // The drop point: the last bar line with a whole rise before it, moved
    // back past a line still being sung.
    let mut i = ((a_end - ga.downbeat) / ga.bar()).floor() as i64;
    if let Some(o) = a.analysis.quiet_outro() {
        i = i.min(o);
        notes_outro = true;
    }
    while i > bars as i64 && singing_at(a.vocals, ga.bar_at(i) - ga.period) {
        i -= 1;
    }
    let drop_at = ga.bar_at(i);
    let a_start = drop_at - len;
    if a_start < 0.0 {
        return Err("too little of the old song left".into());
    }
    // The new song comes in on its first downbeat, or on its drop if one
    // is within its first 16 bars.
    let mut notes = vec![format!("rise over {bars} bars ({:.1} s)", secs(len, sr))];
    if notes_outro {
        notes.push("drops in where the old song's quiet outro starts".into());
    }
    let b_cue = match b.analysis.usable_grid() {
        Some(gb) => {
            let first = ((b.analysis.audible.0 as f64 - gb.downbeat) / gb.bar()).ceil() as i64;
            let drop = b
                .analysis
                .phrases
                .iter()
                .filter(|p| p.change_db > 3.0 && p.bar >= first && p.bar <= first + 16)
                .max_by(|x, y| x.change_db.total_cmp(&y.change_db));
            match drop {
                Some(p) => {
                    notes.push(format!(
                        "new song comes in at its drop (bar {}, +{:.1} dB)",
                        p.bar - first,
                        p.change_db
                    ));
                    gb.bar_at(p.bar)
                }
                None => gb.bar_at(first),
            }
        }
        None => b.analysis.audible.0 as f64,
    };
    Ok(Plan {
        kind: Kind::Rise,
        a_start,
        len: len as usize,
        b_cue,
        speed: 1.0,
        beat: ga.period,
        bars,
        swap: 1.0,
        a_mids_out: 1.0,
        b_mids_in: 1.0,
        b_gain,
        score: 0.0,
        notes,
    })
}

/// A fade shaped by how the old song ends, waiting for its singer.
fn fade(a: &Side, b: &Side, sr: u32, b_gain: f32) -> Plan {
    let s = sr as f64;
    let a_end = a.analysis.audible.1 as f64;
    let (mut start, mut len, why) = match a.analysis.ending {
        Ending::FadeOut { from } => {
            let l = (a_end - from as f64).clamp(6.0 * s, 12.0 * s);
            (a_end - l, l, "follows the old song's own fade")
        }
        Ending::Rings { from } => {
            let l = (a_end - from as f64).max(8.0 * s);
            (a_end - l, l, "ends with the old song's last ringing note")
        }
        Ending::HardStop => (
            a_end - 8.0 * s,
            8.0 * s,
            "the old song stops dead: 8 s fade",
        ),
    };
    if let (Some(o), Some(g)) = (a.analysis.quiet_outro(), a.analysis.grid) {
        let at = g.bar_at(o);
        if at < start {
            (start, len) = ((at - 4.0 * s).max(0.0), 8.0 * s);
        }
    }
    // Wait for the singer: start once the line being sung ends (≥ 3 s left).
    if let Some(&(_, e)) = a.vocals.iter().find(|&&(s0, e)| start >= s0 && start < e)
        && a_end - e >= 3.0 * s
    {
        len -= e - start;
        start = e;
    }
    let cue = short_cue(b, len * 0.5);
    Plan {
        kind: Kind::Fade,
        a_start: start.max(0.0),
        len: len.max(s) as usize,
        b_cue: cue.0,
        speed: 1.0,
        beat: 0.0,
        bars: 0,
        swap: 0.6,
        a_mids_out: 0.0,
        b_mids_in: 0.0,
        b_gain,
        score: 0.0,
        notes: [format!(
            "fade over {:.1} s: {}",
            len / s,
            if a.analysis.quiet_outro().is_some() && start < a_end - 9.0 * s {
                "leaves as the old song's quiet outro starts"
            } else {
                why
            }
        )]
        .into_iter()
        .chain(cue.1)
        .collect(),
    }
}

/// How much quieter than either song the blend gets, bar by bar (0 = never
/// more than 4 dB under). Two songs that both go quiet in the middle of a
/// blend sound like a hole; a DJ times it so one of them carries it.
#[allow(clippy::too_many_arguments)]
fn energy_dip(
    a: &Analysis,
    b: &Analysis,
    gb: &Grid,
    a_bar: i64,
    b_bar: i64,
    bars: usize,
    len: f64,
    speed: f64,
    a_out: f64,
    b_in: f64,
) -> f32 {
    let ramp = |u: f64, s: f64, e: f64| ((u - s) / (e - s).max(1e-9)).clamp(0.0, 1.0) as f32;
    let reference = a.typical_bar_db().max(b.typical_bar_db()) - 4.0;
    let mut dip = 0.0;
    for k in 0..bars {
        let u = (k as f64 + 0.5) / bars as f64;
        let ad = a
            .bar_db
            .get((a_bar + k as i64).max(0) as usize)
            .copied()
            .unwrap_or(-60.0);
        let jb = b_bar + (u * len * speed / gb.bar()).floor() as i64;
        let bd = b.bar_db.get(jb.max(0) as usize).copied().unwrap_or(-60.0);
        // Rough gains of each song as a whole, as the blend plays them.
        let ga = (1.0 - ramp(u, 0.5, 0.56)).max(1.0 - ramp(u, a_out, (a_out + 0.25).min(1.0)));
        let gbv = ramp(u, 0.5, 0.56)
            .max(0.8 * ramp(u, b_in, (b_in + 0.3).min(1.0)))
            .max(0.4 * ramp(u, 0.0, 0.25));
        let p = ga * ga * 10f32.powf(ad / 10.0) + gbv * gbv * 10f32.powf(bd / 10.0);
        let level = 10.0 * (p + 1e-12).log10();
        dip += 0.5 * (reference - level).max(0.0);
    }
    dip.min(12.0)
}

/// Where the new song comes in for a short move (echo-out, fade): its
/// start, unless it opens with a quiet intro before a drop (≥ 6 dB, in its
/// first 16 bars): then so that the drop lands `lead` frames after the
/// move starts, instead of seconds of quiet after the old song has gone.
fn short_cue(b: &Side, lead: f64) -> (f64, Option<String>) {
    let start = b.analysis.audible.0 as f64;
    let Some(g) = b.analysis.usable_grid() else {
        return (start, None);
    };
    let first = ((start - g.downbeat) / g.bar()).ceil().max(0.0) as i64;
    let typical = b.analysis.typical_bar_db();
    let Some(drop) = b
        .analysis
        .phrases
        .iter()
        .find(|p| p.change_db >= 6.0 && p.bar > first && p.bar <= first + 16)
    else {
        return (start, None);
    };
    let intro = &b.analysis.bar_db[first as usize..drop.bar as usize];
    let mean = intro.iter().sum::<f32>() / intro.len().max(1) as f32;
    let quiet = mean < typical - 6.0;
    if !quiet {
        return (start, None);
    }
    // On a bar line, so the drop still falls on the bar.
    let bars_before = (lead / g.bar()).round().max(1.0) as i64;
    let cue = g.bar_at((drop.bar - bars_before).max(first));
    (
        cue,
        Some(format!(
            "skips the new song's quiet intro: its drop (+{:.1} dB) lands right after the old song leaves",
            drop.change_db
        )),
    )
}

/// When the old singer leaves a layered blend: on the first beat from bar 2
/// on where no line is being sung (the new song is in at full by then), by
/// ¾ of the blend at the latest. Without lyrics: on bar 3.
pub fn layer_vocal_out(a: &Side, a_start: f64, len: f64, bars: usize) -> (f64, bool) {
    let bar = 1.0 / bars as f64;
    let beats = bars * 4;
    if a.vocals.is_empty() {
        return ((3.0 * bar).min(0.75), false);
    }
    let at = |u: f64| a_start + u * len;
    let found = (8..=beats * 3 / 4)
        .map(|k| k as f64 / beats as f64)
        .find(|&u| !singing_at(a.vocals, at(u)));
    match found {
        Some(u) => (u, false),
        None => (0.75, true),
    }
}

/// Layered blend: the new singer is heard from bar 1, the old one until a
/// bar after it starts to leave.
#[allow(clippy::too_many_arguments)]
pub fn layer_vocals(
    a: &Side,
    b: &Side,
    a_start: f64,
    b_cue: f64,
    len: f64,
    speed: f64,
    bars: usize,
    sr: u32,
) -> (f64, f64, f64, bool) {
    let bar = 1.0 / bars as f64;
    let (a_out, cut_line) = layer_vocal_out(a, a_start, len, bars);
    let until = (a_out + bar).min(1.0);
    let mut clash = 0.0;
    let steps = 200;
    for k in 0..steps {
        let u = (k as f64 + 0.5) / steps as f64;
        if u >= bar
            && u < until
            && singing_at(a.vocals, a_start + u * len)
            && singing_at(b.vocals, b_cue + u * len * speed)
        {
            clash += len / steps as f64;
        }
    }
    (a_out, bar, clash / sr as f64, cut_line)
}

/// A good place in the old song to start a blend of `bars` bars: the new
/// song takes over during a one-bar break in the old one (the band drops
/// out for a bar, then comes back), while the old song is still at full
/// energy around it. That is where a DJ would start it. Returns (blend start bar, how clear the break is in dB),
/// best first; only spots whose whole blend fits before `last_bar`.
pub fn spots(a: &Analysis, bars: usize, last_bar: i64) -> Vec<(i64, f32)> {
    break_spots(&a.bar_db, a.typical_bar_db(), bars, last_bar)
}

/// The same rule as `break_spots`, on beats: a "bar" is any 4 beats in a
/// row, so a break is found even when bar 1 was read a beat or two off
/// (the break then starts on its own downbeat). `beat_power`: mean power
/// of each beat. Returns (blend start beat, depth in dB), best first: the
/// blend starts 4 beats before the break.
pub fn break_starts(beat_power: &[f32], bars: usize) -> Vec<(i64, f32)> {
    let n = beat_power.len();
    if n < 24 {
        return Vec::new();
    }
    let level = |j: usize| -> f32 {
        let p = beat_power[j..j + 4].iter().sum::<f32>() / 4.0;
        10.0 * (p + 1e-12).log10()
    };
    let bars_db: Vec<f32> = (0..=n - 4).map(level).collect();
    let mut sorted = bars_db.clone();
    sorted.sort_by(f32::total_cmp);
    let typical = sorted[sorted.len() / 2];
    let at = |j: i64| -> Option<f32> {
        (j >= 0 && (j as usize) < bars_db.len()).then(|| bars_db[j as usize])
    };
    // Depth of the 4 beats from j under the bars around them (same phase).
    let dip = |j: i64| -> Option<f32> {
        let here = at(j)?;
        let mut around: Vec<f32> = (-4..=4i64)
            .filter(|k| *k != 0)
            .filter_map(|k| at(j + 4 * k))
            .collect();
        if around.len() < 4 {
            return None;
        }
        around.sort_by(f32::total_cmp);
        Some(around[around.len() / 2] - here)
    };
    let mut out = Vec::new();
    for j in 4..bars_db.len() as i64 {
        let start = j - 4;
        if start + (bars * 4) as i64 > n as i64 {
            break;
        }
        let Some(depth) = dip(j) else { continue };
        let (Some(before), Some(after)) = (at(j - 4), at(j + 4)) else {
            continue;
        };
        let here = bars_db[j as usize];
        if depth < 2.5 || before.min(after) < typical - 2.0 || here > before.min(after) - 2.0 {
            continue;
        }
        // The deepest phase of this break, and not a repeating pattern.
        if (-2..=2i64).any(|d| d != 0 && dip(j + d).is_some_and(|o| o > depth)) {
            continue;
        }
        if [j - 8, j + 8]
            .into_iter()
            .any(|k| dip(k).is_some_and(|o| o > 1.5))
        {
            continue;
        }
        // Full energy before it and through most of the blend.
        let mean = |from: i64, to: i64| {
            let v: Vec<f32> = (from..to).step_by(4).filter_map(at).collect();
            v.iter().sum::<f32>() / v.len().max(1) as f32
        };
        if mean(j - 16, j) < typical - 2.0 || mean(j + 4, j + 4 * bars as i64 - 4) < typical - 3.0 {
            continue;
        }
        out.push((start, depth));
    }
    out.sort_by(|x, y| y.1.total_cmp(&x.1));
    out
}

/// `spots` on a plain list of bar levels (dB) and the song's usual bar level.
pub fn break_spots(db: &[f32], typical: f32, bars: usize, last_bar: i64) -> Vec<(i64, f32)> {
    let mut out = Vec::new();
    for i in 4..db.len().saturating_sub(2) {
        let start = i as i64 - 1;
        if start + bars as i64 > last_bar {
            break;
        }
        let neighbours = db[i - 1].min(db[i + 1]);
        // How far a bar sits under the bars around it (median of 4 each side).
        let dip = |k: usize| -> f32 {
            let mut around: Vec<f32> = (k.saturating_sub(4)..(k + 5).min(db.len()))
                .filter(|&j| j != k)
                .map(|j| db[j])
                .collect();
            around.sort_by(f32::total_cmp);
            around[around.len() / 2] - db[k]
        };
        let depth = dip(i);
        // A clear one-bar dip, between two full-level bars, and a rare one:
        // a song whose every other bar is quieter has a pattern, not a break.
        let periodic = [i.checked_sub(2), Some(i + 2)]
            .into_iter()
            .flatten()
            .filter(|&j| j < db.len())
            .any(|j| dip(j) > 1.5);
        if depth < 2.5 || neighbours < typical - 2.0 || db[i] > neighbours - 2.0 || periodic {
            continue;
        }
        // Full energy before it and through most of the blend: not a
        // breakdown or an outro.
        let mean = |r: std::ops::Range<usize>| {
            let r = r.start..r.end.min(db.len());
            db[r.clone()].iter().sum::<f32>() / r.len().max(1) as f32
        };
        if mean(i - 4..i) < typical - 2.0 || mean(i + 1..i + bars) < typical - 3.0 {
            continue;
        }
        out.push((start, depth));
    }
    out.sort_by(|x, y| y.1.total_cmp(&x.1));
    out
}
