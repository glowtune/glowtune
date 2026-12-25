//! Per-PC settings, saved as JSON in the app config folder and applied live.
//!
//! How things *look* (glow thickness, colors, lyrics style...) lives in the
//! theme (`theme_service`). Settings hold what's specific to this machine:
//! whether the glow is on, which screens glow, where windows go, which theme.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::theme_service::DEFAULT_THEME;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Optional Crate catalog URL. Empty uses only the bundled collection.
    pub store_url: String,
    pub glow_enabled: bool,
    /// Monitor names that glow. Empty = all monitors.
    pub glow_monitors: Vec<String>,
    pub lyrics_on_desktop: bool,
    /// Floating desktop lyrics look: "theme" (the theme's own), "stars", "rain".
    pub desktop_lyrics_style: String,
    /// Keep the desktop lyrics up over full-screen games and videos.
    pub lyrics_over_fullscreen: bool,
    /// Game mode switches on by itself while a full-screen game is in front
    /// (see `game_mode`). Off: only by hand (tray, Ctrl+Alt+G, Settings).
    pub game_mode_auto: bool,
    /// Also look for synced lyrics on NetEase and KuGou (and Spotify, for
    /// songs played in Glowtune's Spotify window) when LRCLIB has none.
    /// None = the default: on, except in the Microsoft Store copy (these
    /// aren't official lyrics services). See `lyrics_service::more_enabled`.
    pub more_lyrics_sources: Option<bool>,
    /// Discord: "Listening to Glowtune" with the song on your profile (see
    /// `discord`). On by default (since 0.7); it can be switched off.
    pub discord_presence: bool,
    /// Discord: a cover picture, found by song + artist on Apple's public
    /// music search (Discord needs a link). Off = the Glowtune logo.
    pub discord_covers: bool,
    /// Discord: a "Get Glowtune" button on the card.
    pub discord_button: bool,
    /// Mask swear words in displayed lyrics ("f***"); the audio is untouched.
    pub clean_lyrics: bool,
    /// Where you dragged the desktop lyrics (physical px, top-left); None = theme position.
    pub lyrics_position: Option<[i32; 2]>,
    /// Size you gave the desktop lyrics box (logical px); None = the default.
    pub lyrics_box: Option<[f64; 2]>,
    /// Hide the glow on a screen while a fullscreen app or game is in front.
    pub glow_hide_fullscreen: bool,
    /// Block ads and trackers inside the service windows (Spotify, YouTube Music...).
    pub block_ads: bool,
    pub player_on_top: bool,
    /// The taskbar player: "off", "left" or "right" end of the taskbar.
    pub taskbar_player: String,
    /// What the app's windows are made of (see `liquid`): "blur" or "liquid".
    pub window_look: String,
    /// Liquid glass: 0 (nearly solid) to 1 (clear).
    pub glass_see: f64,
    /// Liquid glass: "none" or "album" (tinted with the song's colours).
    pub glass_tint: String,
    /// The notch at the top of the main screen (see `notch`). On by default.
    pub notch_enabled: bool,
    /// "notch" (joined to the top edge) or "island" (floating just below it).
    pub notch_shape: String,
    /// What opens the notch: "pause" (the cursor rests on it a moment; clicks
    /// pass through while it's closed) or "click" (a click on it).
    pub notch_open_on: String,
    /// Who sits in the notch: "glow" (the little character), "vinyl" (a
    /// record with a face) or "none" (just the cover).
    pub notch_buddy: String,
    /// What a reminder sounds like when its time is up: "rise", "woody" or
    /// "bowl" (made by the notch's page, `planner.svelte.ts`).
    pub notch_sound: String,
    /// The light along the top of the screen when an AI agent starts, needs you
    /// or is done, or a reminder's time is up (in its color): "wave" (with a wave over the screen), "edge" or "off".
    pub notch_light: String,
    /// What the notch is made of while it's open: "black", "melt" (black up
    /// top, melting into glass) or "liquid" (all glass). Closed it's black.
    pub notch_finish: String,
    /// A ding when an AI agent (Claude Code) finishes its turn.
    pub agent_ding: bool,
    /// Glow floats on the desktop too (see `desk`). Off by default.
    pub desk_glow: bool,
    /// Desktop Glow shows your typing pace: counts key presses (never which
    /// keys), only while on. Off by default.
    pub typing_pace: bool,
    /// After about 50 minutes of steady typing, Glow asks you to rest your eyes.
    pub desk_breaks: bool,
    /// A server whose AI agents the notch watches over SSH ("user@host",
    /// "user@host:port" or an ssh config name). Empty = none.
    pub agent_server: String,
    /// Watch `agent_server` now.
    pub agent_server_on: bool,
    /// Antigravity's commands and file writes wait for a click on the notch.
    /// Off by default: Antigravity can't say which ones it would have asked.
    pub agy_cards: bool,
    /// A model server on this PC (Ollama, llama.cpp) shows on the notch while
    /// it writes a reply. It only watches how busy the model's process is.
    pub local_ai_notch: bool,
    /// Mini player size: s, m, l.
    pub player_size: String,
    /// Mini player look: glass, disc, card, pill, lyric.
    pub player_style: String,
    /// Id of the active theme (bundled or in the themes folder).
    pub active_theme: String,
    /// Use the selected theme; off restores the built-in default look.
    pub use_theme: bool,
    /// Hidden from pickers without deleting theme files.
    pub disabled_themes: Vec<String>,
    /// Desktop scene: a full-screen live wallpaper that sits behind all windows.
    pub stage_enabled: bool,
    /// Screen for the desktop scene (monitor name); empty = main, "*" = all screens.
    pub stage_monitor: String,
    /// Where the scene sits: "window" (a window behind all the others, with
    /// everything) or "wallpaper" (in the desktop's wallpaper layer, under the
    /// icons: only the background, clock and lyrics; it can't be clicked).
    pub stage_layer: String,
    /// What the desktop scene shows.
    pub stage_clock: bool,
    pub stage_lyrics: bool,
    pub stage_recent: bool,
    /// The album card.
    pub stage_card: bool,
    /// Show the active service playback queue beside recent tracks.
    pub stage_upcoming: bool,
    /// Slowly drifting background (off = still image, zero animation).
    pub stage_motion: bool,
    /// Sung words with a clear emoji burst into a fan of it.
    pub stage_emoji: bool,
    /// Water / Frost / Halftone / Mosaic / Dots wallpapers answer the kick drum.
    pub stage_beat: bool,
    /// Lyrics look in the scene: bold, flow, karaoke, outline, sticker.
    pub stage_lyrics_style: String,
    /// Clock look in the scene: outline, solid, minimal.
    pub stage_clock_style: String,
    /// Scene background: "art" (album art wash) or "video" (the song's music video).
    pub stage_wallpaper: String,
    /// Album card look: tilt, print, vinyl, glow.
    pub stage_art_style: String,
    /// Dock look: bar, pill, islands, line.
    pub stage_dock_style: String,
    /// Shuffle: per section, the looks in the rotation and whether a new song rolls one.
    pub shuffle: crate::shuffle::Shuffle,
    /// Show the dock (controls + search) at the bottom of the scene.
    pub stage_dock: bool,
    /// Each screen its own scene look (`screen_looks`); off = the same look
    /// (the settings above) on every screen. See `screens`.
    pub stage_each_screen: bool,
    /// Every screen's own look, kept while "each screen its own" is off too,
    /// so turning it back on brings them back. Changed only through the
    /// `screens` commands (see `keep_owned`).
    pub screen_looks: Vec<crate::screens::ScreenLook>,
    /// The same for the scene as your wallpaper: the two places never share.
    pub wall_looks: Vec<crate::screens::ScreenLook>,
    /// The wallpaper's look when every screen shows the same one (its colours
    /// are the shared ones). None until it first shows.
    pub wall_look: Option<crate::screens::ScreenLook>,
    /// Colors come from the album art (true) or from `custom_colors`.
    pub artwork_colors: bool,
    /// 1–3 hex colors used everywhere (glow, scene, player) when `artwork_colors` is off.
    pub custom_colors: Vec<String>,
    /// Older builds had one switch for the equalizer and the song blend
    /// together. Read once, turned into `eq_enabled` / `sound_blend`, never
    /// written again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sound_effects: Option<bool>,
    /// Equalizer on. Independent of `sound_blend`: either one alone makes
    /// Glowtune process the service windows' sound.
    pub eq_enabled: bool,
    /// Equalizer preset id (see `audio_engine::PRESETS`) or "custom".
    pub eq_preset: String,
    /// Equalizer preamp in dB (−12..12).
    pub eq_preamp: f32,
    /// Ten band gains in dB (−12..12), 31 Hz to 16 kHz.
    pub eq_gains: Vec<f32>,
    /// How one song hands over to the next: "off", "crossfade" or "automix".
    pub sound_blend: String,
    /// Crossfade length in seconds (1..12).
    pub crossfade_secs: f32,
    /// Automix v2: at a break near a song's end, cut it there and play both
    /// songs together (layered), when their tempo and keys fit. Off = the
    /// classic Automix only.
    pub automix_layered: bool,
    /// Glowtune's own volume on top of the service page's while Sound effects
    /// run (1 = as the page plays; see `Sound::set_gain`). Set from the
    /// player's volume slider, not shown in Settings.
    pub service_volume: f32,
    /// Global hotkeys (Ctrl+Alt+Space, arrows, 1..9...; see `hotkeys`).
    pub hotkeys: bool,
    /// Your own second key per hotkey action ("playPause" → Ctrl+Shift+K).
    /// The built-in Ctrl+Alt keys always stay. See `hotkeys::KeyCombo`.
    pub hotkey_extras: crate::hotkeys::Extras,
    /// Draw the hotkey pop-up natively (no browser: ~20 MB while shown, released
    /// 30 s later; the web one kept ~94 MB) instead of
    /// the web window. Beta: off until approved side by side with the web one.
    pub native_popup: bool,
    /// Draw the desktop lyrics natively (no browser) for the Theme desktop
    /// look. Beta: off until approved side by side with the web window.
    pub native_lyrics: bool,
    /// Draw the desktop scene natively (no browser). Beta preview: only
    /// what's ported so far (the wall); off until approved.
    pub native_scene: bool,
    /// Keep a private log of what you play, for Settings → Listening.
    pub listening_history: bool,
    /// Your saved scene looks (see `presets`), at most 9.
    pub scene_presets: Vec<crate::presets::ScenePreset>,
    /// Look for a new Glowtune version at start and every 6 hours (GitHub
    /// installs only; the Store updates its own copy). See `update`.
    pub update_check: bool,
    /// A version the user chose to skip: no pop-up for it. Set only by
    /// `update::skip_update`, so a window's stale copy can't undo it.
    pub skipped_update: String,
    /// Lyrics choices that override the theme's (Settings → Lyrics). Empty or
    /// 0 = use the theme's own. See [`Settings::lyrics_over`].
    /// Animation: "rise", "karaoke" or "static".
    pub lyrics_motion: String,
    /// Where on screen: "bottom-center", "center" or "top-center".
    pub lyrics_place: String,
    /// Text size in px, 16..=96.
    pub lyrics_size: u32,
    /// One of [`LYRIC_FONTS`].
    pub lyrics_font: String,
    /// Hints already explained with a toast (see `lyrics_gate`), so each
    /// shows once ever. Set by Rust only.
    pub hints_seen: Vec<String>,
    /// The Glowtune version last started, for the "What's new" card after an
    /// update (see `update::whats_new_on_start`). Set by Rust only.
    pub last_seen_version: String,
    /// Discord was switched on once for settings from before it was on by
    /// default (with its covers and button). Set by Rust only; false when
    /// missing (an older settings file gets it once), true for a new one.
    #[serde(default)]
    pub discord_switched_on: bool,
    /// The welcome intro (see `welcome::on_start`): Some(false) = still to show
    /// (a new install), Some(true) = shown. Missing (None) = settings from before
    /// the intro existed, so not a new user: they get the What's new card
    /// instead. Set by Rust only.
    #[serde(default = "intro_unknown")]
    pub intro_seen: Option<bool>,
    /// "Don't show this again" on the support card (see `support`). Set by
    /// Rust only.
    pub support_off: bool,
}

/// `intro_seen` missing from a settings file: written before the intro existed.
fn intro_unknown() -> Option<bool> {
    None
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            store_url: String::new(),
            glow_enabled: true,
            glow_monitors: Vec::new(),
            lyrics_on_desktop: true,
            lyrics_over_fullscreen: false,
            game_mode_auto: true,
            more_lyrics_sources: None,
            discord_presence: true,
            discord_covers: true,
            discord_button: true,
            desktop_lyrics_style: "theme".to_string(),
            clean_lyrics: false,
            lyrics_position: None,
            lyrics_box: None,
            glow_hide_fullscreen: true,
            block_ads: true,
            player_on_top: false,
            player_style: "glass".to_string(),
            player_size: "m".to_string(),
            taskbar_player: "off".to_string(),
            window_look: "blur".to_string(),
            glass_see: 0.55,
            glass_tint: "none".to_string(),
            notch_enabled: true,
            notch_shape: "notch".to_string(),
            notch_open_on: "pause".to_string(),
            notch_buddy: "glow".to_string(),
            notch_sound: "rise".to_string(),
            notch_light: "wave".to_string(),
            notch_finish: "melt".to_string(),
            agent_ding: true,
            desk_glow: false,
            typing_pace: false,
            desk_breaks: true,
            agent_server: String::new(),
            agent_server_on: false,
            agy_cards: false,
            local_ai_notch: true,
            intro_seen: Some(false),
            active_theme: DEFAULT_THEME.to_string(),
            use_theme: true,
            disabled_themes: Vec::new(),
            stage_enabled: false,
            stage_monitor: String::new(),
            stage_layer: "window".to_string(),
            stage_clock: true,
            stage_lyrics: true,
            stage_recent: true,
            stage_card: true,
            stage_upcoming: true,
            stage_motion: true,
            stage_emoji: true,
            stage_beat: true,
            stage_lyrics_style: "bold".to_string(),
            stage_clock_style: "outline".to_string(),
            stage_wallpaper: "art".to_string(),
            stage_art_style: "tilt".to_string(),
            stage_dock_style: "bar".to_string(),
            shuffle: crate::shuffle::Shuffle::default(),
            stage_dock: true,
            stage_each_screen: false,
            screen_looks: Vec::new(),
            wall_looks: Vec::new(),
            wall_look: None,
            artwork_colors: true,
            custom_colors: vec!["#ff3da6".to_string(), "#3d7bff".to_string()],
            sound_effects: None,
            eq_enabled: false,
            eq_preset: "flat".to_string(),
            eq_preamp: 0.0,
            eq_gains: vec![0.0; 10],
            sound_blend: "off".to_string(),
            automix_layered: true,
            crossfade_secs: 6.0,
            service_volume: 1.0,
            hotkeys: true,
            hotkey_extras: Default::default(),
            native_popup: false,
            native_lyrics: false,
            native_scene: false,
            listening_history: true,
            scene_presets: Vec::new(),
            update_check: true,
            skipped_update: String::new(),
            lyrics_motion: String::new(),
            lyrics_place: String::new(),
            lyrics_size: 0,
            lyrics_font: String::new(),
            hints_seen: Vec::new(),
            last_seen_version: String::new(),
            discord_switched_on: true,
            support_off: false,
        }
    }
}

/// Lyrics styles the desktop scene knows.
pub fn lyrics_style_ok(v: &str) -> bool {
    matches!(
        v,
        "bold"
            | "flow"
            | "karaoke"
            | "outline"
            | "sticker"
            | "stars"
            | "depth"
            | "rain"
            | "orbit"
            | "shards"
            | "code"
            | "melt"
            | "tags"
            | "garden"
            | "stack"
            | "lens"
            | "focus"
            | "poster"
            | "messages"
            | "spark"
            | "graph"
            | "chrome"
            | "editor"
            | "spiral"
    )
}

pub fn clock_style_ok(v: &str) -> bool {
    matches!(
        v,
        "outline" | "solid" | "minimal" | "flip" | "dial" | "ring"
    )
}

pub fn art_style_ok(v: &str) -> bool {
    matches!(
        v,
        "tilt" | "print" | "vinyl" | "glow" | "cassette" | "cd" | "polaroid" | "stack"
    )
}

pub fn dock_style_ok(v: &str) -> bool {
    matches!(
        v,
        "bar" | "pill" | "islands" | "line" | "orb" | "ticker" | "wave"
    )
}

/// Scene backgrounds. ("none" = the user's own wallpaper shows; only as the
/// wallpaper: behind the windows the page draws the album art instead.)
pub fn wallpaper_ok(v: &str) -> bool {
    matches!(
        v,
        "art"
            | "video"
            | "silk"
            | "water"
            | "frost"
            | "mosaic"
            | "halftone"
            | "cover"
            | "dots"
            | "living"
            | "aurora"
            | "ascii"
            | "caustics"
            | "none"
    )
}

/// 1–3 good hex colours; the default pair when none are left.
pub fn fix_colors(colors: &mut Vec<String>) {
    colors.retain(|c| parse_hex(c).is_some());
    colors.truncate(3);
    if colors.is_empty() {
        *colors = Settings::default().custom_colors;
    }
}

/// Fonts the lyrics can use (the same four the theme editor offers).
pub const LYRIC_FONTS: [&str; 4] = [
    "Instrument Sans",
    "Bricolage Grotesque",
    "Segoe UI",
    "Georgia",
];

impl Settings {
    /// Puts your lyrics choices (Settings → Lyrics) on top of `theme`, which
    /// is what every window is sent. The theme file keeps its own values, so
    /// "Use the theme's" brings them back.
    pub fn lyrics_over(&self, theme: &mut themes::Theme) {
        fn parse<T: serde::de::DeserializeOwned>(s: &str) -> Option<T> {
            serde_json::from_value(serde_json::Value::String(s.into())).ok()
        }
        if let Some(style) = parse(&self.lyrics_motion) {
            theme.lyrics.style = style;
        }
        if let Some(position) = parse(&self.lyrics_place) {
            theme.lyrics.position = position;
        }
        if self.lyrics_size != 0 {
            theme.font.lyrics_size = self.lyrics_size;
        }
        if !self.lyrics_font.is_empty() {
            theme.font.lyrics_family.clone_from(&self.lyrics_font);
        }
    }

    /// True when the lyrics choices differ (the theme must be sent again).
    pub fn lyrics_differ(&self, other: &Self) -> bool {
        (
            &self.lyrics_motion,
            &self.lyrics_place,
            self.lyrics_size,
            &self.lyrics_font,
        ) != (
            &other.lyrics_motion,
            &other.lyrics_place,
            other.lyrics_size,
            &other.lyrics_font,
        )
    }

    /// Repairs values that could break things (settings files can be hand-edited).
    pub fn sanitized(mut self) -> Self {
        let valid_id = !self.active_theme.is_empty()
            && self.active_theme.len() <= 48
            && self
                .active_theme
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !valid_id {
            self.active_theme = DEFAULT_THEME.to_string();
        }
        self.glow_monitors.retain(|m| !m.trim().is_empty());
        if !lyrics_style_ok(&self.stage_lyrics_style) {
            self.stage_lyrics_style = "bold".to_string();
        }
        if !matches!(self.stage_layer.as_str(), "window" | "wallpaper") {
            self.stage_layer = "window".to_string();
        }
        if !clock_style_ok(&self.stage_clock_style) {
            self.stage_clock_style = "outline".to_string();
        }
        if !matches!(
            self.desktop_lyrics_style.as_str(),
            "theme" | "stars" | "rain" | "shards" | "code" | "melt"
        ) {
            self.desktop_lyrics_style = "theme".to_string();
        }
        if !matches!(
            self.lyrics_motion.as_str(),
            "" | "rise" | "karaoke" | "static"
        ) {
            self.lyrics_motion.clear();
        }
        if !matches!(
            self.lyrics_place.as_str(),
            "" | "bottom-center" | "center" | "top-center"
        ) {
            self.lyrics_place.clear();
        }
        if self.lyrics_size != 0 {
            self.lyrics_size = self.lyrics_size.clamp(16, 96);
        }
        if !self.lyrics_font.is_empty() && !LYRIC_FONTS.contains(&self.lyrics_font.as_str()) {
            self.lyrics_font.clear();
        }
        if !matches!(self.player_size.as_str(), "s" | "m" | "l") {
            self.player_size = "m".to_string();
        }
        if !matches!(self.taskbar_player.as_str(), "off" | "left" | "right") {
            self.taskbar_player = "off".to_string();
        }
        if !matches!(self.notch_shape.as_str(), "notch" | "island") {
            self.notch_shape = "notch".to_string();
        }
        if !matches!(self.notch_open_on.as_str(), "pause" | "click") {
            self.notch_open_on = "pause".to_string();
        }
        if !matches!(self.window_look.as_str(), "blur" | "liquid") {
            self.window_look = "blur".to_string();
        }
        if !self.glass_see.is_finite() {
            self.glass_see = 0.55;
        }
        self.glass_see = self.glass_see.clamp(0.0, 1.0);
        if !matches!(self.glass_tint.as_str(), "none" | "album") {
            self.glass_tint = "none".to_string();
        }
        if !matches!(self.notch_finish.as_str(), "black" | "melt" | "liquid") {
            self.notch_finish = "melt".to_string();
        }
        if !matches!(self.notch_sound.as_str(), "rise" | "woody" | "bowl") {
            self.notch_sound = "rise".to_string();
        }
        if !matches!(self.notch_light.as_str(), "wave" | "edge" | "off") {
            self.notch_light = "wave".to_string();
        }
        if !matches!(self.notch_buddy.as_str(), "glow" | "vinyl" | "none") {
            self.notch_buddy = "glow".to_string();
        }
        if !matches!(
            self.player_style.as_str(),
            "glass" | "disc" | "card" | "pill" | "lyric" | "clear"
        ) {
            self.player_style = "glass".to_string();
        }
        if !art_style_ok(&self.stage_art_style) {
            self.stage_art_style = "tilt".to_string();
        }
        if !dock_style_ok(&self.stage_dock_style) {
            self.stage_dock_style = "bar".to_string();
        }
        if !wallpaper_ok(&self.stage_wallpaper) {
            self.stage_wallpaper = "art".to_string();
        }
        self.shuffle.sanitize();
        fix_colors(&mut self.custom_colors);
        crate::screens::sanitize(&mut self.screen_looks);
        crate::screens::sanitize(&mut self.wall_looks);
        crate::screens::sanitize_wall(&mut self.wall_look);
        crate::screens::bring_up_to_date(&mut self);
        // The old single switch: on meant "equalizer on, blend as chosen",
        // off meant neither.
        if let Some(on) = self.sound_effects.take() {
            self.eq_enabled = on;
            if !on {
                self.sound_blend = "off".to_string();
            }
        }
        let db = |v: f32| {
            if v.is_finite() {
                v.clamp(-12.0, 12.0)
            } else {
                0.0
            }
        };
        self.eq_preamp = db(self.eq_preamp);
        self.eq_gains.resize(10, 0.0);
        for g in &mut self.eq_gains {
            *g = db(*g);
        }
        let known = self.eq_preset == "custom"
            || audio_engine::PRESETS.iter().any(|p| p.0 == self.eq_preset);
        if !known {
            self.eq_preset = "custom".to_string();
        }
        if !matches!(self.sound_blend.as_str(), "off" | "crossfade" | "automix") {
            self.sound_blend = "off".to_string();
        }
        self.crossfade_secs = if self.crossfade_secs.is_finite() {
            self.crossfade_secs.clamp(1.0, 12.0)
        } else {
            6.0
        };
        self.service_volume = if self.service_volume.is_finite() {
            self.service_volume.clamp(0.0, audio_engine::Volume::MAX)
        } else {
            1.0
        };
        crate::presets::sanitize(&mut self.scene_presets);
        crate::hotkeys::sanitize_extras(&mut self.hotkey_extras);
        self
    }

    /// Settings from before Discord was on by default: switch it on (with
    /// its covers and button) once. Later choices are kept.
    fn discord_on_once(mut self) -> Self {
        if !self.discord_switched_on {
            self.discord_presence = true;
            self.discord_covers = true;
            self.discord_button = true;
            self.discord_switched_on = true;
        }
        self
    }

    pub fn load(path: &PathBuf) -> Self {
        match std::fs::read_to_string(path) {
            // Notepad and PowerShell like to add a UTF-8 byte-order mark.
            Ok(text) => serde_json::from_str::<Settings>(text.trim_start_matches('\u{feff}'))
                .map(Settings::sanitized)
                .map(Settings::discord_on_once)
                .unwrap_or_else(|e| {
                    tracing::warn!("settings file unreadable ({e}); using defaults");
                    Settings::default()
                }),
            Err(_) => Settings::default(),
        }
    }

    /// Atomic save: write a temp file, then rename over the old one.
    pub fn save(&self, path: &PathBuf) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?,
        )?;
        std::fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intro_only_for_new_installs() {
        // A file from before the intro existed: not a new user.
        let old: Settings = serde_json::from_str(r#"{"lyricsOnDesktop": false}"#).unwrap();
        assert_eq!(old.intro_seen, None);
        // A new install starts with the intro still to show, and that survives a save.
        assert_eq!(Settings::default().intro_seen, Some(false));
        let saved = serde_json::to_string(&Settings::default()).unwrap();
        let back: Settings = serde_json::from_str(&saved).unwrap();
        assert_eq!(back.intro_seen, Some(false));
    }

    #[test]
    fn old_files_with_glow_look_fields_still_load() {
        // Phase 4 settings had glowIntensity etc.; those now live in themes.
        let s: Settings =
            serde_json::from_str(r#"{"glowIntensity": 99, "lyricsOnDesktop": false}"#).unwrap();
        let s = s.sanitized();
        assert!(!s.lyrics_on_desktop);
        assert!(s.glow_enabled, "missing fields use defaults");
        assert!(s.use_theme);
        assert!(s.disabled_themes.is_empty());
        assert!(s.stage_upcoming);
        assert_eq!(s.active_theme, DEFAULT_THEME);
    }

    #[test]
    fn bad_theme_id_falls_back() {
        let s = Settings {
            active_theme: "../../evil".into(),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(s.active_theme, DEFAULT_THEME);
    }

    #[test]
    fn save_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("glowtune-settings-{}", std::process::id()));
        let path = dir.join("settings.json");
        let s = Settings {
            glow_monitors: vec![r"\\.\DISPLAY1".into()],
            player_on_top: true,
            player_style: "glass".to_string(),
            player_size: "m".to_string(),
            taskbar_player: "off".to_string(),
            active_theme: "aurora".into(),
            use_theme: false,
            stage_upcoming: false,
            disabled_themes: vec!["my-glow".into()],
            ..Default::default()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// "#rrggbb" → [r, g, b].
pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

#[cfg(test)]
mod sound_tests {
    use super::*;

    #[test]
    fn old_files_get_sound_defaults_and_bad_values_are_repaired() {
        let s: Settings = serde_json::from_str(r#"{"blockAds": true}"#).unwrap();
        let s = s.sanitized();
        assert!(!s.eq_enabled, "the equalizer is opt-in");
        assert_eq!(s.eq_gains, vec![0.0; 10]);
        assert_eq!(s.sound_blend, "off");

        let s: Settings = serde_json::from_str(
            r#"{"eqGains": [99, -99, 3], "eqPreamp": 40, "eqPreset": "nope",
                "soundBlend": "sideways", "crossfadeSecs": 500}"#,
        )
        .unwrap();
        let s = s.sanitized();
        assert_eq!(s.eq_gains.len(), 10);
        assert_eq!(&s.eq_gains[..3], &[12.0, -12.0, 3.0]);
        assert_eq!(s.eq_preamp, 12.0);
        assert_eq!(s.eq_preset, "custom");
        assert_eq!(s.sound_blend, "off");
        assert_eq!(s.crossfade_secs, 12.0);
    }

    #[test]
    fn the_old_single_switch_becomes_two_settings() {
        let on: Settings =
            serde_json::from_str(r#"{"soundEffects": true, "soundBlend": "automix"}"#).unwrap();
        let on = on.sanitized();
        assert!(on.eq_enabled);
        assert_eq!(on.sound_blend, "automix");
        assert!(!serde_json::to_string(&on).unwrap().contains("soundEffects"));

        let off: Settings =
            serde_json::from_str(r#"{"soundEffects": false, "soundBlend": "crossfade"}"#).unwrap();
        let off = off.sanitized();
        assert!(!off.eq_enabled);
        assert_eq!(off.sound_blend, "off", "it was not running before either");
    }

    #[test]
    fn equalizer_and_blend_are_independent() {
        let s: Settings =
            serde_json::from_str(r#"{"eqEnabled": false, "soundBlend": "crossfade"}"#).unwrap();
        let s = s.sanitized();
        assert!(!s.eq_enabled);
        assert_eq!(s.sound_blend, "crossfade");
    }
}

#[cfg(test)]
mod color_tests {
    use super::*;

    #[test]
    fn hex_parsing_and_custom_color_repair() {
        assert_eq!(parse_hex("#ff3da6"), Some([255, 61, 166]));
        assert_eq!(parse_hex("ff3da6"), None);
        assert_eq!(parse_hex("#ff3d"), None);
        assert_eq!(parse_hex("#gg0000"), None);
        let s = Settings {
            custom_colors: vec![
                "nope".into(),
                "#000000".into(),
                "#111111".into(),
                "#222222".into(),
                "#333333".into(),
            ],
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(s.custom_colors, ["#000000", "#111111", "#222222"]);
        let empty = Settings {
            custom_colors: vec![],
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(empty.custom_colors, Settings::default().custom_colors);
    }
}

#[cfg(test)]
mod update_tests {
    use super::*;

    #[test]
    fn old_files_check_for_updates_and_skip_nothing() {
        let s: Settings = serde_json::from_str(r#"{"blockAds": true}"#).unwrap();
        assert!(s.update_check, "updates are on for everyone who had 0.3");
        assert_eq!(s.skipped_update, "");
    }

    #[test]
    fn update_choices_survive_a_save() {
        let s = Settings {
            update_check: false,
            skipped_update: "0.4.0".into(),
            ..Default::default()
        };
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert!(!back.update_check);
        assert_eq!(back.skipped_update, "0.4.0");
    }
}

#[cfg(test)]
mod lyrics_override_tests {
    use super::*;
    use themes::{LyricsPosition, LyricsStyle, Theme};

    fn theme() -> Theme {
        let mut t = Theme::default();
        t.lyrics.style = LyricsStyle::Karaoke;
        t.lyrics.position = LyricsPosition::TopCenter;
        t.font.lyrics_size = 40;
        t.font.lyrics_family = "Georgia".into();
        t
    }

    #[test]
    fn by_default_the_theme_decides() {
        let mut t = theme();
        Settings::default().lyrics_over(&mut t);
        assert_eq!(t, theme());
    }

    #[test]
    fn your_choices_win_over_the_theme() {
        let s = Settings {
            lyrics_motion: "static".into(),
            lyrics_place: "center".into(),
            lyrics_size: 72,
            lyrics_font: "Segoe UI".into(),
            ..Default::default()
        };
        let mut t = theme();
        s.lyrics_over(&mut t);
        assert_eq!(t.lyrics.style, LyricsStyle::Static);
        assert_eq!(t.lyrics.position, LyricsPosition::Center);
        assert_eq!(t.font.lyrics_size, 72);
        assert_eq!(t.font.lyrics_family, "Segoe UI");
        // Only the lyrics: the rest of the theme is untouched.
        assert_eq!(t.font.family, theme().font.family);
        assert_eq!(t.glow, theme().glow);
    }

    #[test]
    fn bad_values_fall_back_to_the_theme() {
        let s: Settings = serde_json::from_str(
            r#"{"lyricsMotion":"bounce","lyricsPlace":"left","lyricsSize":500,"lyricsFont":"Comic Sans"}"#,
        )
        .unwrap();
        let s = s.sanitized();
        assert_eq!(s.lyrics_motion, "");
        assert_eq!(s.lyrics_place, "");
        assert_eq!(s.lyrics_size, 96);
        assert_eq!(s.lyrics_font, "");
        assert!(s.lyrics_differ(&Settings::default()));
        assert!(!Settings::default().lyrics_differ(&Settings::default()));
    }
}
