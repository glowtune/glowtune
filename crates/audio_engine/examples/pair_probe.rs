//! How two songs' hits line up when B starts at `b` s under A at `a` s
//! (B played `speed`×): cross-correlation of their low-band (kick) and
//! full-band onsets over ±300 ms. A peak at 0 = locked.
//!
//!   cargo run --release -p audio_engine --example pair_probe -- <A> <a s> <B> <b s> <secs> <speed>
#![allow(clippy::needless_range_loop)]
type Frame = [f32; 2];
const SR: usize = 48000;
const STEP: usize = 240;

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

/// Onset envelope (5 ms steps) of the band under `hz` (0 = full band).
fn onsets(x: &[Frame], hz: f32) -> Vec<f32> {
    let k = 1.0 - (-std::f32::consts::TAU * hz / SR as f32).exp();
    let (mut l1, mut l2, mut acc) = (0.0f32, 0.0f32, 0.0f32);
    let mut env = Vec::new();
    for (i, f) in x.iter().enumerate() {
        let m = (f[0] + f[1]) * 0.5;
        let v = if hz > 0.0 {
            l1 += k * (m - l1);
            l2 += k * (l1 - l2);
            l2
        } else {
            m
        };
        acc += v * v;
        if (i + 1) % STEP == 0 {
            env.push((acc / STEP as f32 + 1e-9).ln());
            acc = 0.0;
        }
    }
    let mut d = vec![0.0; env.len()];
    for i in 1..env.len() {
        d[i] = (env[i] - env[i - 1]).max(0.0);
    }
    let m = d.iter().sum::<f32>() / d.len() as f32;
    d.iter().map(|v| v - m).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let sa = decode(&a[1]);
    let at: f64 = a[2].parse().unwrap();
    let sb = decode(&a[3]);
    let bt: f64 = a[4].parse().unwrap();
    let secs: f64 = a[5].parse().unwrap();
    let speed: f64 = a[6].parse().unwrap();
    let n = (secs * SR as f64) as usize;
    let wa: Vec<Frame> = sa[(at * SR as f64) as usize..][..n].to_vec();
    // B read at `speed` (nearest frame: enough for 5 ms envelopes).
    let b0 = bt * SR as f64;
    let wb: Vec<Frame> = (0..n)
        .map(|i| sb[(b0 + i as f64 * speed) as usize])
        .collect();
    for (name, hz) in [("kick <120 Hz", 120.0), ("full band", 0.0)] {
        let (ea, eb) = (onsets(&wa, hz), onsets(&wb, hz));
        let corr: Vec<(i32, f32)> = (-60i32..=60)
            .map(|lag| {
                let mut s = 0.0;
                for i in 0..ea.len() {
                    let j = i as i32 + lag;
                    if j >= 0 && (j as usize) < eb.len() {
                        s += ea[i] * eb[j as usize];
                    }
                }
                (lag * 5, s)
            })
            .collect();
        let top = corr.iter().map(|c| c.1).fold(f32::MIN, f32::max);
        let peaks: Vec<String> = (1..corr.len() - 1)
            .filter(|&i| {
                corr[i].1 >= corr[i - 1].1 && corr[i].1 >= corr[i + 1].1 && corr[i].1 > 0.5 * top
            })
            .map(|i| format!("{:+} ms ({:.2})", corr[i].0, corr[i].1 / top))
            .collect();
        println!("{name}: B hits later than A's by: {}", peaks.join(", "));
    }
}
