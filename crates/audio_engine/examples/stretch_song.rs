//! A song with its tempo eased to `rate` (pitch kept) before a mix spot, the
//! way a DJ brings the old song toward the new one's tempo: normal speed
//! until `ramp_end - ramp_secs`, a straight ramp, then `rate` to the end.
//! Writes the wav and the song's .lrc with every time moved to match, and
//! prints where `spot` (s) lands.
//!
//!   cargo run --release -p audio_engine --example stretch_song -- <in> <out.wav> <ramp_end s> <ramp_secs> <rate> <spot s>
use std::collections::VecDeque;

type Frame = [f32; 2];
const SR: usize = 48000;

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
    b.extend_from_slice(&(SR as u32).to_le_bytes());
    b.extend_from_slice(&(SR as u32 * 4).to_le_bytes());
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

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (inp, outp) = (&a[1], &a[2]);
    let ramp_end: f64 = a[3].parse().unwrap();
    let ramp_secs: f64 = a[4].parse().unwrap();
    let rate: f64 = a[5].parse().unwrap();
    let spot: f64 = a[6].parse().unwrap();
    let x = decode(inp);
    let n = x.len();
    let buf: VecDeque<Frame> = x.into_iter().collect();
    // Plain copy up to the ramp, then the stretcher (it starts from there).
    let ramp_from = ((ramp_end - ramp_secs) * SR as f64) as usize;
    let mut out: Vec<Frame> = buf.range(..ramp_from).copied().collect();
    // Input time (s) of every output second, for the lyrics and the spot.
    let mut src = audio_engine::stretch::Source::new(SR as u32, ramp_from as f64);
    let mut map: Vec<(f64, f64)> = vec![
        (0.0, 0.0),
        (ramp_from as f64 / SR as f64, ramp_from as f64 / SR as f64),
    ];
    loop {
        let t_in = src.position / SR as f64;
        let r = if t_in >= ramp_end {
            rate
        } else {
            1.0 + (rate - 1.0) * (t_in - (ramp_end - ramp_secs)) / ramp_secs
        };
        let Some(f) = src.next(&buf, 0, r) else { break };
        out.push(f);
        if out.len().is_multiple_of(SR / 100) {
            map.push((src.position / SR as f64, out.len() as f64 / SR as f64));
        }
        if src.position as usize + SR >= n {
            break;
        }
    }
    let to_out = |t: f64| -> f64 {
        match map.windows(2).find(|w| w[1].0 >= t) {
            Some(w) => w[0].1 + (t - w[0].0) * (w[1].1 - w[0].1) / (w[1].0 - w[0].0).max(1e-9),
            None => map.last().unwrap().1 + (t - map.last().unwrap().0) / rate,
        }
    };
    write_wav(outp, &out);
    // The lyrics, moved.
    let lrc_in = std::path::Path::new(inp).with_extension("lrc");
    if let Ok(lrc) = std::fs::read_to_string(&lrc_in) {
        let mut moved = String::new();
        for line in lrc.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix('[')
                && let Some(end) = rest.find(']')
                && let Some((m, s)) = rest[..end].split_once(':')
                && let (Ok(m), Ok(s)) = (m.parse::<f64>(), s.parse::<f64>())
            {
                let o = to_out(m * 60.0 + s);
                moved.push_str(&format!(
                    "[{:02}:{:05.2}]{}\n",
                    (o / 60.0) as u32,
                    o % 60.0,
                    &rest[end + 1..]
                ));
            } else {
                moved.push_str(line);
                moved.push('\n');
            }
        }
        std::fs::write(std::path::Path::new(outp).with_extension("lrc"), moved).unwrap();
    }
    println!("spot {spot:.3} s → {:.3} s in {outp}", to_out(spot));
}
