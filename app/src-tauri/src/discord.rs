//! Discord: "Listening to Glowtune" on the user's profile, with the song,
//! artist, cover and a moving progress bar, for music from any app Glowtune
//! follows. Settings → Services → Discord (off by default).
//!
//! ```text
//!  hub: playing on/off ─► discord thread ─► every 3 s while playing: what to show?
//!                                              │ changed (song, pause, seek)?
//!                                              ▼
//!          \\.\pipe\discord-ipc-N (the Discord app on this PC) ─► SET_ACTIVITY
//!  cover: the service window's own cover (songs played in Glowtune), else
//!         Deezer's / Apple's public music search (song + artist) ─► a link Discord can show
//! ```
//! Talks to the Discord app over its local pipe (no library, nothing sent to
//! Discord's servers by us). Discord not running: one try every 30 s, only
//! while music plays. Paused or stopped: the card goes away. Sends only when
//! something changed, never once a second (Discord moves the bar itself).

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

/// The Glowtune application on discord.com/developers. Empty = not set up:
/// the feature stays hidden.
pub const APP_ID: &str = "1576357129642582157";
/// How often to look at what's playing while it plays.
const CHECK_EVERY: Duration = Duration::from_secs(3);
/// Discord not running: how often to try again.
const RECONNECT_AFTER: Duration = Duration::from_secs(30);
/// A seek farther than this moves the bar.
const SEEK_SLACK_MS: f64 = 3000.0;
/// The logo's name among the Discord application's Rich Presence art assets.
const LOGO: &str = "glowtune-logo";
/// The releases page (every version), not one release.
const GET_GLOWTUNE: &str = "https://github.com/glowtune/glowtune/releases";

enum Msg {
    Playing(bool),
    Changed,
    /// The focus timer: (on a break, ends at unix ms), or over.
    Focus(Option<(bool, u64)>),
}

pub struct Discord {
    tx: Sender<Msg>,
}

impl Discord {
    pub fn start(app: AppHandle) -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("glowtune-discord".into())
            .spawn(move || {
                let mut link: Option<Link> = None;
                let mut shown: Option<Card> = None;
                let mut playing = false;
                let mut focus: Option<(bool, u64)> = None;
                let mut tried: Option<Instant> = None;
                let mut covers: HashMap<String, Option<String>> = HashMap::new();
                loop {
                    let msg = if playing {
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
                    match msg {
                        Some(Msg::Playing(p)) => playing = p,
                        Some(Msg::Focus(f)) => focus = f,
                        _ => {}
                    }
                    let settings = crate::current_settings(&app);
                    // Focusing: that card, playing or not. Paused: no card,
                    // even if the snapshot hasn't caught up yet.
                    let want = if !settings.discord_presence || APP_ID.is_empty() {
                        None
                    } else if let Some(f) = focus {
                        Some(Card::focus(f, settings.discord_button))
                    } else if playing {
                        card(&app, &settings, &mut covers)
                    } else {
                        None
                    };
                    if want
                        .as_ref()
                        .is_some_and(|w| shown.as_ref().is_some_and(|s| s.same(w)))
                        || (want.is_none() && shown.is_none())
                    {
                        continue;
                    }
                    if link.is_none() && want.is_some() {
                        if tried.is_some_and(|t| t.elapsed() < RECONNECT_AFTER) {
                            continue;
                        }
                        tried = Some(Instant::now());
                        link = Link::open();
                    }
                    let Some(l) = link.as_mut() else {
                        shown = None;
                        continue;
                    };
                    match l.set(want.as_ref()) {
                        Ok(()) => shown = want,
                        Err(e) => {
                            tracing::info!("discord: {e}");
                            link = None;
                            shown = None;
                            tried = None;
                        }
                    }
                    if shown.is_none() && !settings.discord_presence {
                        link = None; // switched off: let the pipe go
                    }
                }
            })
            .expect("spawn discord");
        Self { tx }
    }

    pub fn playing(&self, playing: bool) {
        let _ = self.tx.send(Msg::Playing(playing));
    }

    /// Settings changed: show, update or clear now.
    pub fn changed(&self) {
        let _ = self.tx.send(Msg::Changed);
    }

    /// Focus started, turned into its break, or ended.
    pub fn focus(&self, focus: Option<(bool, u64)>) {
        let _ = self.tx.send(Msg::Focus(focus));
    }
}

/// What the profile card shows.
#[derive(Debug, Clone, PartialEq)]
struct Card {
    title: String,
    artist: String,
    album: String,
    source: String,
    /// Unix ms when the song started (for the bar), and its length.
    started_ms: f64,
    duration_ms: Option<f64>,
    cover: Option<String>,
    button: bool,
    /// A focus card instead of a song: (on a break, ends at unix ms).
    focus: Option<(bool, u64)>,
}

impl Card {
    fn focus(focus: (bool, u64), button: bool) -> Self {
        Self {
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            source: String::new(),
            started_ms: 0.0,
            duration_ms: None,
            cover: None,
            button,
            focus: Some(focus),
        }
    }

    /// Same card, allowing for clock wobble (a real seek moves `started_ms`).
    fn same(&self, other: &Card) -> bool {
        (self.started_ms - other.started_ms).abs() < SEEK_SLACK_MS
            && Card {
                started_ms: 0.0,
                ..self.clone()
            } == Card {
                started_ms: 0.0,
                ..other.clone()
            }
    }

    fn activity(&self) -> Value {
        if let Some((on_break, ends)) = self.focus {
            // "Playing Glowtune · Focusing · 14:00 left". The task stays private.
            let mut a = json!({
                "type": 0,
                "details": if on_break { "On a break" } else { "Focusing" },
                "state": if on_break { "Back soon" } else { "Do not disturb" },
                "timestamps": { "end": ends },
                "assets": { "large_image": LOGO, "large_text": "Glowtune" },
            });
            if self.button {
                a["buttons"] = json!([{ "label": "Get Glowtune", "url": GET_GLOWTUNE }]);
            }
            return a;
        }
        let mut a = json!({
            "type": 2, // Listening
            // The member list says "Listening to <song>", not "to Glowtune".
            "status_display_type": 2,
            "details": clip(&self.title, 128),
            "state": clip(if self.artist.is_empty() { "Unknown artist" } else { &self.artist }, 128),
        });
        if let Some(d) = self.duration_ms.filter(|d| *d > 0.0) {
            a["timestamps"] = json!({
                "start": self.started_ms as u64,
                "end": (self.started_ms + d) as u64,
            });
        }
        let via = (!self.source.is_empty()).then(|| format!("via {}", self.source));
        a["assets"] = match &self.cover {
            Some(url) => json!({
                "large_image": url,
                "large_text": clip(if self.album.is_empty() { &self.title } else { &self.album }, 128),
                "small_image": LOGO,
                "small_text": via.unwrap_or_else(|| "Glowtune".into()),
            }),
            None => json!({
                "large_image": LOGO,
                "large_text": via.unwrap_or_else(|| "Glowtune".into()),
            }),
        };
        if self.button {
            a["buttons"] = json!([{ "label": "Get Glowtune", "url": GET_GLOWTUNE }]);
        }
        a
    }
}

/// Discord limits each text to 128 characters.
fn clip(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        // Discord refuses texts shorter than 2 characters.
        return if s.chars().count() < 2 {
            format!("{s}  ")
        } else {
            s.to_string()
        };
    }
    let mut out: String = s.chars().take(max - 1).collect();
    out.push('…');
    out
}

/// The card for what's playing now, or None (paused, nothing, an ad).
fn card(
    app: &AppHandle,
    settings: &crate::settings::Settings,
    covers: &mut HashMap<String, Option<String>>,
) -> Option<Card> {
    let shared = app.try_state::<std::sync::Arc<crate::hub::Shared>>()?;
    let (track, playback) = {
        let snap = shared.snapshot.lock().ok()?;
        (snap.track.clone()?, snap.playback.clone())
    };
    if playback.status != "playing" || track.title.trim().is_empty() {
        return None;
    }
    let title = track.title.trim();
    if title.eq_ignore_ascii_case("advertisement") {
        return None;
    }
    let p = crate::hub::heard_playback(app, playback);
    let now = crate::hub::wall_ms(Instant::now());
    let position = p.position_ms + (now - p.reported_at_ms).max(0.0) * p.rate;
    // Played in Glowtune's own service window: name the service, and use
    // the cover that page shows (the very one Spotify's own card uses).
    let service = (track.source == "Web player")
        .then(|| crate::services::open_service(app))
        .flatten();
    let cover = if settings.discord_covers {
        let key = format!("{}\0{}", track.title, track.artist);
        match covers.get(&key) {
            Some(known) => known.clone(),
            None => {
                let found = service
                    .and_then(|_| page_cover(app, &track.title))
                    .or_else(|| find_cover(&track.title, &track.artist));
                covers.insert(key, found.clone());
                found
            }
        }
    } else {
        None
    };
    if covers.len() > 200 {
        covers.clear();
    }
    Some(Card {
        title: title.to_string(),
        artist: track.artist.trim().to_string(),
        album: track.album.trim().to_string(),
        source: service.map_or_else(|| track.source.clone(), |s| s.title().to_string()),
        started_ms: now - position,
        duration_ms: track.duration_ms,
        cover,
        button: settings.discord_button,
        focus: None,
    })
}

/// The cover the service window's page shows for the playing song (its
/// media info), if it's this song and a web link.
fn page_cover(app: &AppHandle, title: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Read {
        title: String,
        src: String,
    }
    let window = app.get_webview_window(crate::services::SERVICE)?;
    let (tx, rx) = mpsc::channel();
    crate::services::run_script(&window, PAGE_COVER.into(), tx).ok()?;
    let read: Read = serde_json::from_str(&rx.recv_timeout(Duration::from_secs(2)).ok()?).ok()?;
    let same = |a: &str| a.trim().to_lowercase();
    (same(&read.title) == same(title) && read.src.starts_with("https://") && read.src.len() <= 256)
        .then_some(read.src)
}

/// The page's media info: title, and its biggest cover picture.
const PAGE_COVER: &str = r#"(() => {
  const m = navigator.mediaSession?.metadata;
  const size = (a) => Math.max(0, ...String(a.sizes || '').split(/\s+/).map((s) => parseInt(s, 10) || 0));
  const art = [...(m?.artwork || [])].sort((a, b) => size(b) - size(a))[0];
  return { title: m?.title || '', src: art?.src || '' };
})()"#;

/// A cover image link for the song: Discord needs a link, and Glowtune only
/// has the picture itself. Deezer's public search first (it knows many
/// smaller artists), then Apple's (iTunes Search). No account for either.
/// Only a result whose name matches the song.
fn find_cover(title: &str, artist: &str) -> Option<String> {
    deezer_cover(title, artist).or_else(|| apple_cover(title, artist))
}

/// Letters and digits only, without "(feat. …)" and the like.
fn plain(s: &str) -> String {
    s.to_lowercase()
        .split(['(', '['])
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Does `theirs` name the artist we have (either way round)?
fn same_artist(want: &str, theirs: &str) -> bool {
    let (w, t) = (plain(want), plain(theirs));
    !w.is_empty() && !t.is_empty() && (t.contains(&w) || w.contains(&t))
}

fn get_json<T: serde::de::DeserializeOwned>(url: reqwest::Url) -> Option<T> {
    tauri::async_runtime::block_on(async {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .ok()?
            .get(url)
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()
    })
}

fn deezer_cover(title: &str, artist: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Reply {
        #[serde(default)]
        data: Vec<Hit>,
    }
    #[derive(serde::Deserialize)]
    struct Hit {
        title: String,
        artist: Named,
        album: Album,
    }
    #[derive(serde::Deserialize)]
    struct Named {
        name: String,
    }
    #[derive(serde::Deserialize)]
    struct Album {
        cover_xl: Option<String>,
    }
    let q = lyrics::clean_query(title, artist);
    let mut url = reqwest::Url::parse("https://api.deezer.com/search").ok()?;
    url.query_pairs_mut()
        .append_pair("q", format!("{} {}", q.title, q.artist).trim())
        .append_pair("limit", "10");
    let reply: Reply = get_json(url)?;
    let want = plain(&q.title);
    reply
        .data
        .into_iter()
        .filter(|h| plain(&h.title) == want)
        .max_by_key(|h| same_artist(&q.artist, &h.artist.name))
        .filter(|h| q.artist.is_empty() || same_artist(&q.artist, &h.artist.name))
        .and_then(|h| h.album.cover_xl)
        .filter(|u| u.starts_with("https://") && u.len() <= 256)
}

fn apple_cover(title: &str, artist: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Reply {
        results: Vec<Hit>,
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Hit {
        track_name: Option<String>,
        artist_name: Option<String>,
        artwork_url100: Option<String>,
    }
    let q = lyrics::clean_query(title, artist);
    let term = format!("{} {}", q.title, q.artist);
    let mut url = reqwest::Url::parse("https://itunes.apple.com/search").ok()?;
    url.query_pairs_mut()
        .append_pair("term", term.trim())
        .append_pair("entity", "song")
        .append_pair("limit", "10");
    let reply: Reply = get_json(url)?;
    let (want_title, want_artist) = (plain(&q.title), plain(&q.artist));
    reply
        .results
        .into_iter()
        .filter(|h| {
            h.track_name
                .as_deref()
                .is_some_and(|t| plain(t) == want_title)
        })
        .max_by_key(|h| {
            let theirs = plain(h.artist_name.as_deref().unwrap_or_default());
            !want_artist.is_empty()
                && (theirs.contains(&want_artist) || want_artist.contains(&theirs))
        })
        .and_then(|h| h.artwork_url100)
        .map(|u| u.replace("100x100bb", "512x512bb"))
        .filter(|u| u.len() <= 256)
}

/// The local pipe to the Discord app.
struct Link {
    pipe: File,
    nonce: u64,
}

impl Link {
    /// Connects and says hello. None if Discord isn't running.
    fn open() -> Option<Self> {
        for n in 0..10 {
            let Ok(pipe) = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(format!(r"\\.\pipe\discord-ipc-{n}"))
            else {
                continue;
            };
            let mut link = Self { pipe, nonce: 0 };
            let hello = json!({ "v": 1, "client_id": APP_ID });
            if link.send(0, &hello).is_ok() && link.receive().is_ok() {
                tracing::info!("discord: connected");
                return Some(link);
            }
        }
        None
    }

    /// Shows `card`, or clears the profile card.
    fn set(&mut self, card: Option<&Card>) -> Result<(), String> {
        self.nonce += 1;
        let mut args = json!({ "pid": std::process::id() });
        if let Some(c) = card {
            args["activity"] = c.activity();
        }
        let cmd = json!({ "cmd": "SET_ACTIVITY", "args": args, "nonce": self.nonce.to_string() });
        self.send(1, &cmd).map_err(|e| e.to_string())?;
        let reply = self.receive().map_err(|e| e.to_string())?;
        if reply.get("evt").and_then(Value::as_str) == Some("ERROR") {
            // Refused (a text it didn't like): log it, keep the link.
            tracing::warn!("discord refused the card: {}", reply["data"]);
        }
        Ok(())
    }

    fn send(&mut self, op: u32, body: &Value) -> std::io::Result<()> {
        let body = body.to_string();
        let mut frame = Vec::with_capacity(8 + body.len());
        frame.extend_from_slice(&op.to_le_bytes());
        frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
        frame.extend_from_slice(body.as_bytes());
        self.pipe.write_all(&frame)
    }

    fn receive(&mut self) -> std::io::Result<Value> {
        let mut head = [0u8; 8];
        self.pipe.read_exact(&mut head)?;
        let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        if len > 1 << 20 {
            return Err(std::io::Error::other("reply too big"));
        }
        let mut body = vec![0u8; len];
        self.pipe.read_exact(&mut body)?;
        let value: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        if op == 2 {
            // Discord closed the connection (a wrong application id, say).
            return Err(std::io::Error::other(format!("closed: {value}")));
        }
        Ok(value)
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.set(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> Card {
        Card {
            title: "Zindagi Se".into(),
            artist: "Shafaqat Ali".into(),
            album: "Zindagi Se".into(),
            source: "Spotify".into(),
            started_ms: 1_000_000.0,
            duration_ms: Some(240_000.0),
            cover: None,
            button: true,
            focus: None,
        }
    }

    #[test]
    fn a_focus_card_counts_down_and_keeps_the_task_private() {
        let a = Card::focus((false, 5_000_000), false).activity();
        assert_eq!(a["details"], "Focusing");
        assert_eq!(a["timestamps"]["end"], 5_000_000);
        assert!(a.get("buttons").is_none());
        let b = Card::focus((true, 5_000_000), false);
        assert!(!b.same(&Card::focus((false, 5_000_000), false)));
    }

    #[test]
    fn clock_wobble_is_the_same_card_a_seek_is_not() {
        let a = card();
        let b = Card {
            started_ms: a.started_ms + 900.0,
            ..card()
        };
        assert!(a.same(&b));
        let seek = Card {
            started_ms: a.started_ms - 30_000.0,
            ..card()
        };
        assert!(!a.same(&seek));
        let next = Card {
            title: "Other".into(),
            ..card()
        };
        assert!(!a.same(&next));
    }

    #[test]
    fn the_card_says_listening_with_a_bar() {
        let a = card().activity();
        assert_eq!(a["type"], 2);
        assert_eq!(a["details"], "Zindagi Se");
        assert_eq!(a["state"], "Shafaqat Ali");
        assert_eq!(a["timestamps"]["end"], 1_240_000);
        assert_eq!(a["assets"]["large_image"], LOGO);
        assert_eq!(a["assets"]["large_text"], "via Spotify");
        assert_eq!(a["buttons"][0]["label"], "Get Glowtune");
        let with_cover = Card {
            cover: Some("https://example.com/a.jpg".into()),
            button: false,
            ..card()
        }
        .activity();
        assert_eq!(
            with_cover["assets"]["large_image"],
            "https://example.com/a.jpg"
        );
        assert_eq!(with_cover["assets"]["small_text"], "via Spotify");
        assert!(with_cover.get("buttons").is_none());
    }

    #[test]
    fn texts_fit_discord() {
        assert_eq!(clip("a", 128), "a  ");
        let long = "x".repeat(200);
        assert_eq!(clip(&long, 128).chars().count(), 128);
    }
}
