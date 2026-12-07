//! The welcome intro and hands-on tutorial (route `/welcome`): a full-screen
//! window shown once on the first start of a Glowtune that has it, and again
//! from Settings → About → "Replay the intro".
//!
//! The tutorial only *shows* the features on a made-up desktop; what the
//! person switched on there (desktop scene, lyrics, edge glow, a theme) is
//! applied for real when they press "Start listening". It never switches
//! anything off. The music step is real: it opens the real service window
//! and waits for a song to play in any app.

use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// The window's label.
pub const WELCOME: &str = "welcome";
/// Let the app settle before the intro takes the screen.
const ON_START_AFTER: Duration = Duration::from_millis(1500);
/// While a full-screen game is in front, look again this often.
const COVERED_RETRY: Duration = Duration::from_secs(5);
/// Themes the tutorial offers (bundled ones).
const THEMES: [&str; 3] = ["midnight-glass", "aurora", "ember"];

/// True while the intro is open (the desktop lyrics stay out of its way).
pub fn is_open(app: &AppHandle) -> bool {
    app.get_webview_window(WELCOME).is_some()
}

/// Opens the intro full screen, or brings it back to the front.
pub fn show(app: &AppHandle) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window(WELCOME) {
        w.unminimize()?;
        w.show()?;
        return w.set_focus();
    }
    WebviewWindowBuilder::new(app, WELCOME, WebviewUrl::App("/welcome".into()))
        .title("Welcome to Glowtune")
        .fullscreen(true)
        .decorations(false)
        .always_on_top(true)
        .focused(true)
        .build()?;
    Ok(())
}

/// At start: the intro once, for new installs only, never over a full-screen
/// game. Remembered as seen once it is on screen; closing it early is fine
/// (Settings → About brings it back). People who used Glowtune before the
/// intro existed don't get it on their own (the developer, 2026-11-28): they get the
/// What's new card and can replay it from Settings.
pub fn on_start(app: &AppHandle) {
    match crate::current_settings(app).intro_seen {
        Some(true) => return,
        None => {
            crate::update_settings(app, |s| s.intro_seen = Some(true));
            return;
        }
        Some(false) => {}
    }
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("glowtune-welcome".into())
        .spawn(move || {
            std::thread::sleep(ON_START_AFTER);
            while overlay::fullscreen_screen().is_some() {
                std::thread::sleep(COVERED_RETRY);
            }
            match show(&app) {
                Ok(()) => crate::update_settings(&app, |s| s.intro_seen = Some(true)),
                Err(e) => tracing::warn!("welcome: {e}"),
            }
        });
}

/// What the person switched on in the tutorial.
#[derive(Debug, Default, Deserialize)]
pub struct Choices {
    #[serde(default)]
    scene: bool,
    #[serde(default)]
    lyrics: bool,
    #[serde(default)]
    glow: bool,
    #[serde(default)]
    theme: Option<String>,
}

/// The intro's music just started. If Windows kept a near-silent volume for
/// WebView2 from an earlier crash (the sound effects turn service windows
/// down to a whisper), the intro would be silent: put it back to full.
#[tauri::command]
pub fn welcome_sound(window: tauri::WebviewWindow) {
    #[cfg(windows)]
    {
        let result = window.with_webview(|webview| {
            let mut pid = 0u32;
            // SAFETY: COM call on the webview's own thread, inside with_webview.
            let ok = unsafe {
                webview
                    .controller()
                    .CoreWebView2()
                    .and_then(|core| core.BrowserProcessId(&mut pid))
            };
            if ok.is_ok() && pid != 0 {
                let _ = std::thread::Builder::new()
                    .name("glowtune-welcome-sound".into())
                    .spawn(move || full_volume(pid));
            }
        });
        if let Err(e) = result {
            tracing::warn!("welcome: sound: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = window;
}

/// The audio session shows up a moment after the music starts: look for it
/// for a few seconds.
#[cfg(windows)]
fn full_volume(browser_pid: u32) {
    use audio_engine::sessions;
    if !sessions::init_com() {
        return;
    }
    for _ in 0..16 {
        let tree = sessions::process_tree(browser_pid);
        match sessions::undo_leftover_whisper(&tree) {
            Ok((found, fixed)) if found > 0 => {
                if fixed > 0 {
                    tracing::info!(
                        "welcome: {fixed} audio session(s) were near silent; back to full"
                    );
                }
                return;
            }
            Ok(_) => {}
            Err(e) => {
                tracing::warn!("welcome: sound: {e}");
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Settings → About → "Replay the intro".
#[tauri::command]
pub async fn open_welcome(app: AppHandle) -> Result<(), String> {
    show(&app).map_err(|e| e.to_string())
}

/// "Start listening" (applies the choices) or "Not now" (all false): closes the intro.
#[tauri::command]
pub async fn finish_welcome(choices: Choices, app: AppHandle) -> Result<(), String> {
    tracing::info!("welcome: finished with {choices:?}");
    let theme = choices.theme.filter(|id| THEMES.contains(&id.as_str()));
    crate::update_settings(&app, |s| {
        s.intro_seen = Some(true);
        s.stage_enabled |= choices.scene;
        s.lyrics_on_desktop |= choices.lyrics;
        s.glow_enabled |= choices.glow;
        if theme.is_some() {
            s.use_theme = true;
        }
    });
    if let Some(id) = theme
        && let Err(e) = crate::select_theme(id, app.clone())
    {
        tracing::warn!("welcome: theme: {e}");
    }
    if let Some(w) = app.get_webview_window(WELCOME) {
        w.close().map_err(|e| e.to_string())?;
    }
    // The desktop lyrics stepped aside while the intro was open.
    if let Some(gate) = app.try_state::<crate::lyrics_gate::LyricsGate>() {
        gate.changed();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_default_to_nothing() {
        let c: Choices = serde_json::from_str("{}").unwrap();
        assert!(!c.scene && !c.lyrics && !c.glow && c.theme.is_none());
        let c: Choices = serde_json::from_str(r#"{"glow":true,"theme":"aurora"}"#).unwrap();
        assert!(c.glow && c.theme.as_deref() == Some("aurora"));
    }
}
