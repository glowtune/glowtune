//! Native windows drawn without a browser: Direct2D + DirectWrite on D3D11,
//! shown through DirectComposition (real transparency, click-through).
//!
//! ```text
//!  app ──toast::show(spec)──► toast thread (made on demand)
//!                              ├─ Win32 tool window, topmost, click-through
//!                              ├─ D2D draws the pill, 60 fps only while it moves
//!                              └─ idle for a while → everything released, thread ends
//! ```
//!
//! Why: every WebView2 window keeps a browser, a GPU process and a page
//! process alive (~94 MB for the tiny volume pop-up alone). A native window
//! costs a few MB and exits completely when not needed.
//!
//! Windows only for now; elsewhere the calls are no-ops and the app keeps
//! its web windows.

pub mod color;
pub mod motion;

#[cfg(windows)]
mod fonts;
/// Liquid glass behind a window.
#[cfg(windows)]
pub mod glass;
#[cfg(windows)]
mod gpu;
#[cfg(windows)]
mod lyrics;
#[cfg(windows)]
mod scene;
#[cfg(windows)]
mod toast;
/// The desktop wallpaper layer (behind the icons), for "As your wallpaper".
#[cfg(windows)]
pub mod wallpaper_layer;

use std::sync::Arc;

/// What the volume / hotkey pop-up shows. Mirrors the web page `routes/osd`.
#[derive(Debug, Clone, PartialEq)]
pub struct ToastSpec {
    /// play, pause, next, previous, volume, lyrics, preset, sleep, player,
    /// scene, card, timing.
    pub icon: String,
    pub text: String,
    /// 0..1 draws the level bar (volume).
    pub level: Option<f32>,
    /// The two accent colors (sRGB), like `--c1` / `--c2` on the page.
    pub colors: [[u8; 3]; 2],
    /// Album art (JPEG/PNG bytes), shown in the badge for play/pause/next/previous.
    pub art: Option<Arc<[u8]>>,
    /// The theme's UI font as the app names it ("Instrument Sans", "Segoe UI"...).
    pub font: String,
}

/// Where the pop-up window goes: its top-left corner in physical pixels and
/// the monitor's scale factor. The window is 360 × 84 logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub scale: f32,
}

/// Logical size of the pop-up window (same as the web one).
pub const TOAST_SIZE: (f32, f32) = (360.0, 84.0);

/// Shows (or updates) the pop-up. Safe from any thread; returns at once.
/// Returns false when native drawing isn't available here.
pub fn show_toast(spec: ToastSpec, place: Placement) -> bool {
    #[cfg(windows)]
    {
        toast::show(spec, place)
    }
    #[cfg(not(windows))]
    {
        let _ = (spec, place);
        false
    }
}

/// Which moment of the animation [`render_toast_png`] draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Moment {
    /// `ms` after the pop-in started.
    Pop(f32),
    /// `ms` after the fade-out started.
    Leave(f32),
}

/// Draws one frame of the pop-up offscreen over a solid `background`, for
/// the side-by-side check against the web version. Returns
/// (width, height, RGBA pixels). Windows only.
#[cfg(windows)]
pub fn render_toast_rgba(
    spec: &ToastSpec,
    moment: Moment,
    scale: f32,
    background: [u8; 3],
) -> Result<(u32, u32, Vec<u8>), String> {
    toast::render_rgba(spec, moment, scale, background).map_err(|e| e.to_string())
}

// ── Desktop lyrics ──────────────────────────────────────────────────────

/// One synced lyric line (already cleaned for display; "" = a gap).
#[derive(Debug, Clone, PartialEq)]
pub struct LyricLine {
    pub time_ms: f64,
    pub text: String,
}

/// The theme's desktop-lyrics style (`[lyrics] style`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyricsStyle {
    /// Lines travel up.
    Rise,
    /// Plain swap.
    Static,
    /// The line fills with light from left to right.
    Karaoke,
}

/// Where the lines sit in the lyrics box (`[lyrics] position`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyricsAlign {
    Top,
    Center,
    Bottom,
}

/// How the lyrics look; mirrors the web page's CSS variables.
#[derive(Debug, Clone, PartialEq)]
pub struct LyricsLook {
    pub style: LyricsStyle,
    pub align: LyricsAlign,
    /// The theme's lyrics font ("Bricolage Grotesque"...).
    pub font: String,
    /// `--lyrics-size` in CSS px (the theme's `font.lyrics_size`).
    pub size: f32,
    /// `--c1` / `--c2`.
    pub colors: [[u8; 3]; 2],
}

/// The song clock, exactly as the hub reports it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LyricsClock {
    /// Position when reported, with the per-song lyrics offset added.
    pub position_ms: f64,
    /// When it was reported (Unix ms, wall clock).
    pub reported_at_ms: f64,
    pub rate: f64,
    pub playing: bool,
    /// Song length, if known (the position holds there, like the page).
    pub duration_ms: Option<f64>,
}

/// The lyrics window: top-left in physical pixels, size in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LyricsBox {
    pub x: i32,
    pub y: i32,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

/// Everything the native desktop lyrics need; send it whenever any part
/// changes (sending the same state again is cheap and changes nothing).
#[derive(Debug, Clone, PartialEq)]
pub struct LyricsState {
    /// The lyrics gate wants the window on screen.
    pub shown: bool,
    pub lines: Arc<[LyricLine]>,
    pub clock: LyricsClock,
    pub look: LyricsLook,
    pub place: LyricsBox,
}

/// Updates the native desktop lyrics. Safe from any thread; returns at once.
/// Returns false when native drawing isn't available (use the web window).
pub fn set_lyrics(state: LyricsState) -> bool {
    #[cfg(windows)]
    {
        lyrics::set(state)
    }
    #[cfg(not(windows))]
    {
        let _ = state;
        false
    }
}

/// Hides the native desktop lyrics, if they're up (the web window takes over).
pub fn hide_lyrics() {
    #[cfg(windows)]
    lyrics::hide();
}

/// False once native lyrics failed here; the app should use its web window.
pub fn lyrics_available() -> bool {
    #[cfg(windows)]
    {
        lyrics::available()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Which moment of a line change [`render_lyrics_rgba`] draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LyricsMoment {
    /// `ms` into the new line's entrance.
    Enter(f32),
    /// `ms` into the old line's exit (only the leaving line is drawn).
    Leave(f32),
    /// Karaoke fill at 0..1 of the line (settled).
    Fill(f32),
}

/// Draws the current line (+ next) offscreen over a solid `background`,
/// for the side-by-side check against the web page. `size` is the box in
/// logical px. Returns (width, height, RGBA). Windows only.
#[cfg(windows)]
pub fn render_lyrics_rgba(
    now: &str,
    next: Option<&str>,
    look: &LyricsLook,
    size: (f32, f32),
    scale: f32,
    moment: LyricsMoment,
    background: [u8; 3],
) -> Result<(u32, u32, Vec<u8>), String> {
    lyrics::render_rgba(now, next, look, size, scale, moment, background).map_err(|e| e.to_string())
}

// ── Desktop scene (work in progress) ────────────────────────────────────

/// Which wallpaper the scene shows (`stageWallpaper`); only the ones
/// drawn natively so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneWallpaper {
    /// "art": the album art, moving.
    Art,
    /// "cover": the cover, still, centred.
    Cover,
    /// Sheer silk folding around a hole, the cover showing through.
    Silk,
    /// The cover under running water (the pointer wipes it).
    Water,
    /// The cover behind frosted glass.
    Frost,
    /// The cover as flipping tiles.
    Mosaic,
    /// The cover as moving print dots.
    Halftone,
    /// Soft dots over the cover, waves on the kick.
    Dots,
    /// The cover drifting slowly, smoke in the song's colours.
    Living,
    /// Silk sheets and snow over the cover.
    Aurora,
    /// The cover typed out in text characters.
    Ascii,
}

/// The scene window: one screen's work area, physical px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneBox {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

/// Everything the native scene shows.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneState {
    pub shown: bool,
    /// Another window covers most of it: stand still (no motion, no frames).
    pub frozen: bool,
    pub wallpaper: SceneWallpaper,
    /// `--c1`, `--c2`, `--c3`.
    pub palette: [[u8; 3]; 3],
    /// The cover (JPEG/PNG bytes).
    pub art: Option<Arc<[u8]>>,
    pub place: SceneBox,
}

/// Draws the scene `t` seconds into its motion, offscreen, for the
/// side-by-side check. Returns (width, height, RGBA). Windows only.
#[cfg(windows)]
pub fn render_scene_rgba(state: &SceneState, t: f64) -> Result<(u32, u32, Vec<u8>), String> {
    scene::render_rgba(state, t, None).map_err(|e| e.to_string())
}

/// Same, `kick_since` seconds after a kick drum hit (check renders).
#[cfg(windows)]
#[doc(hidden)]
pub fn render_scene_rgba_kick(
    state: &SceneState,
    t: f64,
    kick_since: f32,
) -> Result<(u32, u32, Vec<u8>), String> {
    scene::render_rgba(state, t, Some(kick_since)).map_err(|e| e.to_string())
}

/// What happened in the native scene window, for the app to act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneAction {
    /// Closed from the taskbar or Alt+F4: turn the scene off.
    Close,
    /// Native drawing failed: use the web scene.
    Failed,
}

/// Shows / updates the native scene. Safe from any thread; returns at once.
/// False when native drawing isn't available (use the web scene).
pub fn set_scene(state: SceneState) -> bool {
    #[cfg(windows)]
    {
        scene::set(state)
    }
    #[cfg(not(windows))]
    {
        let _ = state;
        false
    }
}

/// A kick drum hit (strength 0..1): the moving wallpapers answer it. Cheap;
/// ignored when nothing listens.
pub fn scene_kick(strength: f32) {
    #[cfg(windows)]
    scene::kick(strength);
    #[cfg(not(windows))]
    let _ = strength;
}

/// Hides the native scene, if it's up.
pub fn hide_scene() {
    #[cfg(windows)]
    scene::hide();
}

/// False once the native scene failed here.
pub fn scene_available() -> bool {
    #[cfg(windows)]
    {
        scene::available()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Where the scene window's actions go (set once by the app).
pub fn on_scene_action(f: impl Fn(SceneAction) + Send + Sync + 'static) {
    #[cfg(windows)]
    scene::on_action(std::sync::Arc::new(f));
    #[cfg(not(windows))]
    let _ = f;
}

/// The native scene window's handle (HWND as isize) while it exists, for
/// the app's "is it covered" check.
pub fn scene_window() -> Option<isize> {
    #[cfg(windows)]
    {
        scene::window_handle()
    }
    #[cfg(not(windows))]
    {
        None
    }
}
