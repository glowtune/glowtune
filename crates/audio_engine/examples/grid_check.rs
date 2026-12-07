//! Checks a song's beat grid: where its kicks sit against the grid, every
//! 4 bars. A good grid stays near one number; drift means a wrong tempo.
//!
//!   cargo run --release -p audio_engine --example grid_check -- <song> <from s> <secs>
#![allow(clippy::needless_range_loop)]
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

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let x = decode(&a[1]);
    let from = (a[2].parse::<f64>().unwrap() * SR as f64) as usize;
    let len = (a[3].parse::<f64>().unwrap() * SR as f64) as usize;
    let w = &x[from..(from + len).min(x.len())];
    let an = analysis::analyze(w, SR);
    let g = an.grid.expect("no grid");
    println!("{:.2} BPM, confidence {:.2}", g.bpm(SR), g.confidence);
    let k = kicks(w);
    let bar = g.bar();
    let mut i = 0;
    loop {
        let s = g.bar_at(i);
        let e = g.bar_at(i + 4);
        if e as usize / 240 >= k.len() {
            break;
        }
        let (mut re, mut im, mut tot) = (0.0f64, 0.0f64, 0.0f64);
        for h in (s as usize / 240)..(e as usize / 240) {
            let ph = std::f64::consts::TAU * ((h * 240) as f64 - g.downbeat) / g.period;
            re += k[h] as f64 * ph.cos();
            im += k[h] as f64 * ph.sin();
            tot += k[h] as f64;
        }
        let off = im.atan2(re) / std::f64::consts::TAU * g.period / SR as f64 * 1000.0;
        let clear = (re * re + im * im).sqrt() / tot.max(1e-9);
        println!(
            "{:6.1}s  {:+5.0} ms  (clarity {:.2})",
            (from as f64 + s) / SR as f64,
            off,
            clear
        );
        i += 4;
    }
    let _ = bar;
}
