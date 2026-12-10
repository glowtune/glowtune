//! Runs every shader wallpaper in the real (off-screen) scene window and
//! prints CPU and memory in Task Manager terms: moving with a kick every
//! half second, then frozen.
//! `cargo run --release -p native_ui --example scene_looks_live`
use std::sync::Arc;
use std::time::{Duration, Instant};

use native_ui::*;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

fn private_mb() -> f64 {
    let mut c = PROCESS_MEMORY_COUNTERS_EX2::default();
    unsafe {
        let _ = GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
        );
    }
    c.PrivateWorkingSetSize as f64 / 1_048_576.0
}

fn cpu_secs() -> f64 {
    let (mut a, mut b, mut k, mut u) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    unsafe {
        let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u);
    }
    let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7;
    t(k) + t(u)
}

fn test_cover() -> Vec<u8> {
    let (w, h) = (600u32, 600u32);
    let mut img = image::RgbaImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
        // Warm top-left, cool bottom-right.
        let mut c = [
            (230.0 * (1.0 - fy) + 30.0 * fy) as u8,
            (90.0 + 80.0 * fx) as u8,
            (60.0 * (1.0 - fx) + 210.0 * fy) as u8,
        ];
        // A bright circle up and left of the middle (an "F" would be
        // better, but a circle off-centre already shows any flip).
        let d = ((fx - 0.35).powi(2) + (fy - 0.3).powi(2)).sqrt();
        if d < 0.16 {
            c = [250, 235, 120];
        }
        // Dark stripes along the bottom.
        if fy > 0.8 && (x / 12) % 2 == 0 {
            c = [20, 20, 30];
        }
        *p = image::Rgba([c[0], c[1], c[2], 255]);
    }
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter("native_ui=warn")
        .init();
    let art: Arc<[u8]> = Arc::from(test_cover());
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1) as f64;
    let looks = [
        ("silk", SceneWallpaper::Silk),
        ("water", SceneWallpaper::Water),
        ("frost", SceneWallpaper::Frost),
        ("mosaic", SceneWallpaper::Mosaic),
        ("halftone", SceneWallpaper::Halftone),
        ("dots", SceneWallpaper::Dots),
        ("living", SceneWallpaper::Living),
        ("aurora", SceneWallpaper::Aurora),
        ("ascii", SceneWallpaper::Ascii),
    ];
    for (name, wall) in looks {
        let state = |frozen| SceneState {
            shown: true,
            frozen,
            wallpaper: wall,
            palette: [[0xc9, 0x6a, 0x3f], [0x3f, 0x8f, 0xd6], [0xff, 0x9f, 0xc8]],
            art: Some(art.clone()),
            place: SceneBox {
                x: -32000,
                y: -32000,
                width: 1920,
                height: 1080,
                scale: 1.0,
            },
        };
        set_scene(state(false));
        std::thread::sleep(Duration::from_millis(1500));
        let (c0, t0) = (cpu_secs(), Instant::now());
        for _ in 0..8 {
            scene_kick(0.8);
            std::thread::sleep(Duration::from_millis(500));
        }
        let moving = (cpu_secs() - c0) / t0.elapsed().as_secs_f64() / cores * 100.0;
        set_scene(state(true));
        std::thread::sleep(Duration::from_millis(500));
        let (c0, t0) = (cpu_secs(), Instant::now());
        std::thread::sleep(Duration::from_secs(3));
        let frozen = (cpu_secs() - c0) / t0.elapsed().as_secs_f64() / cores * 100.0;
        println!(
            "{name:<9} moving {moving:5.2} %   frozen {frozen:5.2} %   {:6.1} MB",
            private_mb()
        );
    }
    hide_scene();
}
