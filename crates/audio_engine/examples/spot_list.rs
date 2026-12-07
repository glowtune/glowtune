//! Where a song could be mixed out of, in its last 75 s: the breaks the
//! live watch looks for, and gaps in the singing (from the song's .lrc,
//! each line's length guessed from its syllables).
//!
//!   cargo run --release -p audio_engine --example spot_list -- <song>...
use audio_engine::mix::{analysis, plan};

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

fn mmss(s: f64) -> String {
    format!("{}:{:04.1}", (s / 60.0) as u32, s % 60.0)
}

/// Sung lines (start s, guessed end s): ~0.2 s a syllable (vowel groups).
fn lines(lrc: &str) -> Vec<(f64, f64)> {
    let mut v: Vec<(f64, String)> = Vec::new();
    for l in lrc.lines() {
        let Some(rest) = l.trim().strip_prefix('[') else {
            continue;
        };
        let Some(end) = rest.find(']') else { continue };
        let mut p = rest[..end].splitn(2, ':');
        let (Some(m), Some(s)) = (p.next(), p.next()) else {
            continue;
        };
        let (Ok(m), Ok(s)) = (m.parse::<f64>(), s.parse::<f64>()) else {
            continue;
        };
        v.push((m * 60.0 + s, rest[end + 1..].trim().to_string()));
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    for (i, (t, text)) in v.iter().enumerate() {
        if !text.chars().any(char::is_alphanumeric) {
            continue;
        }
        let mut syl = 0;
        let mut prev = false;
        for c in text.to_lowercase().chars() {
            let vowel = "aeiouyáéíóú".contains(c);
            if vowel && !prev {
                syl += 1;
            }
            prev = vowel;
        }
        let next = v.get(i + 1).map_or(t + 7.0, |n| n.0);
        out.push((*t, next.min(t + 0.4 + 0.2 * syl.max(1) as f64)));
    }
    out
}

fn main() {
    for path in std::env::args().skip(1) {
        let x = decode(&path);
        let n = x.len();
        let from = n.saturating_sub(75 * SR as usize);
        let w = &x[from..];
        let off = from as f64 / SR as f64;
        let an = analysis::analyze(w, SR);
        let name = std::path::Path::new(&path)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let Some(g) = an.grid else {
            println!("{name}: no beat in its last 75 s");
            continue;
        };
        let p = g.period / SR as f64;
        let down = off + g.downbeat / SR as f64;
        println!(
            "{name} ({:.1} BPM, ends {}):",
            g.bpm(SR),
            mmss(n as f64 / SR as f64)
        );
        for (start, depth) in plan::break_starts(&an.beat_power, 8) {
            let t = down + (start as f64 + 2.0) * p;
            println!("  break   blend from {} ({depth:.1} dB)", mmss(t));
        }
        let lrc = std::fs::read_to_string(std::path::Path::new(&path).with_extension("lrc"))
            .unwrap_or_default();
        let sung = lines(&lrc);
        let end = n as f64 / SR as f64;
        // Bar levels to tell full energy from a fade.
        let bar_db = |t: f64| -> Option<f32> {
            let k = ((t - down) / (4.0 * p)).floor();
            (k >= 0.0)
                .then(|| an.bar_db.get(k as usize).copied())
                .flatten()
        };
        let typical = {
            let mut s = an.bar_db.clone();
            s.sort_by(f32::total_cmp);
            s.get(s.len() / 2).copied().unwrap_or(-60.0)
        };
        for (i, &(_, e)) in sung.iter().enumerate() {
            if e < off + 2.0 {
                continue;
            }
            let next = sung.get(i + 1).map_or(end, |l| l.0);
            let gap = next - e;
            if gap < 8.0 * p {
                continue; // under 2 bars without singing
            }
            // The blend: from 2 beats before the first downbeat after the line.
            let k = ((e - down) / (4.0 * p)).ceil();
            let t = down + k * 4.0 * p - 2.0 * p;
            let energy: Vec<String> = (0..8)
                .map(|b| {
                    bar_db(t + 2.0 * p + b as f64 * 4.0 * p)
                        .map_or("-".into(), |d| format!("{:+.0}", d - typical))
                })
                .collect();
            println!(
                "  {}  blend from {}  ({:.1} s without singing{}), bars vs usual: {}",
                if i + 1 == sung.len() {
                    "outro"
                } else {
                    "gap  "
                },
                mmss(t),
                gap,
                if i + 1 == sung.len() {
                    ", the last line"
                } else {
                    ""
                },
                energy.join(" ")
            );
        }
    }
}
