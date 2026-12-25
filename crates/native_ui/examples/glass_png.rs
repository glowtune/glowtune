//! Liquid glass over a picture, without any window or screen capture:
//! `cargo run -p native_ui --example glass_png -- <picture.png> <out.png> x,y,w,h bend,band,blur`

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |s: &str| -> Vec<f32> { s.split(',').filter_map(|v| v.parse().ok()).collect() };
    let (at, look) = (n(&a[2]), n(&a[3]));
    let pic = image::open(&a[0]).expect("a picture").to_rgba8();
    let size = (at[2] as u32, at[3] as u32);
    let out = native_ui::glass::render(
        pic.as_raw(),
        pic.dimensions(),
        (at[0] as i32, at[1] as i32),
        size,
        native_ui::glass::GlassLook {
            radius: 28.0,
            bend: look[0],
            band: look[1],
            blur: look[2],
            saturation: 1.25,
        },
        false,
        1.0,
    )
    .expect("drawn");
    // Over the picture itself, so the corners show it.
    let mut all = pic.clone();
    for (i, p) in out.chunks_exact(4).enumerate() {
        let (x, y) = (i as u32 % size.0, i as u32 / size.0);
        let to = all.get_pixel_mut(at[0] as u32 + x, at[1] as u32 + y);
        for c in 0..3 {
            to.0[c] = (p[c] as f32 + to.0[c] as f32 * (1.0 - p[3] as f32 / 255.0)) as u8;
        }
    }
    all.save(&a[1]).expect("saved");
}
