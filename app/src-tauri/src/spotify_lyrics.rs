//! Lyrics from Spotify itself, for songs playing in Glowtune's Spotify
//! window: the same synced lines its own lyrics view shows.
//!
//! ```text
//!  lyrics_service (LRCLIB had no synced lyrics)
//!    └─► spotify_lyrics::find(title) ─► Spotify window open and playing that title?
//!          └─► spotify_lyrics.js: one request from the page, signed in as the page
//!                (headers kept by spotify_auth.js) ─► lines ─► LRC
//! ```
//! One small request per new song, only on a miss, from a window that's
//! already open; the answer is cached like any other lyrics. The sign-in
//! headers never leave the page.

use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::services::{self, Service};

/// Off (the developer, 2026-11-28): it worked when run by hand in the Spotify window
/// but not yet when a song starts (probably timing), and it uses Spotify's
/// private lyrics service with the user's own sign-in, which is riskier for a
/// public release than NetEase and KuGou. Kept for later.
pub const ENABLED: bool = false;

/// The page script that kept the sign-in headers (an initialization script
/// of the Spotify window).
pub const AUTH_SCRIPT: &str = include_str!("spotify_auth.js");
const LYRICS_SCRIPT: &str = include_str!("spotify_lyrics.js");
/// Reads of the page's answer, 400 ms apart (~4 s).
const READS: usize = 10;

#[derive(Deserialize)]
struct Read {
    pending: bool,
    #[serde(default)]
    lines: Option<Vec<(f64, String)>>,
    #[serde(default)]
    why: String,
}

/// What Spotify said: None = it can't be asked for this song (no Spotify
/// window, another song in it, not signed in); Some(Ok(None)) = no synced
/// lyrics there; Some(Err) = the request failed.
pub async fn find(app: &AppHandle, title: &str) -> Option<Result<Option<String>, String>> {
    if !ENABLED {
        return None;
    }
    if services::open_service(app) != Some(Service::Spotify) {
        return None;
    }
    let window = app.get_webview_window(services::SERVICE)?;
    let want = serde_json::to_string(title).ok()?;
    // The comments at the top of the script must not follow a `return`.
    let script = format!("window.__glowtuneWant = {want};\n{LYRICS_SCRIPT}");
    for _ in 0..READS {
        let (tx, rx) = std::sync::mpsc::channel();
        services::run_script(&window, script.clone(), tx).ok()?;
        let read = tauri::async_runtime::spawn_blocking(move || {
            let out = rx.recv_timeout(Duration::from_secs(2)).ok()?;
            (out.len() <= 1_000_000)
                .then(|| serde_json::from_str::<Read>(&out).ok())
                .flatten()
        })
        .await
        .ok()
        .flatten()?;
        if read.pending {
            let _ = tauri::async_runtime::spawn_blocking(|| {
                std::thread::sleep(Duration::from_millis(400))
            })
            .await;
            continue;
        }
        tracing::info!("lyrics: spotify for {title}: {}", read.why);
        return match read.why.as_str() {
            "ok" => Some(Ok(read.lines.map(|l| to_lrc(&l)).filter(|l| !l.is_empty()))),
            "none" | "unsynced" => Some(Ok(None)),
            // Another song in the Spotify window: Spotify can't be asked.
            "other song" => None,
            // The Spotify window plays it but couldn't ask yet (still
            // loading, not signed in): not an answer, so "not found" isn't
            // saved and the next play asks again.
            other => Some(Err(other.to_string())),
        };
    }
    Some(Err("no answer from the Spotify window".into()))
}

/// Spotify's lines as LRC ("♪" marks a break: an empty line).
fn to_lrc(lines: &[(f64, String)]) -> String {
    let sung = lines
        .iter()
        .filter(|(_, w)| !w.trim().is_empty() && w.trim() != "♪")
        .count();
    if sung < 3 {
        return String::new();
    }
    lines
        .iter()
        .map(|(ms, words)| {
            let cs = (ms.max(0.0) / 10.0).round() as u64;
            let words = if words.trim() == "♪" {
                ""
            } else {
                words.trim()
            };
            format!(
                "[{:02}:{:02}.{:02}]{words}",
                cs / 6000,
                cs / 100 % 60,
                cs % 100
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spotify_lines_become_lrc() {
        let lines = vec![
            (0.0, "♪".to_string()),
            (9480.0, "The club isn't the best place".to_string()),
            (11750.0, "So the bar is where I go".to_string()),
            (74_005.0, "Me and my friends".to_string()),
        ];
        let lrc = to_lrc(&lines);
        assert_eq!(
            lrc,
            "[00:00.00]\n[00:09.48]The club isn't the best place\n[00:11.75]So the bar is where I go\n[01:14.01]Me and my friends"
        );
        let parsed = lyrics::Lyrics::parse_lrc(&lrc);
        assert!(parsed.synced);
    }

    #[test]
    fn too_few_lines_are_no_lyrics() {
        assert_eq!(to_lrc(&[(0.0, "♪".into()), (1000.0, "Hey".into())]), "");
    }
}
