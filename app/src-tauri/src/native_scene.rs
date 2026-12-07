//! Native desktop scene (beta preview, Settings → Desktop scene): the scene
//! drawn without a browser (`native_ui`). Slice 1 so far: the wall (Album
//! art / Cover wallpapers). Anything it can't draw yet uses the web scene.
//!
//! ```text
//!  stage::show ──wanted?──► native_ui::set_scene(…)      (no web scene window)
//!  stage gate (1 s, and on window changes / song changes)
//!       └─ coverage of the native window ─► frozen = covered ≥ 85 %
//! ```

use std::sync::Arc;

use tauri::{AppHandle, Manager};

use crate::hub::Shared;

/// The switch is on and the native scene can draw what's chosen.
pub fn wanted(app: &AppHandle) -> bool {
    wanted_for(&crate::current_settings(app))
}

/// Same, for settings that may not be stored yet (they're being applied).
pub fn wanted_for(s: &crate::settings::Settings) -> bool {
    s.native_scene
        && s.stage_enabled
        // One screen only for now (the web scene does "all screens").
        && s.stage_monitor != "*"
        // As your wallpaper is the web scene only (it has its own styles).
        && s.stage_layer != "wallpaper"
        && matches!(s.stage_wallpaper.as_str(), "art" | "cover")
        && native_ui::scene_available()
}

/// Sends the scene's current look; `frozen` = mostly covered.
pub fn send(app: &AppHandle, frozen: bool) -> bool {
    send_for(app, &crate::current_settings(app), frozen)
}

/// Same, with the given settings.
pub fn send_for(app: &AppHandle, s: &crate::settings::Settings, frozen: bool) -> bool {
    let Some(place) = place(app, &s.stage_monitor) else {
        return false;
    };
    let (colors, art) = palette_and_art(app);
    native_ui::set_scene(native_ui::SceneState {
        shown: true,
        frozen,
        wallpaper: if s.stage_wallpaper == "cover" {
            native_ui::SceneWallpaper::Cover
        } else {
            native_ui::SceneWallpaper::Art
        },
        palette: colors,
        art,
        place,
    })
}

/// The chosen screen's work area (physical px), like the web scene.
fn place(app: &AppHandle, monitor: &str) -> Option<native_ui::SceneBox> {
    let monitors = app.available_monitors().ok()?;
    let primary = app.primary_monitor().ok().flatten();
    let m = monitors
        .iter()
        .find(|m| !monitor.is_empty() && m.name().map(String::as_str) == Some(monitor))
        .or(primary.as_ref())?;
    let area = m.work_area();
    Some(native_ui::SceneBox {
        x: area.position.x,
        y: area.position.y,
        width: area.size.width,
        height: area.size.height,
        scale: m.scale_factor() as f32,
    })
}

/// `--c1..--c3` (yours, the theme's, else the album's) and the cover bytes.
fn palette_and_art(app: &AppHandle) -> ([[u8; 3]; 3], Option<Arc<[u8]>>) {
    let (two, art) = crate::osd::colors_and_art(app);
    // `--c3` = palette[2] ?? palette[1] ?? palette[0], like the page.
    let third = app
        .try_state::<Arc<Shared>>()
        .and_then(|shared| {
            let user = shared.user_palette.lock().ok().and_then(|u| u.clone());
            let fixed = shared.fixed_palette.lock().ok().and_then(|f| f.clone());
            let album = shared
                .snapshot
                .lock()
                .ok()
                .and_then(|s| s.track.as_ref().map(|t| t.palette.clone()))
                .map(|p| {
                    p.iter()
                        .filter_map(|h| crate::osd::hex(h))
                        .collect::<Vec<_>>()
                });
            let list = user
                .filter(|p| !p.is_empty())
                .or(fixed.filter(|p| !p.is_empty()))
                .or(album.filter(|p| !p.is_empty()))?;
            list.get(2).or(list.get(1)).or(list.first()).copied()
        })
        // The default palette has two colours: --c3 = --c2.
        .unwrap_or(two[1]);
    ([two[0], two[1], third], art)
}
