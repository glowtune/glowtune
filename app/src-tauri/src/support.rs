//! The support card (route `/support`): a small corner card on each start of
//! Glowtune asking for a coffee or a star, until "Don't show this again".
//! It never shows on a new install's first start, over a full-screen game,
//! or on top of the intro, What's new or update cards: it waits for them.

use std::time::Duration;

use tauri::{AppHandle, Manager};

/// The window's label.
pub(crate) const SUPPORT: &str = "support";
const SIZE: (f64, f64) = (400.0, 262.0);
/// After the What's new card has had its turn (`update::whats_new_on_start`).
const AFTER: Duration = Duration::from_secs(8);
const RETRY: Duration = Duration::from_secs(5);

/// At start: the card, once the screen is free.
pub fn on_start(app: &AppHandle, had_settings: bool) {
    if !had_settings || crate::current_settings(app).support_off {
        return;
    }
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("glowtune-support".into())
        .spawn(move || {
            std::thread::sleep(AFTER);
            while overlay::fullscreen_screen().is_some()
                || crate::welcome::is_open(&app)
                || app.get_webview_window(crate::update::WHATS_NEW).is_some()
                || app.get_webview_window(crate::update::POPUP).is_some()
            {
                std::thread::sleep(RETRY);
            }
            if let Err(e) =
                crate::update::corner_card(&app, SUPPORT, "/support", "Support Glowtune", SIZE)
            {
                tracing::warn!("support card: {e}");
            }
        });
}

pub fn close(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(SUPPORT) {
        let _ = w.close();
    }
}

/// The card's close button (unlocked after its countdown).
#[tauri::command]
pub fn close_support(app: AppHandle) {
    close(&app);
}

/// "Don't show this again".
#[tauri::command]
pub async fn support_never(app: AppHandle) {
    crate::update_settings(&app, |s| s.support_off = true);
    close(&app);
}
