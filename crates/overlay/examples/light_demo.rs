//! The notch's light without the app: work, ask, done (glow off, no music).
//!
//! `cargo run --release -p overlay --example light_demo [width height scale]`

use std::time::Duration;

use overlay::{LightCue, LightShape, LightTone, Overlay, OverlayConfig};

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter("overlay=debug")
        .init();
    let overlay = Overlay::spawn(OverlayConfig::default()).expect("overlay");
    // The main screen: physical size and scale.
    let arg = |i: usize, or: f32| {
        std::env::args()
            .nth(i)
            .and_then(|s| s.parse().ok())
            .unwrap_or(or)
    };
    let (w, h, scale) = (arg(1, 1920.0), arg(2, 1080.0), arg(3, 1.0));
    overlay.set_light_shape(LightShape {
        area: (0, 0, w as u32, h as u32),
        monitor: (0, 0),
        rect: [w / scale / 2.0 - 115.0, 0.0, 230.0, 34.0],
        radius: 17.0,
        island: false,
        scale,
        above: 0,
    });
    for (tone, secs) in [
        (LightTone::Work, 16),
        (LightTone::Ask, 16),
        (LightTone::Done, 4),
    ] {
        println!("{tone:?}");
        overlay.light(Some(LightCue {
            tone,
            fresh: true,
            wave: true,
        }));
        std::thread::sleep(Duration::from_secs(secs));
    }
    overlay.light(None);
    std::thread::sleep(Duration::from_secs(2));
}
