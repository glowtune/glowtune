//! Automix demos: renders song A → song B with each style of the new
//! planner (`mix`), plus a text file saying what it heard and chose.
//! Only the windows the live engine would have are studied: A's last 60 s
//! and B's first 45 s (a 60 s delay: ≤ 45 s of blend + 15 s to study B).
//! Lyrics: `<song>.lrc` next to each song, if there.
//!
//!   cargo run --release -p audio_engine --example mix_demo -- <A> <B> <out dir> [name] [max tempo ratio] [bars] [A from s] [B from s] [exact|layer] [speed]
//!
//! With a ratio or bar count only the Auto style is rendered (as a variant).
#![allow(clippy::needless_range_loop)]
use audio_engine::mix::{analysis, plan, render, vocals_from_lrc};
use std::fmt::Write as _;
use std::path::Path;

type Frame = [f32; 2];
const SR: u32 = 48000;
const A_WINDOW: usize = 60;
const B_WINDOW: usize = 45;

fn decode(path: &str) -> Vec<Frame> {
    let out = std::process::Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-i", path])
        .args(["-f", "f32le", "-ac", "2", "-ar", "48000", "pipe:1"])
        .output()
        .expect("ffmpeg");
    assert!(out.status.success(), "ffmpeg could not decode {path}");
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

fn write_wav(path: &Path, x: &[Frame]) {
    let mut bytes = Vec::with_capacity(44 + x.len() * 4);
    let data = (x.len() * 4) as u32;
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&SR.to_le_bytes());
    bytes.extend_from_slice(&(SR * 4).to_le_bytes());
    bytes.extend_from_slice(&4u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for f in x {
        for c in f {
            bytes.extend_from_slice(&((c.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
    }
    std::fs::write(path, bytes).unwrap();
}

fn lrc_for(song: &str) -> String {
    std::fs::read_to_string(Path::new(song).with_extension("lrc")).unwrap_or_default()
}

fn mmss(frames: f64) -> String {
    let s = frames / SR as f64;
    format!("{}:{:04.1}", (s / 60.0) as u32, s % 60.0)
}

/// Kick-onset envelope (5 ms steps), for the beat check.
fn kicks(x: &[Frame]) -> Vec<f32> {
    let k = 1.0 - (-std::f32::consts::TAU * 120.0 / SR as f32).exp();
    let (mut l1, mut l2, mut acc) = (0.0f32, 0.0f32, 0.0f32);
    let mut env = Vec::new();
    for (i, f) in x.iter().enumerate() {
        l1 += k * ((f[0] + f[1]) * 0.5 - l1);
        l2 += k * (l1 - l2);
        acc += l2 * l2;
        if (i + 1) % 240 == 0 {
            env.push((acc / 240.0 + 1e-9).ln());
            acc = 0.0;
        }
    }
    let mut d = vec![0.0; env.len()];
    for i in 1..env.len() {
        d[i] = (env[i] - env[i - 1]).max(0.0);
    }
    d
}

#[allow(dead_code)]
/// Where the kicks of `x` sit relative to a beat grid starting at frame 0
/// with `period` (ms, + = late), per quarter: the onset-weighted mean phase.
fn grid_offset(x: &[Frame], period: f64) -> Vec<f32> {
    let k = kicks(x);
    let n = k.len();
    (0..4)
        .map(|q| {
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (i, w) in k.iter().enumerate().take(n * (q + 1) / 4).skip(n * q / 4) {
                let ph = std::f64::consts::TAU * (i as f64 * 240.0) / period;
                re += *w as f64 * ph.cos();
                im += *w as f64 * ph.sin();
            }
            let frames = im.atan2(re) / std::f64::consts::TAU * period;
            (frames / SR as f64 * 1000.0) as f32
        })
        .collect()
}

/// Spectral-flux onsets (5 ms steps): every hit, not only kicks.
fn flux(x: &[Frame]) -> Vec<f32> {
    const N: usize = 1024;
    let mut planner = realfft::RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(N);
    let mut input = fft.make_input_vec();
    let mut spec = fft.make_output_vec();
    let mut prev = vec![0.0f32; N / 2 + 1];
    let mut out = Vec::new();
    let mut s = 0;
    while s + N <= x.len() {
        for (i, v) in input.iter_mut().enumerate() {
            let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos();
            *v = (x[s + i][0] + x[s + i][1]) * 0.5 * w;
        }
        fft.process(&mut input, &mut spec).unwrap();
        let mut f = 0.0;
        for (b, c) in spec.iter().enumerate().take(170).skip(1) {
            let m = (1.0 + 100.0 * c.norm()).ln();
            f += (m - prev[b]).max(0.0);
            prev[b] = m;
        }
        out.push(f);
        s += 240;
    }
    // Remove the slow trend so only the hits count.
    let mut d = vec![0.0; out.len()];
    for i in 0..out.len() {
        let lo = i.saturating_sub(20);
        let hi = (i + 21).min(out.len());
        let mean = out[lo..hi].iter().sum::<f32>() / (hi - lo) as f32;
        d[i] = (out[i] - mean).max(0.0);
    }
    d
}

/// How far B's hits sit from A's (ms, + = B late) in each quarter.
fn drift(a: &[Frame], b: &[Frame]) -> Vec<f32> {
    let (ka, kb) = (flux(a), flux(b));
    let n = ka.len().min(kb.len());
    (0..4)
        .map(|q| {
            let (s, e) = (n * q / 4, n * (q + 1) / 4);
            let mut best = (0i32, f32::MIN);
            for lag in -16i32..=16 {
                let mut sum = 0.0;
                for i in s..e {
                    let j = i as i32 + lag;
                    if j >= 0 && (j as usize) < n {
                        sum += ka[i] * kb[j as usize];
                    }
                }
                if sum > best.1 {
                    best = (lag, sum);
                }
            }
            best.0 as f32 * 5.0
        })
        .collect()
}

fn describe(name: &str, an: &analysis::Analysis, offset: f64) -> String {
    let mut s = String::new();
    let _ = write!(s, "{name}: ");
    match an.grid {
        Some(g) => {
            let _ = write!(
                s,
                "{:.1} BPM (beat confidence {:.2}), bar 1 at {}",
                g.bpm(SR),
                g.confidence,
                mmss(offset + g.downbeat)
            );
        }
        None => s.push_str("no beat"),
    }
    match an.key {
        Some(k) => {
            let _ = write!(s, ", key {} ({:.2})", k.camelot(), k.confidence);
        }
        None => s.push_str(", key unclear"),
    }
    let _ = write!(
        s,
        ", loudness {:.1} dB, ending {:?}",
        an.loudness_db, an.ending
    );
    if let Some(g) = an.grid {
        let p: Vec<String> = an
            .phrases
            .iter()
            .map(|p| format!("{} {:+.1}", mmss(offset + g.bar_at(p.bar)), p.change_db))
            .collect();
        let _ = write!(s, "\n   phrases: {}", p.join(", "));
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (a_path, b_path, out) = (&args[1], &args[2], Path::new(&args[3]));
    let name = args.get(4).cloned().unwrap_or_else(|| "mix".into());
    let mut limits = plan::Limits::default();
    let variant = args.len() > 5;
    if let Some(r) = args.get(5).and_then(|r| r.parse().ok()) {
        limits.max_ratio = r;
    }
    limits.only_bars = args.get(6).and_then(|b| b.parse().ok());
    std::fs::create_dir_all(out).unwrap();
    let a = decode(a_path);
    let b = decode(b_path);
    let a_off = a.len().saturating_sub(A_WINDOW * SR as usize);
    let a_win = &a[a_off..];
    let b_win = &b[..b.len().min(B_WINDOW * SR as usize)];
    let t = std::time::Instant::now();
    let an_a = analysis::analyze(a_win, SR);
    let an_b = analysis::analyze(b_win, SR);
    let took = t.elapsed();
    let va = vocals_from_lrc(&lrc_for(a_path), a_off as f64 / SR as f64 * 1000.0, SR);
    let vb = vocals_from_lrc(&lrc_for(b_path), 0.0, SR);
    let side_a = plan::Side {
        analysis: &an_a,
        frames: a_win.len(),
        vocals: &va,
    };
    let side_b = plan::Side {
        analysis: &an_b,
        frames: b_win.len(),
        vocals: &vb,
    };
    let mut report = String::new();
    let _ = writeln!(report, "{name}\nA = {a_path}\nB = {b_path}");
    let _ = writeln!(report, "analysis took {took:.0?} for both windows");
    let _ = writeln!(report, "{}", describe("A (last 60 s)", &an_a, a_off as f64));
    let _ = writeln!(report, "{}", describe("B (first 45 s)", &an_b, 0.0));
    let _ = writeln!(
        report,
        "lyrics: A {} lines in its window, B {} lines in its window\n",
        va.iter().filter(|v| v.1 > 0.0).count(),
        vb.iter().filter(|v| v.0 < b_win.len() as f64).count()
    );
    for (i, style) in [
        plan::Style::Auto,
        plan::Style::Fade,
        plan::Style::Rise,
        plan::Style::Echo,
        plan::Style::Layer,
    ]
    .into_iter()
    .enumerate()
    {
        if variant && style != plan::Style::Auto {
            continue;
        }
        let mut p = plan::plan(&side_a, &side_b, style, limits, SR);
        // A hand-picked alignment (seconds into each song), snapped to the
        // nearest bar line of each song's grid.
        if let (Some(at), Some(cue)) = (
            args.get(7).and_then(|v| v.parse::<f64>().ok()),
            args.get(8).and_then(|v| v.parse::<f64>().ok()),
        ) && let (Some(ga), Some(gb)) = (an_a.grid, an_b.grid)
        {
            let a_at = at * SR as f64 - a_off as f64;
            let b_at = cue * SR as f64;
            // "exact": the times as given (measured to the sample), and the
            // layered blend; otherwise snapped to the bar lines.
            let exact = args.get(9).is_some_and(|v| v == "layer" || v == "exact");
            if exact {
                p.a_start = a_at;
                p.b_cue = b_at;
            } else {
                p.a_start = ga.bar_at(((a_at - ga.downbeat) / ga.bar()).round() as i64);
                p.b_cue = gb.bar_at(((b_at - gb.downbeat) / gb.bar()).round() as i64);
            }
            if let Some(speed) = args.get(10).and_then(|v| v.parse::<f64>().ok()) {
                p.speed = speed;
            }
            p.a_mids_out = 0.5;
            p.b_mids_in = 0.3;
            p.bars = limits.only_bars.unwrap_or(p.bars);
            p.len = (p.bars as f64 * ga.bar()).round() as usize;
            p.beat = ga.period;
            if args.get(9).is_some_and(|v| v == "layer") {
                p.kind = plan::Kind::Layer;
                p.swap = 1.0 / p.bars as f64;
                // "keep" = the old song stays to the end, as in the video.
                p.a_mids_out = if args.get(11).is_some_and(|v| v == "keep") {
                    1.0
                } else {
                    plan::layer_vocal_out(&side_a, p.a_start, p.len as f64, p.bars).0
                };
                let (out, _, clash, cut) = plan::layer_vocals(
                    &side_a,
                    &side_b,
                    p.a_start,
                    p.b_cue,
                    p.len as f64,
                    p.speed,
                    p.bars,
                    SR,
                );
                println!(
                    "singers: old leaves at {out:.2}, both singing {clash:.1} s, mid-line {cut}"
                );
            }
            p.notes = vec![format!(
                "hand-picked: old song from {}, new song from {}",
                mmss(a_off as f64 + p.a_start),
                mmss(p.b_cue)
            )];
        }
        let _ = writeln!(
            report,
            "{:?} → {} (score {:.1}): old song from {}, new song in at {}, {:.1} s, B gain {:+.1} dB",
            style,
            p.kind.name(),
            p.score,
            mmss(a_off as f64 + p.a_start),
            mmss(p.b_cue),
            p.len as f64 / SR as f64,
            20.0 * p.b_gain.log10()
        );
        for n in &p.notes {
            let _ = writeln!(report, "   - {n}");
        }
        if matches!(p.kind, plan::Kind::Beatmix | plan::Kind::Layer) {
            let _ = writeln!(
                report,
                "   - bass swap at {:.0} %, old singer leaves from {:.0} %, new mids from {:.0} %",
                p.swap * 100.0,
                p.a_mids_out * 100.0,
                p.b_mids_in * 100.0
            );
            let s = p.a_start as usize;
            let bs = render::stretched(&b, &p, SR);
            let d = drift(&a_win[s..(s + p.len).min(a_win.len())], &bs);
            let _ = writeln!(
                report,
                "   - beat check, new song's hits vs the old one's (ms, by quarter of the mix): {d:?}"
            );
        }
        // Into song positions for rendering.
        p.a_start += a_off as f64;
        let lead = 20 * SR as usize;
        let (mut sound, at) = render::render(&a, &b, &p, SR, lead, 25 * SR as usize);
        // The live engine's limiter, as after every blend.
        let mut limiter = audio_engine::Limiter::new(SR);
        let flat: &mut [f32] = sound.as_flattened_mut();
        limiter.process(flat);
        let peak = sound
            .iter()
            .flat_map(|f| f.iter())
            .fold(0.0f32, |m, v| m.max(v.abs()));
        let style_name = format!("{style:?}").to_lowercase();
        let file = if variant {
            out.join(format!("{name}.wav"))
        } else {
            out.join(format!("{name}-{}-{style_name}.wav", i + 1))
        };
        write_wav(&file, &sound);
        let _ = writeln!(
            report,
            "   → {} (blend starts at 0:{:02}, peak {:.2})\n",
            file.file_name().unwrap().to_string_lossy(),
            at / SR as usize,
            peak
        );
    }
    print!("{report}");
    if !variant {
        std::fs::write(out.join(format!("{name}.txt")), report).unwrap();
    }
}
