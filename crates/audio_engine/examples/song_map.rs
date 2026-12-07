//! Prints a song's bars as the new Automix sees them: time, loudness, and
//! the phrase changes it finds (for checking where a good mix spot is).
//!
//!   cargo run --release -p audio_engine --example song_map -- <song> [from s] [secs]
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

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let x = decode(&a[1]);
    let from = a.get(2).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    let secs = a.get(3).and_then(|v| v.parse::<f64>().ok()).unwrap_or(1e9);
    let s = (from * SR as f64) as usize;
    let e = ((from + secs) * SR as f64).min(x.len() as f64) as usize;
    let an = analysis::analyze(&x[s..e], SR);
    let g = an.grid.expect("no beat");
    println!(
        "{:.1} BPM, key {:?}, typical bar {:.1} dB",
        g.bpm(SR),
        an.key.map(|k| k.camelot()),
        an.typical_bar_db()
    );
    let spots = plan::spots(&an, 8, an.bar_db.len() as i64);
    for (beat, depth) in plan::break_starts(&an.beat_power, 8) {
        let t = from + (g.downbeat + beat as f64 * g.period) / SR as f64;
        println!(
            "beat spot: 8-bar blend from {}:{:04.1} (beat {} of the bar), break {depth:.1} dB",
            (t / 60.0) as u32,
            t % 60.0,
            beat.rem_euclid(4) + 1
        );
    }
    for (i, db) in an.bar_db.iter().enumerate() {
        let t = from + g.bar_at(i as i64) / SR as f64;
        let mark = an
            .phrase_at(i as i64)
            .map_or(String::new(), |p| format!("  ◄ {:+.1} dB", p.change_db));
        let spot = spots
            .iter()
            .find(|s| s.0 == i as i64)
            .map_or(String::new(), |s| {
                format!("  ★ 8-bar blend could start here (break {:.1} dB)", s.1)
            });
        println!(
            "bar {i:3}  {}:{:04.1}  {db:6.1} dB {}{mark}{spot}",
            (t / 60.0) as u32,
            t % 60.0,
            "█".repeat(((db + 30.0).max(0.0) * 1.5) as usize)
        );
    }
}
