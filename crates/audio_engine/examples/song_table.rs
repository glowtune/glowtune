//! Tempo and key of each song's start (first 45 s) and end (last 60 s),
//! to see which pairs a layered mix could join.
//!
//!   cargo run --release -p audio_engine --example song_table -- <song>...
use audio_engine::mix::analysis;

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
    for path in std::env::args().skip(1) {
        let x = decode(&path);
        let n = x.len();
        let head = analysis::analyze(&x[..(45 * SR as usize).min(n)], SR);
        let tail = analysis::analyze(&x[n.saturating_sub(60 * SR as usize)..], SR);
        let show = |a: &analysis::Analysis| {
            format!(
                "{} BPM, key {}",
                a.grid.map_or("?".into(), |g| format!("{:.1}", g.bpm(SR))),
                a.key.map_or("?".into(), |k| format!(
                    "{} ({:.2})",
                    k.camelot(),
                    k.confidence
                ))
            )
        };
        let name = std::path::Path::new(&path)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        println!("{name:16} start: {:28} end: {}", show(&head), show(&tail));
    }
}
