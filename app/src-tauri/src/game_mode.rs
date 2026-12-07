//! Game mode: while a full-screen game is in front, Glowtune goes light so
//! the game gets the CPU and GPU. The music keeps playing.
//!
//! ```text
//!  every 2 s while music plays (or game mode is on):
//!    full-screen window in front, not a browser / video player? ─► game ─┐
//!  tray "Game mode" / Ctrl+Alt+G / Settings button ── by hand ───────────┼─► on / off
//!  Settings → Game mode → "Turn on by itself" (on by default) ───────────┘     │
//!      ┌───────────────────────────────────────────────────────────────────────┘
//!      ├─► edge glow: 30 fps, no particles           (theme_service::overlay_config)
//!      ├─► desktop lyrics: drawn natively, calm look (native_lyrics, lyrics page)
//!      └─► tray check mark, "game-mode" event, a note when switched by hand
//! ```
//! Switched on by hand, it stays on until it's switched off or the game ends;
//! switched off by hand during a game, it stays off for that game. A quick
//! Alt-Tab doesn't flip it: it goes off only after the game has been away
//! for a few seconds.
//!
//! The automatic switch shows no note over the game (nothing pops up over a
//! game uninvited); the first time ever it explains itself once the game is
//! gone.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use tauri::menu::CheckMenuItem;
use tauri::{AppHandle, Emitter, Manager};

use crate::osd::{self, Toast};

/// How often to look for a game in front.
const CHECK_EVERY: Duration = Duration::from_secs(2);
/// How long the game must be away before it counts as gone (Alt-Tab).
const GONE_AFTER: Duration = Duration::from_secs(4);
/// The edge glow's frame cap while game mode is on.
pub const GLOW_FPS: u32 = 30;
/// Full-screen programs that aren't games: browsers and video players.
const NOT_GAMES: [&str; 17] = [
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "arc.exe",
    "zen.exe",
    "vlc.exe",
    "mpv.exe",
    "mpc-hc64.exe",
    "mpc-be64.exe",
    "potplayermini64.exe",
    "wmplayer.exe",
    "microsoft.media.player.exe",
    "spotify.exe",
    "applicationframehost.exe",
];

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The tray's check mark.
static TRAY_ITEM: Mutex<Option<CheckMenuItem<tauri::Wry>>> = Mutex::new(None);

/// True while game mode is on.
pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

enum Msg {
    Playing(bool),
    /// By hand: Some(on), or None = flip.
    Set(Option<bool>),
    /// The "by itself" setting changed.
    Changed,
}

pub struct GameMode {
    tx: Sender<Msg>,
}

impl GameMode {
    pub fn start(app: AppHandle) -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("glowtune-game-mode".into())
            .spawn(move || {
                let mut mode = Mode::default();
                let mut playing = false;
                loop {
                    // Look only while something could need it: music playing,
                    // or game mode on (to notice the game closing).
                    let msg = if playing || mode.on {
                        match rx.recv_timeout(CHECK_EVERY) {
                            Ok(m) => Some(m),
                            Err(RecvTimeoutError::Timeout) => None,
                            Err(RecvTimeoutError::Disconnected) => return,
                        }
                    } else {
                        match rx.recv() {
                            Ok(m) => Some(m),
                            Err(_) => return,
                        }
                    };
                    let auto = crate::current_settings(&app).game_mode_auto;
                    let change = match msg {
                        Some(Msg::Set(on)) => {
                            let on = on.unwrap_or(!mode.on);
                            mode.by_hand(on).map(|on| (on, true))
                        }
                        Some(Msg::Playing(p)) => {
                            playing = p;
                            mode.update(auto, game_in_front(), Instant::now())
                                .map(|on| (on, false))
                        }
                        Some(Msg::Changed) | None => mode
                            .update(auto, game_in_front(), Instant::now())
                            .map(|on| (on, false)),
                    };
                    if let Some((on, by_hand)) = change {
                        apply(&app, on, by_hand);
                    }
                }
            })
            .expect("spawn game mode");
        Self { tx }
    }

    pub fn playing(&self, playing: bool) {
        let _ = self.tx.send(Msg::Playing(playing));
    }

    /// The setting changed: look again now.
    pub fn changed(&self) {
        let _ = self.tx.send(Msg::Changed);
    }
}

/// Tray, hotkey: flips game mode.
pub fn toggle(app: &AppHandle) {
    if let Some(g) = app.try_state::<GameMode>() {
        let _ = g.tx.send(Msg::Set(None));
    }
}

/// The tray builds its check mark once.
pub fn set_tray_item(item: CheckMenuItem<tauri::Wry>) {
    let _ = item.set_checked(is_active());
    if let Ok(mut slot) = TRAY_ITEM.lock() {
        *slot = Some(item);
    }
}

/// Settings → Game mode: whether it's on right now.
#[tauri::command]
pub fn game_mode() -> bool {
    is_active()
}

/// Settings → Game mode → "Turn on now" / "Turn off now".
#[tauri::command]
pub fn set_game_mode(on: bool, app: AppHandle) {
    if let Some(g) = app.try_state::<GameMode>() {
        let _ = g.tx.send(Msg::Set(Some(on)));
    }
}

/// On / off, and the facts behind it. Kept apart from the thread for tests.
#[derive(Default)]
struct Mode {
    /// A game is in front (allowing for quick Alt-Tabs).
    game: bool,
    /// When a game was last seen in front.
    seen: Option<Instant>,
    /// Chosen by hand; cleared when the game ends.
    manual: Option<bool>,
    on: bool,
}

impl Mode {
    /// A new look at the screen. Returns the new state if it changed.
    fn update(&mut self, auto: bool, game_now: bool, now: Instant) -> Option<bool> {
        if game_now {
            self.seen = Some(now);
        }
        let game = game_now
            || (self.game
                && self
                    .seen
                    .is_some_and(|t| now.duration_since(t) < GONE_AFTER));
        if self.game && !game {
            // The game is over: back to automatic.
            self.manual = None;
        }
        self.game = game;
        self.set(self.manual.unwrap_or(auto && game))
    }

    fn by_hand(&mut self, on: bool) -> Option<bool> {
        self.manual = Some(on);
        self.set(on)
    }

    fn set(&mut self, on: bool) -> Option<bool> {
        (self.on != on).then(|| {
            self.on = on;
            on
        })
    }
}

/// A full-screen window is in front and it's not a browser or video player.
fn game_in_front() -> bool {
    if overlay::fullscreen_screen().is_none() {
        return false;
    }
    let Some((path, _)) = crate::foreground::window() else {
        // Can't read the program (an elevated game, say): still full screen.
        return true;
    };
    let exe = path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    !NOT_GAMES.contains(&exe.as_str())
}

fn apply(app: &AppHandle, on: bool, by_hand: bool) {
    ACTIVE.store(on, Ordering::Relaxed);
    tracing::info!(
        "game mode {} ({})",
        if on { "on" } else { "off" },
        if by_hand { "by hand" } else { "by itself" }
    );
    // The glow's frame cap and particles.
    let settings = crate::current_settings(app);
    if let Some(overlay) = app
        .try_state::<std::sync::Arc<crate::hub::Shared>>()
        .and_then(|s| s.overlay.clone())
    {
        let theme = app
            .state::<std::sync::Arc<crate::theme_service::ThemeService>>()
            .current();
        overlay.set_config(crate::theme_service::overlay_config(&theme, &settings));
    }
    // Desktop lyrics: native and calm, or back to the chosen look.
    if let Some(gate) = app.try_state::<crate::lyrics_gate::LyricsGate>() {
        gate.changed();
    }
    if let Ok(item) = TRAY_ITEM.lock()
        && let Some(item) = item.as_ref()
    {
        let _ = item.set_checked(on);
    }
    let _ = app.emit("game-mode", on);
    if by_hand {
        let text = if on {
            "Game mode on: lighter glow and lyrics"
        } else {
            "Game mode off"
        };
        osd::show(app, Toast::new("game", text));
    } else if !on && !settings.hints_seen.iter().any(|r| r == "game_mode") {
        // The first time it switched by itself: say so, now the game is gone.
        osd::show(
            app,
            Toast::new(
                "game",
                "Game mode kept Glowtune light during your game. Change it in Settings → Game mode.",
            ),
        );
        crate::update_settings(app, |s| {
            if !s.hints_seen.iter().any(|r| r == "game_mode") {
                s.hints_seen.push("game_mode".into());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `secs` seconds after a fixed start.
    fn at(start: Instant, secs: f64) -> Instant {
        start + Duration::from_secs_f64(secs)
    }

    #[test]
    fn follows_the_game_by_itself() {
        let t = Instant::now();
        let mut m = Mode::default();
        assert_eq!(m.update(true, false, at(t, 0.0)), None);
        assert_eq!(m.update(true, true, at(t, 2.0)), Some(true));
        // A quick Alt-Tab doesn't flip it, however many looks happen meanwhile
        // (song changes and settings saves look too).
        for i in 0..20 {
            assert_eq!(m.update(true, false, at(t, 2.1 + i as f64 * 0.1)), None);
        }
        assert_eq!(m.update(true, true, at(t, 4.5)), None);
        // Away for 4 s: off.
        assert_eq!(m.update(true, false, at(t, 6.5)), None);
        assert_eq!(m.update(true, false, at(t, 8.6)), Some(false));
    }

    #[test]
    fn automatic_switch_off_means_only_by_hand() {
        let t = Instant::now();
        let mut m = Mode::default();
        assert_eq!(m.update(false, true, at(t, 0.0)), None);
        assert_eq!(m.by_hand(true), Some(true));
        assert_eq!(m.update(false, true, at(t, 2.0)), None);
        // The game ends: back to automatic, which is off.
        assert_eq!(m.update(false, false, at(t, 4.0)), None);
        assert_eq!(m.update(false, false, at(t, 6.1)), Some(false));
    }

    #[test]
    fn off_by_hand_lasts_for_that_game() {
        let t = Instant::now();
        let mut m = Mode::default();
        assert_eq!(m.update(true, true, at(t, 0.0)), Some(true));
        assert_eq!(m.by_hand(false), Some(false));
        assert_eq!(m.update(true, true, at(t, 2.0)), None);
        assert_eq!(m.update(true, false, at(t, 7.0)), None);
        // The next game turns it on again.
        assert_eq!(m.update(true, true, at(t, 20.0)), Some(true));
    }

    #[test]
    fn on_by_hand_without_a_game_stays_on() {
        let t = Instant::now();
        let mut m = Mode::default();
        assert_eq!(m.by_hand(true), Some(true));
        assert_eq!(m.update(true, false, at(t, 2.0)), None);
        assert_eq!(m.update(false, false, at(t, 4.0)), None);
        assert!(m.on);
    }
}
