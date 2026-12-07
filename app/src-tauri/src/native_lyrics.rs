//! Native desktop lyrics (beta, Settings → Lyrics): the same lines drawn
//! without a browser (`native_ui`), when the Theme desktop look is chosen.
//!
//! ```text
//!  lyrics gate ─apply()─► native_lyrics::send(app, shown)
//!                           gathers lines + clock + theme + spot ─► native_ui::set_lyrics
//! ```
//! The gate stays the one place that decides *whether* lyrics show; this only
//! decides *which* window draws them. Move mode and the scene looks (Stars,
//! Rain...) keep the web window.

use std::sync::Arc;

use tauri::{AppHandle, Manager};

use crate::hub::Shared;
use crate::lyrics_service::LyricsService;
use crate::theme_service::ThemeService;

/// The switch is on and the native window can draw the chosen look. In game
/// mode always: the Theme look without a browser is the light one.
pub fn wanted(app: &AppHandle) -> bool {
    let s = crate::current_settings(app);
    (crate::game_mode::is_active() || (s.native_lyrics && s.desktop_lyrics_style == "theme"))
        && !crate::lyrics_gate::MOVING.load(std::sync::atomic::Ordering::Relaxed)
        && native_ui::lyrics_available()
}

/// Sends the current lyrics to the native window (`shown` = the gate wants
/// them on screen). False if native drawing isn't available.
pub fn send(app: &AppHandle, shown: bool) -> bool {
    let settings = crate::current_settings(app);
    let view = app
        .try_state::<Arc<LyricsService>>()
        .map(|l| l.view())
        .filter(|v| v.status == "synced");
    let offset = view.as_ref().map_or(0.0, |v| v.offset_ms as f64);
    let lines: Arc<[native_ui::LyricLine]> = view
        .map(|v| {
            v.lines
                .into_iter()
                .map(|l| native_ui::LyricLine {
                    time_ms: l.time_ms,
                    text: if settings.clean_lyrics {
                        crate::explicit::clean(&l.text)
                    } else {
                        l.text
                    },
                })
                .collect()
        })
        .unwrap_or_else(|| Arc::from(Vec::new()));

    let (playback, duration) = app
        .try_state::<Arc<Shared>>()
        .and_then(|s| {
            s.snapshot.lock().ok().map(|snap| {
                (
                    snap.playback.clone(),
                    snap.track.as_ref().and_then(|t| t.duration_ms),
                )
            })
        })
        .unwrap_or_default();
    let p = crate::hub::heard_playback(app, playback);
    let clock = native_ui::LyricsClock {
        position_ms: p.position_ms + offset,
        reported_at_ms: p.reported_at_ms,
        rate: p.rate,
        playing: p.status == "playing",
        duration_ms: duration,
    };

    let theme = crate::shown_theme(app, app.state::<Arc<ThemeService>>().current());
    let (colors, _) = crate::osd::colors_and_art(app);
    let look = native_ui::LyricsLook {
        style: match theme.lyrics.style {
            themes::LyricsStyle::Rise => native_ui::LyricsStyle::Rise,
            // Game mode: the karaoke fill draws frames all line long; Rise
            // moves only when the line changes.
            themes::LyricsStyle::Karaoke if crate::game_mode::is_active() => {
                native_ui::LyricsStyle::Rise
            }
            themes::LyricsStyle::Karaoke => native_ui::LyricsStyle::Karaoke,
            themes::LyricsStyle::Static => native_ui::LyricsStyle::Static,
        },
        align: match theme.lyrics.position {
            themes::LyricsPosition::TopCenter => native_ui::LyricsAlign::Top,
            themes::LyricsPosition::Center => native_ui::LyricsAlign::Center,
            themes::LyricsPosition::BottomCenter => native_ui::LyricsAlign::Bottom,
        },
        font: theme.font.lyrics_family.clone(),
        size: theme.font.lyrics_size as f32,
        colors,
    };

    let Some(place) = place(app) else {
        return false;
    };
    native_ui::set_lyrics(native_ui::LyricsState {
        shown,
        lines,
        clock,
        look,
        place,
    })
}

/// Same box and spot as the web lyrics window.
fn place(app: &AppHandle) -> Option<native_ui::LyricsBox> {
    let monitor = app.primary_monitor().ok().flatten()?;
    let scale = monitor.scale_factor();
    let (w, h) = crate::lyrics_box(app);
    let size = tauri::PhysicalSize::new((w * scale).round() as u32, (h * scale).round() as u32);
    let (x, y) = crate::lyrics_spot(app, size)?;
    Some(native_ui::LyricsBox {
        x,
        y,
        width: w as f32,
        height: h as f32,
        scale: scale as f32,
    })
}
