//! What our app windows (Settings, the player, the small cards) are made of:
//! Windows' blur, or liquid glass (Settings → Themes → Window look).
//!
//! ```text
//!  "blur"    Windows' Acrylic, its corners and shadow
//!  "liquid"  native_ui::glass under the page: it bends what's behind the
//!            window at its rim. The page rounds its own corners.
//! ```
//! If this Windows can't draw the glass, every window goes back to the blur
//! and the pages are told ("window-look").

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::utils::config::WindowEffectsConfig;
use tauri::window::Effect;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::settings::Settings;

#[derive(Clone, Debug, Default, PartialEq)]
struct Wanted {
    liquid: bool,
    see: f64,
    album: bool,
    /// The player draws its own shape: no pane there.
    shaped_player: bool,
}

impl From<&Settings> for Wanted {
    fn from(s: &Settings) -> Self {
        Self {
            liquid: s.window_look == "liquid",
            see: s.glass_see,
            album: s.glass_tint == "album",
            shaped_player: crate::player_shaped(&s.player_style),
        }
    }
}

pub struct Liquid {
    /// Kept here: windows get new settings before those are stored.
    wanted: Mutex<Wanted>,
    #[cfg(windows)]
    panes: Mutex<HashMap<String, (isize, native_ui::glass::Glass)>>,
    /// It didn't work on this PC: the blur until the next start.
    failed: AtomicBool,
}

impl Liquid {
    pub fn new(s: &Settings) -> Self {
        Self {
            wanted: Mutex::new(s.into()),
            #[cfg(windows)]
            panes: Mutex::default(),
            failed: AtomicBool::new(false),
        }
    }
}

/// What the pages draw over the glass.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Look {
    liquid: bool,
    /// 0 (nearly solid) to 1 (clear).
    see: f64,
    /// Tinted with the album's colours.
    album: bool,
    /// Picked, but this PC can't.
    failed: bool,
}

fn wanted(app: &AppHandle) -> Wanted {
    app.try_state::<Liquid>()
        .and_then(|l| l.wanted.lock().map(|w| w.clone()).ok())
        .unwrap_or_default()
}

fn look(app: &AppHandle) -> Look {
    let want = wanted(app);
    let failed = !cfg!(windows)
        || app
            .try_state::<Liquid>()
            .is_none_or(|l| l.failed.load(Relaxed));
    Look {
        liquid: want.liquid && !failed,
        see: want.see,
        album: want.album,
        failed: want.liquid && failed,
    }
}

#[tauri::command]
pub fn window_look(app: AppHandle) -> Look {
    look(&app)
}

/// Settings changed: every open window gets its look, the pages theirs.
pub fn apply(app: &AppHandle, s: &Settings) {
    let Some(state) = app.try_state::<Liquid>() else {
        return;
    };
    let want = Wanted::from(s);
    if let Ok(mut w) = state.wanted.lock() {
        if *w == want {
            return;
        }
        *w = want;
    }
    dress_all(app);
}

fn dress_all(app: &AppHandle) {
    for label in [
        crate::PLAYER,
        crate::SETTINGS,
        crate::update::POPUP,
        crate::update::WHATS_NEW,
        crate::support::SUPPORT,
    ] {
        if let Some(w) = app.get_webview_window(label)
            && let Err(e) = dress(&w)
        {
            tracing::warn!("window look ({label}): {e}");
        }
    }
    let _ = app.emit("window-look", look(app));
}

/// Gives one window its background.
pub fn dress(w: &WebviewWindow) -> tauri::Result<()> {
    let app = w.app_handle();
    let label = w.label();
    let look = look(app);
    let clear = label == crate::PLAYER && wanted(app).shaped_player;
    let glass = look.liquid && !clear;
    let size = w.inner_size()?;
    let was_glass = set_pane(w, glass.then_some(look.see));
    if clear || glass {
        if clear || !was_glass {
            w.set_effects(None)?;
            w.set_shadow(false)?;
        }
    } else {
        w.set_effects(WindowEffectsConfig {
            effects: vec![Effect::Acrylic],
            ..Default::default()
        })?;
        w.set_shadow(true)?;
    }
    // Windows' shadow brings an invisible border: with or without it, the
    // page keeps its size.
    if w.inner_size()? != size {
        w.set_size(size)?;
    }
    Ok(())
}

/// How the glass bends and blurs. Windows with a lot to read blur more, so
/// text behind them never competes.
#[cfg(windows)]
fn glass_look(label: &str, see: f64) -> native_ui::glass::GlassLook {
    let big = label != crate::PLAYER;
    native_ui::glass::GlassLook {
        // The pages' --pane-radius.
        radius: 28.0,
        bend: if big { 44.0 } else { 34.0 },
        band: if big { 30.0 } else { 24.0 },
        blur: if big { 6.0 } else { 3.0 } + 9.0 * (1.0 - see as f32),
        saturation: 1.25,
    }
}

/// Glass under the window (`see`) or none. Returns whether it had some.
#[cfg(windows)]
fn set_pane(w: &WebviewWindow, see: Option<f64>) -> bool {
    let app = w.app_handle();
    let (Some(state), Ok(hwnd)) = (app.try_state::<Liquid>(), w.hwnd()) else {
        return false;
    };
    let hwnd = hwnd.0 as isize;
    let label = w.label().to_string();
    let Ok(mut panes) = state.panes.lock() else {
        return false;
    };
    // The same label can be a new window by now.
    let had = panes.get(&label).is_some_and(|(h, _)| *h == hwnd);
    let Some(see) = see else {
        panes.remove(&label);
        return had;
    };
    let look = glass_look(&label, see);
    if let Some((_, glass)) = panes.get(&label).filter(|_| had) {
        glass.set_look(look);
        return true;
    }
    let paused =
        Arc::new(|| crate::game_mode::is_active() || overlay::fullscreen_screen().is_some());
    let back = app.clone();
    let glass = native_ui::glass::Glass::attach(hwnd, look, paused, move |why| {
        tracing::warn!("liquid glass: {why}; back to Windows' blur");
        if let Some(l) = back.try_state::<Liquid>() {
            l.failed.store(true, Relaxed);
        }
        let app = back.clone();
        let _ = back.run_on_main_thread(move || dress_all(&app));
    });
    match glass {
        Some(glass) => {
            panes.insert(label.clone(), (hwnd, glass));
            let app = app.clone();
            w.on_window_event(move |e| {
                if matches!(e, tauri::WindowEvent::Destroyed)
                    && let Some(state) = app.try_state::<Liquid>()
                    && let Ok(mut panes) = state.panes.lock()
                    && panes.get(&label).is_some_and(|(h, _)| *h == hwnd)
                {
                    panes.remove(&label);
                }
            });
        }
        None => state.failed.store(true, Relaxed),
    }
    false
}

#[cfg(not(windows))]
fn set_pane(_w: &WebviewWindow, _see: Option<f64>) -> bool {
    false
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn clearer_glass_blurs_less_and_big_windows_more() {
        let (solid, clear) = (glass_look("settings", 0.0), glass_look("settings", 1.0));
        assert_eq!((solid.blur, clear.blur), (15.0, 6.0));
        assert!(glass_look(crate::PLAYER, 0.5).blur < glass_look("settings", 0.5).blur);
    }
}
