//! "Pick up where you left off": Glowtune remembers the last song (title,
//! artist, cover, how far in, which app or service played it), and when
//! nothing plays, Play starts it again: after closing Glowtune, a restart,
//! days later or a crash.
//!
//! ```text
//!  hub: playing on/off ─► resume thread ─► saves last-played.json (+ cover)
//!                          (on pause, on a new song, every 15 s while playing)
//!
//!  Play with nothing playing (player, Ctrl+Alt+Space, "Resume") ─► resume_last:
//!    Spotify app?            start it (it opens on its last song) ─► Play
//!    Glowtune service window still on that song? ─► its own Play (same spot)
//!    else                    find the song in that service ─► play ─► jump to where it was
//! ```

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::hub::Shared;
use crate::services::{self, Service};

/// While playing, save this often (a crash loses at most this much).
const SAVE_EVERY: Duration = Duration::from_secs(15);
/// Jump back to the old spot only if it's at least this far in, and not in
/// the last stretch of the song.
const MIN_SEEK_MS: f64 = 10_000.0;
const END_SLACK_MS: f64 = 10_000.0;
/// How long to wait for the song to start after asking for it.
const START_WAIT: Duration = Duration::from_secs(40);
/// Players that are browsers: a video in a tab isn't "the last song".
const BROWSERS: [&str; 9] = [
    "Brave", "Chrome", "Edge", "Firefox", "Opera", "Vivaldi", "Arc", "Zen", "Browser",
];
/// The cover's fixed key in the art store (served at `<ART_ORIGIN>/<key>`).
const ART_KEY: u64 = 0x6c61_7374_706c_6179; // "lastplay"

/// The last song, as saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastPlayed {
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    /// Friendly player name ("Spotify", "Web player").
    pub source: String,
    /// The Glowtune service window it played in, if any ("spotify").
    #[serde(default)]
    pub service: Option<String>,
    pub position_ms: f64,
    pub duration_ms: Option<f64>,
    /// Unix seconds.
    pub saved_at: u64,
    /// Cover file next to this one ("last-played.jpg"), if saved.
    #[serde(default)]
    pub cover: Option<String>,
}

/// What the player shows when nothing plays.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastView {
    pub title: String,
    pub artist: String,
    /// Where Resume plays it ("Spotify", "YouTube Music"...).
    pub plays_in: String,
    pub art_url: Option<String>,
    pub position_ms: f64,
    pub duration_ms: Option<f64>,
}

enum Msg {
    Playing(bool),
}

pub struct Resume {
    tx: Sender<Msg>,
}

impl Resume {
    pub fn start(app: AppHandle) -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("glowtune-resume".into())
            .spawn(move || {
                let mut playing = false;
                let mut saved: Option<LastPlayed> = None;
                let mut cover_of: Option<(String, String)> = None;
                loop {
                    let msg = if playing {
                        match rx.recv_timeout(SAVE_EVERY) {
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
                    let Some(Msg::Playing(p)) = msg else {
                        save_now(&app, &mut saved, &mut cover_of);
                        continue;
                    };
                    // The pause itself: save the spot it stopped at.
                    playing = p;
                    save_now(&app, &mut saved, &mut cover_of);
                }
            })
            .expect("spawn resume");
        Self { tx }
    }

    pub fn playing(&self, playing: bool) {
        let _ = self.tx.send(Msg::Playing(playing));
    }
}

fn file(app: &AppHandle, name: &str) -> Option<PathBuf> {
    Some(app.path().app_config_dir().ok()?.join(name))
}

pub fn load(app: &AppHandle) -> Option<LastPlayed> {
    serde_json::from_slice(&std::fs::read(file(app, "last-played.json")?).ok()?).ok()
}

/// A player that remembers what's worth resuming (not a browser tab, not an ad).
fn worth_keeping(title: &str, artist: &str, source: &str) -> bool {
    let t = title.trim();
    // No artist: an ad (Spotify free shows "Spotify" / "Advertisement") or
    // something that isn't a song.
    !t.is_empty()
        && !artist.trim().is_empty()
        && !t.eq_ignore_ascii_case("advertisement")
        && !BROWSERS.iter().any(|b| source.contains(b))
}

/// Saves the song playing now (if any and worth it), with its cover.
fn save_now(
    app: &AppHandle,
    saved: &mut Option<LastPlayed>,
    cover_of: &mut Option<(String, String)>,
) {
    let Some(shared) = app.try_state::<Arc<Shared>>() else {
        return;
    };
    let Some((track, playback)) = shared
        .snapshot
        .lock()
        .ok()
        .and_then(|s| s.track.clone().map(|t| (t, s.playback.clone())))
    else {
        return;
    };
    if !worth_keeping(&track.title, &track.artist, &track.source) {
        return;
    }
    let p = crate::hub::heard_playback(app, playback);
    let now = crate::hub::wall_ms(Instant::now());
    let position = if p.status == "playing" {
        p.position_ms + (now - p.reported_at_ms).max(0.0) * p.rate
    } else {
        p.position_ms
    };
    let service = (track.source == "Web player")
        .then(|| services::open_service(app))
        .flatten()
        .map(|s| s.id().to_string());
    let song = format!("{}\u{1f}{}", track.title, track.artist);
    // The cover: once per song, from the art Glowtune already has.
    let mut cover = saved
        .as_ref()
        .filter(|s| format!("{}\u{1f}{}", s.title, s.artist) == song)
        .and_then(|s| s.cover.clone());
    // (Not remembered as tried until a cover was written: right after a song
    // starts, its art often hasn't arrived yet.)
    if cover_of.as_ref().is_none_or(|(s, _)| *s != song) {
        cover = save_cover(app, &shared, track.art_url.as_deref());
        if let Some(name) = &cover {
            *cover_of = Some((song, name.clone()));
        }
    }
    let last = LastPlayed {
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        source: track.source.clone(),
        service,
        position_ms: position.max(0.0),
        duration_ms: track.duration_ms,
        saved_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        cover,
    };
    if saved.as_ref() == Some(&last) {
        return;
    }
    let Some(path) = file(app, "last-played.json") else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    let ok = serde_json::to_vec(&last)
        .ok()
        .is_some_and(|bytes| std::fs::write(&tmp, bytes).is_ok())
        && std::fs::rename(&tmp, &path).is_ok();
    if ok {
        *saved = Some(last);
    }
}

/// Writes the current cover next to the saved song. Returns its file name.
fn save_cover(app: &AppHandle, shared: &Shared, art_url: Option<&str>) -> Option<String> {
    let key = art_url?
        .rsplit('/')
        .next()
        .and_then(|k| u64::from_str_radix(k, 16).ok())?;
    let (bytes, mime) = shared.art.lock().ok()?.get(key)?;
    let name = match mime.as_str() {
        "image/png" => "last-played.png",
        "image/webp" => "last-played.webp",
        _ => "last-played.jpg",
    };
    std::fs::write(file(app, name)?, &bytes).ok()?;
    Some(name.to_string())
}

/// Where Resume plays a saved song.
enum Plan {
    /// The Spotify desktop app: start it, then Play.
    SpotifyApp,
    /// A Glowtune service window.
    Window(Service),
}

fn plan(last: &LastPlayed) -> Plan {
    if let Some(s) = last.service.as_deref().and_then(Service::from_id) {
        return Plan::Window(s);
    }
    let source = last.source.to_lowercase();
    if source.contains("spotify") {
        Plan::SpotifyApp
    } else if source.contains("apple music") || source.contains("itunes") {
        Plan::Window(Service::AppleMusic)
    } else if source.contains("soundcloud") {
        Plan::Window(Service::Soundcloud)
    } else if source.contains("youtube") {
        Plan::Window(Service::YoutubeMusic)
    } else {
        // Another music app (Tidal, foobar...): Spotify in Glowtune finds most songs.
        Plan::Window(Service::Spotify)
    }
}

/// The player's "Pick up where you left off" card, or None.
#[tauri::command]
pub fn last_played(app: AppHandle) -> Option<LastView> {
    let last = load(&app)?;
    let art_url = last.cover.as_deref().and_then(|name| {
        let bytes = std::fs::read(file(&app, name)?).ok()?;
        let mime = match name.rsplit('.').next() {
            Some("png") => "image/png",
            Some("webp") => "image/webp",
            _ => "image/jpeg",
        };
        let shared = app.try_state::<Arc<Shared>>()?;
        shared
            .art
            .lock()
            .ok()?
            .insert(ART_KEY, Arc::from(bytes), mime.to_string());
        Some(format!("{}/{ART_KEY:x}", crate::ART_ORIGIN))
    });
    let plays_in = match plan(&last) {
        Plan::SpotifyApp => "Spotify".to_string(),
        Plan::Window(s) => s.title().to_string(),
    };
    Some(LastView {
        title: last.title,
        artist: last.artist,
        plays_in,
        art_url,
        position_ms: last.position_ms,
        duration_ms: last.duration_ms,
    })
}

/// Nothing is playing now (Play should resume instead of pressing a player).
pub fn idle(app: &AppHandle) -> bool {
    app.try_state::<Arc<Shared>>()
        .and_then(|s| s.snapshot.lock().ok().map(|s| s.track.is_none()))
        .unwrap_or(false)
}

/// "Resume": plays the last song again, from where it was.
#[tauri::command]
pub async fn resume_last(app: AppHandle) -> Result<String, String> {
    let last = load(&app).ok_or("Nothing played yet.")?;
    let query = format!("{} {}", last.title, last.artist).trim().to_string();
    // A full-screen game in front (the hotkey from inside a game): nothing
    // may come to the front. The service window plays hidden instead of
    // starting the Spotify app, whose window would pop up.
    let game = overlay::fullscreen_screen().is_some();
    let quiet = || services::QUIET.store(game, std::sync::atomic::Ordering::SeqCst);
    let plan = match plan(&last) {
        Plan::SpotifyApp if game => Plan::Window(Service::Spotify),
        p => p,
    };
    match plan {
        Plan::SpotifyApp => {
            if open_spotify_app() {
                let app2 = app.clone();
                let last2 = last.clone();
                std::thread::spawn(move || {
                    if !press_play_when_ready(&app2, &last2) {
                        // The app didn't come up: Spotify inside Glowtune.
                        tracing::info!("resume: Spotify app didn't answer; using the window");
                        services::QUIET.store(
                            overlay::fullscreen_screen().is_some(),
                            std::sync::atomic::Ordering::SeqCst,
                        );
                        if let Err(e) = services::play(&app2, Service::Spotify, &query) {
                            tracing::warn!("resume: {e}");
                        }
                        jump_back_when_playing(&app2, &last2);
                    }
                });
                return Ok("Opening Spotify…".into());
            }
            quiet();
            services::play(&app, Service::Spotify, &query).map_err(|e| e.to_string())?;
        }
        Plan::Window(service) => {
            // Same page still on that song: its own Play keeps the exact spot.
            if services::open_service(&app) == Some(service)
                && services::page_title(&app)
                    .await
                    .is_some_and(|t| same_title(&t, &last.title))
                && services::web_transport(&app, "playPause").await
            {
                return Ok(format!("Resuming in {}", service.title()));
            }
            quiet();
            services::play(&app, service, &query).map_err(|e| e.to_string())?;
        }
    }
    let app2 = app.clone();
    std::thread::spawn(move || jump_back_when_playing(&app2, &last));
    Ok("Finding your song…".into())
}

fn same_title(a: &str, b: &str) -> bool {
    let plain = |s: &str| -> String {
        s.to_lowercase()
            .split(['(', '['])
            .next()
            .unwrap_or_default()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    };
    let (a, b) = (plain(a), plain(b));
    !a.is_empty() && a == b
}

/// The song is playing again (any player): its title, if so.
fn playing_title(app: &AppHandle) -> Option<(String, String)> {
    let shared = app.try_state::<Arc<Shared>>()?;
    let s = shared.snapshot.lock().ok()?;
    let t = s.track.as_ref()?;
    (s.playback.status == "playing").then(|| (t.title.clone(), t.source.clone()))
}

/// Spotify app started: waits for its session, then presses Play (it opens
/// paused on its last song, at the same spot). False if it never showed up.
fn press_play_when_ready(app: &AppHandle, last: &LastPlayed) -> bool {
    let until = Instant::now() + Duration::from_secs(20);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(500));
        let Some(shared) = app.try_state::<Arc<Shared>>() else {
            return false;
        };
        let ready = shared.snapshot.lock().ok().is_some_and(|s| {
            s.track
                .as_ref()
                .is_some_and(|t| t.source.to_lowercase().contains("spotify"))
        });
        if ready {
            shared.media.control(media_source::Control::Play);
            // Its last song wasn't ours (played on another device since): fine,
            // it plays what Spotify had; jump back only if it is the same song.
            jump_back_when_playing(app, last);
            return true;
        }
    }
    false
}

/// Once the song plays again, jumps to where it was (if it's the same song
/// and the spot is worth it). Gives up after a while.
fn jump_back_when_playing(app: &AppHandle, last: &LastPlayed) {
    let worth = last.position_ms >= MIN_SEEK_MS
        && last
            .duration_ms
            .is_none_or(|d| last.position_ms < d - END_SLACK_MS);
    if !worth {
        return;
    }
    let until = Instant::now() + START_WAIT;
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(500));
        let Some((title, _)) = playing_title(app) else {
            continue;
        };
        if !same_title(&title, &last.title) {
            continue;
        }
        // Already near the spot (the player kept it): leave it.
        let near = app.try_state::<Arc<Shared>>().is_some_and(|s| {
            s.snapshot
                .lock()
                .ok()
                .is_some_and(|s| (s.playback.position_ms - last.position_ms).abs() < 5_000.0)
        });
        if !near && let Some(shared) = app.try_state::<Arc<Shared>>() {
            shared
                .media
                .control(media_source::Control::SeekTo(Duration::from_secs_f64(
                    last.position_ms / 1000.0,
                )));
        }
        return;
    }
}

/// Starts the Spotify desktop app (if installed). True if Windows knew how.
fn open_spotify_app() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWMINNOACTIVE;
        use windows::core::{PCWSTR, w};
        // SAFETY: shell call with constant strings.
        let result = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                w!("spotify:"),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWMINNOACTIVE,
            )
        };
        // Above 32 = started.
        result.0 as isize > 32
    }
    #[cfg(not(windows))]
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn last(source: &str, service: Option<&str>) -> LastPlayed {
        LastPlayed {
            title: "Zulfe".into(),
            artist: "Saahel".into(),
            album: String::new(),
            source: source.into(),
            service: service.map(String::from),
            position_ms: 60_000.0,
            duration_ms: Some(200_000.0),
            saved_at: 0,
            cover: None,
        }
    }

    #[test]
    fn resumes_in_the_right_place() {
        assert!(matches!(
            plan(&last("Web player", Some("youtube-music"))),
            Plan::Window(Service::YoutubeMusic)
        ));
        assert!(matches!(plan(&last("Spotify", None)), Plan::SpotifyApp));
        assert!(matches!(
            plan(&last("Apple Music", None)),
            Plan::Window(Service::AppleMusic)
        ));
        assert!(matches!(
            plan(&last("foobar2000", None)),
            Plan::Window(Service::Spotify)
        ));
    }

    #[test]
    fn browser_tabs_and_ads_are_not_remembered() {
        assert!(worth_keeping("Zulfe", "Saahel", "Spotify"));
        assert!(worth_keeping("Zulfe", "Saahel", "Web player"));
        assert!(!worth_keeping("Anime episode 7", "Studio", "Brave"));
        assert!(!worth_keeping("Advertisement", "Spotify", "Spotify"));
        assert!(!worth_keeping("Spotify", "", "Web player"));
        assert!(!worth_keeping("  ", "Saahel", "Spotify"));
    }

    #[test]
    fn titles_match_without_extras() {
        assert!(same_title("Kesariya (From \"Brahmastra\")", "Kesariya"));
        assert!(!same_title("Kesariya", "Excuses"));
    }
}
