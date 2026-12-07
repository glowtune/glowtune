//! A scene look per screen: with "each screen its own" on, every monitor's
//! desktop scene keeps its own background, lyrics, clock, album card, dock,
//! colours and what shows (and its own layout, kept by the page).
//!
//! ```text
//!  Settings → Desktop scene → Your screens
//!     set_each_screen(on)      ─► stage_each_screen; on: a look for every
//!                                 connected screen that has none (from the
//!                                 current look)
//!     set_screen_look(look)    ─► that screen's look
//!     screen_look_everywhere   ─► one screen's look on all of them
//!  stage.rs: one scene window per screen (not "off"), `?screen=<id>`
//!  the scene page: settings + its screen's look on top
//!  hub.rs: a screen with its own colours glows in them
//! ```
//! The looks are changed only through these commands: the windows send back
//! whole copies of the settings that can be out of date (`keep_owned`).

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::settings::{self, Settings};

/// Most screens we keep a look for (screens that come and go included).
pub const MAX_SCREENS: usize = 8;
const MAX_NAME: usize = 64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ScreenLook {
    /// The screen it was made for (monitor name, e.g. `\\.\DISPLAY1`). Its id
    /// from then on, also when Windows numbers the screens differently (see
    /// [`find`]); the page keeps the screen's layout under it.
    pub screen: String,
    /// Where that screen was (physical px: x, y, width, height).
    pub rect: Option<[i32; 4]>,
    /// No scene on this screen.
    pub off: bool,
    pub stage_clock: bool,
    pub stage_lyrics: bool,
    /// The album card (only per screen; the shared look always has it).
    pub stage_card: bool,
    pub stage_dock: bool,
    pub stage_motion: bool,
    pub stage_emoji: bool,
    pub stage_beat: bool,
    pub stage_lyrics_style: String,
    pub stage_clock_style: String,
    pub stage_wallpaper: String,
    pub stage_art_style: String,
    pub stage_dock_style: String,
    pub artwork_colors: bool,
    pub custom_colors: Vec<String>,
}

impl Default for ScreenLook {
    fn default() -> Self {
        Self::from_settings(&Settings::default(), "")
    }
}

impl ScreenLook {
    /// The shared look (the scene settings), for screen `screen`.
    pub fn from_settings(s: &Settings, screen: &str) -> Self {
        Self {
            screen: screen.to_string(),
            rect: None,
            off: false,
            stage_clock: s.stage_clock,
            stage_lyrics: s.stage_lyrics,
            stage_card: true,
            stage_dock: s.stage_dock,
            stage_motion: s.stage_motion,
            stage_emoji: s.stage_emoji,
            stage_beat: s.stage_beat,
            stage_lyrics_style: s.stage_lyrics_style.clone(),
            stage_clock_style: s.stage_clock_style.clone(),
            stage_wallpaper: s.stage_wallpaper.clone(),
            stage_art_style: s.stage_art_style.clone(),
            stage_dock_style: s.stage_dock_style.clone(),
            artwork_colors: s.artwork_colors,
            custom_colors: s.custom_colors.clone(),
        }
    }

    /// Takes `other`'s look; which screen this is (and whether it's off) stays.
    fn take_look(&mut self, other: &ScreenLook) {
        let (screen, rect, off) = (self.screen.clone(), self.rect, self.off);
        *self = other.clone();
        (self.screen, self.rect, self.off) = (screen, rect, off);
    }

    /// Writes the look into the shared scene settings ("same on every screen").
    fn write_to(&self, s: &mut Settings) {
        s.stage_clock = self.stage_clock;
        s.stage_lyrics = self.stage_lyrics;
        s.stage_dock = self.stage_dock;
        s.stage_motion = self.stage_motion;
        s.stage_emoji = self.stage_emoji;
        s.stage_beat = self.stage_beat;
        s.stage_lyrics_style.clone_from(&self.stage_lyrics_style);
        s.stage_clock_style.clone_from(&self.stage_clock_style);
        s.stage_wallpaper.clone_from(&self.stage_wallpaper);
        s.stage_art_style.clone_from(&self.stage_art_style);
        s.stage_dock_style.clone_from(&self.stage_dock_style);
        s.artwork_colors = self.artwork_colors;
        s.custom_colors.clone_from(&self.custom_colors);
    }
}

/// Repairs a hand-edited list: no blank or repeated screens, known styles,
/// good colours, at most [`MAX_SCREENS`].
pub fn sanitize(list: &mut Vec<ScreenLook>) {
    let mut seen: Vec<String> = Vec::new();
    list.retain_mut(|l| {
        let name = l.screen.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME || seen.iter().any(|s| s == name) {
            return false;
        }
        l.screen = name.to_string();
        seen.push(l.screen.clone());
        if !settings::lyrics_style_ok(&l.stage_lyrics_style) {
            l.stage_lyrics_style = "bold".to_string();
        }
        if !settings::clock_style_ok(&l.stage_clock_style) {
            l.stage_clock_style = "outline".to_string();
        }
        if !settings::wallpaper_ok(&l.stage_wallpaper) {
            l.stage_wallpaper = "art".to_string();
        }
        if !settings::art_style_ok(&l.stage_art_style) {
            l.stage_art_style = "tilt".to_string();
        }
        if !settings::dock_style_ok(&l.stage_dock_style) {
            l.stage_dock_style = "bar".to_string();
        }
        settings::fix_colors(&mut l.custom_colors);
        if l.rect.is_some_and(|[_, _, w, h]| w <= 0 || h <= 0) {
            l.rect = None;
        }
        true
    });
    // Keep the newest (they're added at the end).
    if list.len() > MAX_SCREENS {
        list.drain(..list.len() - MAX_SCREENS);
    }
}

/// The look for the screen called `name` at `rect`: the one made at that
/// spot, else the one made for that name. (Windows can number the screens
/// differently after a restart or a dock change; where a screen sits keeps.)
pub fn find<'a>(looks: &'a [ScreenLook], name: &str, rect: [i32; 4]) -> Option<&'a ScreenLook> {
    looks
        .iter()
        .find(|l| l.rect == Some(rect))
        .or_else(|| looks.iter().find(|l| l.screen == name))
}

/// The look a scene on that screen draws with, when each screen has its own.
pub fn look_for<'a>(s: &'a Settings, name: &str, rect: [i32; 4]) -> Option<&'a ScreenLook> {
    if s.stage_each_screen {
        find(&s.screen_looks, name, rect)
    } else {
        None
    }
}

/// Adds the look, or replaces the one for the same screen.
fn upsert(list: &mut Vec<ScreenLook>, look: ScreenLook) {
    match list.iter_mut().find(|l| l.screen == look.screen) {
        Some(l) => {
            let rect = l.rect;
            *l = look;
            l.rect = l.rect.or(rect);
        }
        None => list.push(look),
    }
}

/// The wallpaper's own look (the page keeps it), so "each screen its own"
/// starts from what the wallpaper showed.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Seed {
    pub stage_lyrics_style: Option<String>,
    pub stage_clock_style: Option<String>,
    pub stage_wallpaper: Option<String>,
    pub stage_lyrics: Option<bool>,
    pub stage_emoji: Option<bool>,
    pub stage_clock: Option<bool>,
    pub stage_motion: Option<bool>,
    pub stage_beat: Option<bool>,
}

impl Seed {
    fn apply(&self, l: &mut ScreenLook) {
        let text = |to: &mut String, v: &Option<String>| {
            if let Some(v) = v {
                to.clone_from(v);
            }
        };
        text(&mut l.stage_lyrics_style, &self.stage_lyrics_style);
        text(&mut l.stage_clock_style, &self.stage_clock_style);
        text(&mut l.stage_wallpaper, &self.stage_wallpaper);
        for (to, v) in [
            (&mut l.stage_lyrics, self.stage_lyrics),
            (&mut l.stage_emoji, self.stage_emoji),
            (&mut l.stage_clock, self.stage_clock),
            (&mut l.stage_motion, self.stage_motion),
            (&mut l.stage_beat, self.stage_beat),
        ] {
            if let Some(v) = v {
                *to = v;
            }
        }
    }
}

/// Switches "each screen its own" on or off.
/// On: every connected screen without a look gets one, from the shared look
/// (with `seed` on top). Off: the shared look becomes screen `from`'s, so what
/// you saw on it carries on everywhere.
fn set_each(
    s: &mut Settings,
    on: bool,
    screens: &[(String, [i32; 4])],
    seed: Option<&Seed>,
    from: Option<&str>,
) {
    if on {
        for (name, rect) in screens {
            let known = find(&s.screen_looks, name, *rect).map(|l| l.screen.clone());
            match known {
                Some(id) => {
                    if let Some(l) = s.screen_looks.iter_mut().find(|l| l.screen == id) {
                        l.rect = Some(*rect);
                    }
                }
                None => {
                    let mut l = ScreenLook::from_settings(s, name);
                    l.rect = Some(*rect);
                    if let Some(seed) = seed {
                        seed.apply(&mut l);
                    }
                    s.screen_looks.push(l);
                }
            }
        }
    } else if let Some(from) = from
        && let Some(l) = s.screen_looks.iter().find(|l| l.screen == from).cloned()
    {
        l.write_to(s);
    }
    s.stage_each_screen = on;
}

fn connected(app: &AppHandle) -> Vec<(String, [i32; 4])> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .filter_map(|m| {
            let (p, z) = (m.position(), m.size());
            Some((
                m.name()?.clone(),
                [p.x, p.y, z.width as i32, z.height as i32],
            ))
        })
        .collect()
}

#[tauri::command]
pub async fn set_each_screen(
    on: bool,
    seed: Option<Seed>,
    from: Option<String>,
    app: AppHandle,
) -> Result<Settings, String> {
    let mut s = crate::current_settings(&app);
    set_each(&mut s, on, &connected(&app), seed.as_ref(), from.as_deref());
    crate::save_settings(s, &app)
}

#[tauri::command]
pub async fn set_screen_look(look: ScreenLook, app: AppHandle) -> Result<Settings, String> {
    let mut s = crate::current_settings(&app);
    upsert(&mut s.screen_looks, look);
    crate::save_settings(s, &app)
}

/// "Use this look on every screen".
#[tauri::command]
pub async fn screen_look_everywhere(screen: String, app: AppHandle) -> Result<Settings, String> {
    let mut s = crate::current_settings(&app);
    let Some(from) = s.screen_looks.iter().find(|l| l.screen == screen).cloned() else {
        return Err("That screen has no look of its own yet.".into());
    };
    for l in &mut s.screen_looks {
        l.take_look(&from);
    }
    crate::save_settings(s, &app)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(screen: &str) -> ScreenLook {
        ScreenLook {
            screen: screen.into(),
            ..Default::default()
        }
    }

    #[test]
    fn sanitize_repairs_bad_looks() {
        let mut list = vec![
            ScreenLook {
                stage_lyrics_style: "nope".into(),
                stage_wallpaper: "<script>".into(),
                custom_colors: vec!["red".into()],
                rect: Some([0, 0, 0, 100]),
                ..look(r"\\.\DISPLAY1")
            },
            look(r"\\.\DISPLAY1"),
            look("   "),
        ];
        sanitize(&mut list);
        assert_eq!(list.len(), 1, "blank and repeated screens go");
        let l = &list[0];
        assert_eq!(l.stage_lyrics_style, "bold");
        assert_eq!(l.stage_wallpaper, "art");
        assert_eq!(l.custom_colors, Settings::default().custom_colors);
        assert_eq!(l.rect, None);
    }

    #[test]
    fn sanitize_caps_the_list() {
        let mut list: Vec<_> = (0..12).map(|i| look(&format!("S{i}"))).collect();
        sanitize(&mut list);
        assert_eq!(list.len(), MAX_SCREENS);
        assert_eq!(list[0].screen, "S4", "the newest stay");
    }

    #[test]
    fn find_prefers_where_the_screen_is() {
        let a = ScreenLook {
            rect: Some([0, 0, 2560, 1440]),
            ..look("D1")
        };
        let b = ScreenLook {
            rect: Some([2560, 0, 1920, 1080]),
            ..look("D2")
        };
        let looks = [a, b];
        // Windows swapped the numbers: the screen at 2560,0 is now "D1".
        assert_eq!(
            find(&looks, "D1", [2560, 0, 1920, 1080]).unwrap().screen,
            "D2"
        );
        // A new resolution: found by name.
        assert_eq!(find(&looks, "D1", [0, 0, 1920, 1080]).unwrap().screen, "D1");
        assert!(find(&looks, "D3", [9, 9, 9, 9]).is_none());
    }

    #[test]
    fn each_screen_on_makes_missing_looks_and_off_keeps_them() {
        let mut s = Settings {
            stage_wallpaper: "aurora".into(),
            ..Default::default()
        };
        s.screen_looks.push(ScreenLook {
            stage_wallpaper: "ascii".into(),
            ..look("D2")
        });
        let screens = [
            ("D1".to_string(), [0, 0, 100, 100]),
            ("D2".to_string(), [100, 0, 100, 100]),
        ];
        let seed = Seed {
            stage_lyrics_style: Some("spark".into()),
            ..Default::default()
        };
        set_each(&mut s, true, &screens, Some(&seed), None);
        assert!(s.stage_each_screen);
        assert_eq!(s.screen_looks.len(), 2);
        let d1 = s.screen_looks.iter().find(|l| l.screen == "D1").unwrap();
        assert_eq!(
            d1.stage_wallpaper, "aurora",
            "a new look starts from the shared one"
        );
        assert_eq!(
            d1.stage_lyrics_style, "spark",
            "with the wallpaper's own on top"
        );
        let d2 = s.screen_looks.iter().find(|l| l.screen == "D2").unwrap();
        assert_eq!(d2.stage_wallpaper, "ascii", "an existing look is kept");
        assert_eq!(d2.rect, Some([100, 0, 100, 100]));

        set_each(&mut s, false, &screens, None, Some("D2"));
        assert!(!s.stage_each_screen);
        assert_eq!(
            s.stage_wallpaper, "ascii",
            "the shared look becomes the picked screen's"
        );
        assert_eq!(s.screen_looks.len(), 2, "the looks are remembered");
        assert_eq!(look_for(&s, "D2", [100, 0, 100, 100]), None, "but not used");
    }

    #[test]
    fn everywhere_keeps_which_screen_it_is() {
        let mut a = look("A");
        a.off = true;
        let b = ScreenLook {
            stage_clock_style: "minimal".into(),
            ..look("B")
        };
        a.take_look(&b);
        assert_eq!((a.screen.as_str(), a.off), ("A", true));
        assert_eq!(a.stage_clock_style, "minimal");
    }

    #[test]
    fn old_settings_have_no_looks() {
        let s: Settings = serde_json::from_str(r#"{"stageWallpaper": "silk"}"#).unwrap();
        assert!(!s.stage_each_screen);
        assert!(s.screen_looks.is_empty());
    }
}
