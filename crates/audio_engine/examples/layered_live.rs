//! The live Automix v2 path, offline: two songs through the real Player the
//! way the app drives it. A full delay; in A's last 68 s the app opens the
//! spot window; when the Player says "cut now", the service jumps to B
//! (reported 0.3 s later). Without a cut, A plays out and the old timing
//! applies (Next ~8 s before its end). Lyrics: `<song>.lrc` if present.
//!
//!   cargo run --release -p audio_engine --example layered_live -- <A> <B> <out.wav>
use audio_engine::{Blend, Player};

const SR: usize = 48000;

fn decode(path: &str) -> Vec<f32> {
    let out = std::process::Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-i", path])
        .args(["-f", "f32le", "-ac", "2", "-ar", "48000", "pipe:1"])
        .output()
        .expect("ffmpeg");
    assert!(out.status.success(), "ffmpeg could not decode {path}");
    out.stdout
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect()
}

/// Sung lines (ms) from an .lrc next to the song.
fn lyrics(song: &str) -> Vec<(f64, f64)> {
    let lrc = std::fs::read_to_string(std::path::Path::new(song).with_extension("lrc"))
        .unwrap_or_default();
    audio_engine::mix::vocals_from_lrc(&lrc, 0.0, 1000)
}

fn write_wav(path: &str, x: &[f32]) {
    let data = (x.len() * 2) as u32;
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
    for s in x {
        b.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, b).unwrap();
}

fn main() {
    tracing_subscriber::fmt()
        .without_time()
        .with_max_level(tracing::Level::INFO)
        .init();
    let args: Vec<String> = std::env::args().collect();
    let (a_path, b_path, out_path) = (&args[1], &args[2], &args[3]);
    let a = decode(a_path);
    let b = decode(b_path);
    let (la, lb) = (lyrics(a_path), lyrics(b_path));
    let a_frames = a.len() / 2;
    let delay = 44 * SR;
    let block = SR / 100;
    // Start 120 s before A's end (the delay is full already).
    let start = a_frames.saturating_sub(120 * SR);
    let mut p = Player::new(SR as u32);
    p.set_blend(Blend::Automix { secs: 6.0 });
    p.set_layered(true);
    p.push(&a[start * 2..(start + delay) * 2]);
    // The service's position (in A, then in B), in frames.
    let mut pos = start + delay;
    let mut in_b = false;
    let mut b_pos = 0usize;
    let mut announced: Option<usize> = None;
    let mut out: Vec<f32> = Vec::new();
    let mut pulled = vec![0.0; block * 2];
    let mut window = false;
    let mut lyrics_a = false;
    let mut lyrics_b = false;
    let mut fed = 0usize;
    let mut blend_at = None;
    loop {
        // The service plays 10 ms.
        let chunk: Vec<f32> = if in_b {
            if b_pos + block > b.len() / 2 {
                break;
            }
            let c = b[b_pos * 2..(b_pos + block) * 2].to_vec();
            b_pos += block;
            c
        } else {
            let c = a[pos * 2..(pos + block) * 2].to_vec();
            pos += block;
            c
        };
        p.push(&chunk);
        fed += block;
        while p.is_studying() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let left = (a_frames - pos) as f64 / SR as f64;
        if !in_b {
            if !lyrics_a && !la.is_empty() {
                p.set_lyrics(&la, pos as f64 * 1000.0 / SR as f64);
                lyrics_a = true;
            }
            if !window && left <= 68.0 {
                p.watch_spots(true);
                window = true;
                println!("spot window opens {left:.1} s before A's end");
            }
            // The app looks four times a second; Next lands ~0.15 s later.
            let cut = (fed % (SR / 4) < block && p.take_spot_fire()) || left <= 8.5;
            if cut {
                println!(
                    "service jumps to B at A {:.3} s ({:.1} s before its end; A is {:.3} s)",
                    pos as f64 / SR as f64,
                    left,
                    a_frames as f64 / SR as f64
                );
                in_b = true;
                announced = Some(fed + SR * 3 / 10);
            }
        } else {
            if announced.is_some_and(|t| fed >= t) {
                p.track_changed(true);
                announced = None;
            }
            if !lyrics_b && b_pos > SR * 3 / 2 && !lb.is_empty() {
                p.set_lyrics(&lb, b_pos as f64 * 1000.0 / SR as f64);
                lyrics_b = true;
            }
        }
        p.pull(&mut pulled);
        if p.is_blending() && blend_at.is_none() {
            blend_at = Some(out.len() / 2);
            println!(
                "blend starts in the output at {:.1} s: {:?}",
                out.len() as f64 / 2.0 / SR as f64,
                p.last_move().map(|m| m.name())
            );
        }
        out.extend_from_slice(&pulled);
        if in_b && b_pos > 45 * SR {
            break;
        }
    }
    // Keep 20 s before the blend and what follows.
    let from = blend_at.map_or(0, |b| b.saturating_sub(20 * SR));
    write_wav(out_path, &out[from * 2..]);
    println!("wrote {out_path}");
}
