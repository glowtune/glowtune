//! Shows native lyrics off-screen, then hides them two ways and reports
//! whether the window is visible. `cargo run -p native_ui --example lyrics_hide`
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use native_ui::*;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsWindowVisible};
use windows::core::w;

fn visible() -> bool {
    unsafe {
        FindWindowW(w!("GlowtuneNativeLyrics"), None)
            .map(|h| IsWindowVisible(h).as_bool())
            .unwrap_or(false)
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter("native_ui=trace,lyrics_hide=info")
        .init();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0;
    let state = |shown| LyricsState {
        shown,
        lines: Arc::from(vec![
            LyricLine {
                time_ms: 0.0,
                text: "one".into(),
            },
            LyricLine {
                time_ms: 60_000.0,
                text: "two".into(),
            },
        ]),
        clock: LyricsClock {
            position_ms: 1000.0,
            reported_at_ms: now,
            rate: 1.0,
            playing: true,
            duration_ms: None,
        },
        look: LyricsLook {
            style: LyricsStyle::Rise,
            align: LyricsAlign::Bottom,
            font: "Bricolage Grotesque".into(),
            size: 50.0,
            colors: [[200, 160, 255], [120, 210, 255]],
        },
        place: LyricsBox {
            x: -32000,
            y: 0,
            width: 1200.0,
            height: 260.0,
            scale: 1.0,
        },
    };
    let sleep = |ms| std::thread::sleep(Duration::from_millis(ms));
    set_lyrics(state(true));
    sleep(500);
    println!("shown:                 visible = {}", visible());
    hide_lyrics();
    sleep(300);
    println!("after hide_lyrics():   visible = {}", visible());
    set_lyrics(state(true));
    sleep(300);
    println!("shown again:           visible = {}", visible());
    set_lyrics(state(false));
    sleep(300);
    println!("after shown = false:   visible = {}", visible());
    // Same state many times (the gate does this every 500 ms): no frames.
    let s = state(true);
    set_lyrics(s.clone());
    sleep(1500);
    tracing::info!("RESEND START");
    for _ in 0..40 {
        set_lyrics(s.clone());
        sleep(25);
    }
    tracing::info!("RESEND END");
    sleep(300);
    println!("re-sent the same state 40 times (see frame count in the log)");
}
