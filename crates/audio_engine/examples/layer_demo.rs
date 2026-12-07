//! A layered mix the way the live app plans it, from a chosen spot: the new
//! song on the same beat of its bar as the old song's spot, its hits lined
//! up by ear (`hit_lag`), the singers kept apart, 8 bars. For trying spots
//! and tempo gaps offline before they go live.
//!
//!   cargo run --release -p audio_engine --example layer_demo -- <A> <spot s> <B> <out.wav> [speed|auto] [b skip s] [cue s]
use audio_engine::mix::{analysis, plan, render, vocals_from_lrc};

type Frame = [f32; 2];
const SR: u32 = 48000;

fn decode(path: &str) -> Vec<Frame> {
    let out = std::process::Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-i", path])
        .args(["-f", "f32le", "-ac", "2", "-ar", "48000", "pipe:1"])
        .output()
        .expect("ffmpeg");
    out.stdout
        .chunks_exact(8)
        .map(|b| {
            [
                f32::from_le_bytes(b[0..4].try_into().unwrap()),
                f32::from_le_bytes(b[4..8].try_into().unwrap()),
            ]
        })
        .collect()
}

fn write_wav(path: &str, x: &[Frame]) {
    let data = (x.len() * 4) as u32;
    let mut b = Vec::new();
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&SR.to_le_bytes());
    b.extend_from_slice(&(SR * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for f in x {
        for v in f {
            b.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
    }
    std::fs::write(path, b).unwrap();
}

fn lrc(path: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(path).with_extension("lrc")).unwrap_or_default()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (a_path, b_path, out_path) = (&args[1], &args[3], &args[4]);
    let spot: f64 = args[2].parse().unwrap();
    let a = decode(a_path);
    let b = decode(b_path);
    let sr = SR as f64;
    // The old song around the spot, as the live study sees it.
    // A_BEFORE (s, default 30): less when the old song was stretched before
    // the spot (its grid needs one steady tempo).
    let before: f64 = std::env::var("A_BEFORE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30.0);
    let w_from = ((spot - before) * sr).max(0.0) as usize;
    let w_to = (((spot + 20.0) * sr) as usize).min(a.len());
    let a_win = &a[w_from..w_to];
    let an_a = analysis::analyze(a_win, SR);
    let ga = an_a
        .usable_grid()
        .expect("the old song has no clear beat here");
    let k = ((spot * sr - w_from as f64 - ga.downbeat) / ga.period).round() as i64;
    let a_start = ga.downbeat + k as f64 * ga.period; // in the window
    let phase = k.rem_euclid(4) as f64;
    // The new song's first 15 s.
    // [b skip s]: study the new song from there (live: past a beatless intro).
    let skip = args
        .get(6)
        .and_then(|s| s.parse::<f64>().ok())
        .map_or(0, |s| (s * sr) as usize);
    let b_win = &b[skip..(skip + 15 * SR as usize).min(b.len())];
    let an_b = analysis::analyze(b_win, SR);
    let gb = an_b
        .usable_grid()
        .expect("the new song has no clear beat at its start");
    let speed = args.get(5).and_then(|s| s.parse().ok()).unwrap_or_else(|| {
        [0.5, 1.0, 2.0]
            .into_iter()
            .map(|f| gb.period * f / ga.period)
            .min_by(|x, y| x.ln().abs().total_cmp(&y.ln().abs()))
            .unwrap()
    });
    let first =
        ((an_b.audible.0 as f64 - gb.downbeat - phase * gb.period) / gb.bar()).ceil() as i64;
    let grid_cue = skip as f64 + gb.bar_at(first) + phase * gb.period;
    let a_abs = w_from as f64 + a_start;
    let (b_cue, nudge) =
        analysis::line_up_hits(&a[a_abs as usize..], &b, grid_cue, speed, ga.period, SR);
    let (shift, clarity) = nudge.unwrap_or((0.0, 0.0));
    // [cue s]: a cue forced by hand (to hear the alternative).
    let b_cue = args
        .get(7)
        .and_then(|s| s.parse::<f64>().ok())
        .map_or(b_cue, |s| s * sr);
    let bars = 8;
    let len = bars as f64 * ga.bar();
    let va = vocals_from_lrc(&lrc(a_path), w_from as f64 / sr * 1000.0, SR);
    let vb = vocals_from_lrc(&lrc(b_path), 0.0, SR);
    let side_a = plan::Side {
        analysis: &an_a,
        frames: a_win.len(),
        vocals: &va,
    };
    let side_b = plan::Side {
        analysis: &an_b,
        frames: b.len(),
        vocals: &vb,
    };
    let (a_out, _, clash, _) =
        plan::layer_vocals(&side_a, &side_b, a_start, b_cue, len, speed, bars, SR);
    let b_gain = 10f32
        .powf((an_a.loudness_db - an_b.loudness_db) / 20.0)
        .clamp(0.708, 1.334);
    let p = plan::Plan {
        kind: plan::Kind::Layer,
        a_start: a_abs,
        len: len.round() as usize,
        b_cue,
        speed,
        beat: ga.period,
        bars,
        swap: 1.0 / bars as f64,
        a_mids_out: a_out,
        b_mids_in: 1.0 / bars as f64,
        b_gain,
        score: 0.0,
        notes: Vec::new(),
    };
    let (mut sound, _) = render::render(&a, &b, &p, SR, 20 * SR as usize, 25 * SR as usize);
    let mut limiter = audio_engine::Limiter::new(SR);
    limiter.process(sound.as_flattened_mut());
    write_wav(out_path, &sound);
    // Afterwards: are the hits together now?
    let check = analysis::hit_lag(
        &a[a_abs as usize..],
        &b,
        b_cue,
        speed,
        (ga.period * 0.6) as usize,
        SR,
    );
    println!(
        "{:.1} → {:.1} BPM (new song at {speed:.3}×), old song from {:.3} s, new song from {:.3} s (grid {:.3}, hits {:+.0} ms, clarity {clarity:.2}); after: {:+.0} ms; old singer leaves at {:.0} %, both singing {clash:.1} s, new song {:+.1} dB → {out_path}",
        ga.bpm(SR),
        gb.bpm(SR),
        a_abs / sr,
        b_cue / sr,
        grid_cue / sr,
        shift / sr * 1000.0,
        check.map_or(0.0, |c| c.0 / sr * 1000.0),
        a_out * 100.0,
        20.0 * b_gain.log10()
    );
}
