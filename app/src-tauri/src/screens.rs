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
//!
//! The scene's two places never share a look: "behind your windows" uses the
//! shared settings and `screen_looks`, "as your wallpaper" uses `wall_look`
//! and `wall_looks`. Commands are told which place they are for, so a change
//! that arrives while the place is being switched can't land in the other one.

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::settings::{self, Settings};
use crate::shuffle::Shuffle;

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
    /// The album card.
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
    /// This screen's own shuffle (`light` is unused: the glow is one for
    /// every screen). None until it's filled from the shared one.
    #[serde(default)]
    pub shuffle: Option<Shuffle>,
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
            stage_card: s.stage_card,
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
            shuffle: Some(s.shuffle.clone()),
        }
    }

    /// The wallpaper's look when every screen shows the same one. Until it has
    /// its own, it starts from the scene behind the windows.
    pub fn wall(s: &Settings) -> Self {
        s.wall_look
            .clone()
            .unwrap_or_else(|| Self::from_settings(s, ""))
    }

    /// Takes `other`'s look; which screen this is, whether it's off and its
    /// own shuffle stay.
    fn take_look(&mut self, other: &ScreenLook) {
        let keep = (
            std::mem::take(&mut self.screen),
            self.rect,
            self.off,
            self.shuffle.take(),
        );
        *self = other.clone();
        (self.screen, self.rect, self.off, self.shuffle) = keep;
    }

    /// Writes the look into the shared scene settings ("same on every screen").
    pub fn write_to(&self, s: &mut Settings) {
        s.stage_clock = self.stage_clock;
        s.stage_lyrics = self.stage_lyrics;
        s.stage_card = self.stage_card;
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

/// The scene sits (or would sit) under the desktop icons.
pub fn in_wallpaper(s: &Settings) -> bool {
    cfg!(windows) && s.stage_layer == "wallpaper"
}

/// Every screen's look in one of the two places.
pub fn looks(s: &Settings, wallpaper: bool) -> &Vec<ScreenLook> {
    if wallpaper {
        &s.wall_looks
    } else {
        &s.screen_looks
    }
}

pub fn looks_mut(s: &mut Settings, wallpaper: bool) -> &mut Vec<ScreenLook> {
    if wallpaper {
        &mut s.wall_looks
    } else {
        &mut s.screen_looks
    }
}

/// Settings from before the wallpaper had its own looks: it keeps what it
/// showed, and looks without a shuffle start from the shared one.
pub fn bring_up_to_date(s: &mut Settings) {
    if s.wall_looks.is_empty() {
        s.wall_looks.clone_from(&s.screen_looks);
    }
    let shared = &s.shuffle;
    for l in s
        .screen_looks
        .iter_mut()
        .chain(&mut s.wall_looks)
        .chain(&mut s.wall_look)
    {
        l.shuffle.get_or_insert_with(|| shared.clone()).sanitize();
    }
}

/// Repairs the wallpaper's shared look; it has no screen of its own.
pub fn sanitize_wall(look: &mut Option<ScreenLook>) {
    if let Some(l) = look.take() {
        let mut one = vec![ScreenLook {
            screen: "*".into(),
            ..l
        }];
        sanitize(&mut one);
        *look = one.pop().map(|l| ScreenLook {
            screen: String::new(),
            rect: None,
            off: false,
            ..l
        });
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
pub fn look_for<'a>(
    s: &'a Settings,
    wallpaper: bool,
    name: &str,
    rect: [i32; 4],
) -> Option<&'a ScreenLook> {
    if s.stage_each_screen {
        find(looks(s, wallpaper), name, rect)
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

/// The look older versions kept for the wallpaper in the page's own storage,
/// brought over once (`start_wall_look`).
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

/// Switches "each screen its own" on or off, for both places.
/// On: every connected screen without a look gets one, from the place's shared
/// look. Off: each place's shared look becomes screen `from`'s there, so what
/// you saw on it carries on everywhere.
fn set_each(s: &mut Settings, on: bool, screens: &[(String, [i32; 4])], from: Option<&str>) {
    if on {
        for wallpaper in [false, true] {
            let shared = if wallpaper {
                // Its own styles, in the colours in use now.
                ScreenLook {
                    artwork_colors: s.artwork_colors,
                    custom_colors: s.custom_colors.clone(),
                    ..ScreenLook::wall(s)
                }
            } else {
                ScreenLook::from_settings(s, "")
            };
            let list = looks_mut(s, wallpaper);
            for (name, rect) in screens {
                let known = find(list, name, *rect).map(|l| l.screen.clone());
                match known {
                    Some(id) => {
                        if let Some(l) = list.iter_mut().find(|l| l.screen == id) {
                            l.rect = Some(*rect);
                        }
                    }
                    None => list.push(ScreenLook {
                        screen: name.clone(),
                        rect: Some(*rect),
                        ..shared.clone()
                    }),
                }
            }
        }
    } else if let Some(from) = from {
        let pick = |list: &[ScreenLook]| list.iter().find(|l| l.screen == from).cloned();
        let (window, wall) = (pick(&s.screen_looks), pick(&s.wall_looks));
        // The colours are one for both places here: those of the place in use.
        let colors = if in_wallpaper(s) { &wall } else { &window }
            .as_ref()
            .map(|l| (l.artwork_colors, l.custom_colors.clone()));
        if let Some(l) = window {
            l.write_to(s);
            if let Some(own) = l.shuffle {
                s.shuffle.take_scene(&own);
            }
        }
        if let Some(l) = wall {
            s.wall_look = Some(l);
        }
        if let Some((album, custom)) = colors {
            s.artwork_colors = album;
            s.custom_colors = custom;
        }
    }
    s.stage_each_screen = on;
}

/// Gives the shuffled sections their next look in one place: the place in use.
/// `only`: just that section, whether it's on or not (the roll-now button).
/// `screen`: just that screen. The glow isn't a look of the scene
/// (`shuffle::roll` does it).
pub fn roll(
    s: &mut Settings,
    wallpaper: bool,
    screens: &[(String, [i32; 4])],
    only: Option<&str>,
    screen: Option<&str>,
    mut random: impl FnMut() -> u64,
) {
    if !s.stage_each_screen {
        let mut l = if wallpaper {
            ScreenLook::wall(s)
        } else {
            ScreenLook::from_settings(s, "")
        };
        if !roll_look(&mut l, only, &mut random) {
            return;
        }
        if wallpaper {
            s.wall_look = Some(l);
        } else {
            l.write_to(s);
        }
        return;
    }
    let list = looks_mut(s, wallpaper);
    let here: Vec<String> = screens
        .iter()
        .filter_map(|(name, rect)| find(list, name, *rect).map(|l| l.screen.clone()))
        .collect();
    for l in list.iter_mut() {
        let wanted = match screen {
            Some(id) => l.screen == id,
            None => !l.off && here.contains(&l.screen),
        };
        if wanted {
            roll_look(l, only, &mut random);
        }
    }
}

/// Whether anything changed.
fn roll_look(l: &mut ScreenLook, only: Option<&str>, random: &mut impl FnMut() -> u64) -> bool {
    let Some(shuffle) = l.shuffle.clone() else {
        return false;
    };
    let mut changed = false;
    for (name, section, now) in [
        ("lyrics", &shuffle.lyrics, &mut l.stage_lyrics_style),
        ("wallpaper", &shuffle.wallpaper, &mut l.stage_wallpaper),
        ("art", &shuffle.art, &mut l.stage_art_style),
        ("clock", &shuffle.clock, &mut l.stage_clock_style),
        ("dock", &shuffle.dock, &mut l.stage_dock_style),
    ] {
        let wanted = only.map_or(section.on, |o| o == name);
        if wanted
            && let Some(next) = crate::shuffle::choose(&section.picks, now, random())
            && next != *now
        {
            *now = next;
            changed = true;
        }
    }
    changed
}

pub fn connected(app: &AppHandle) -> Vec<(String, [i32; 4])> {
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
    from: Option<String>,
    app: AppHandle,
) -> Result<Settings, String> {
    let mut s = crate::current_settings(&app);
    set_each(&mut s, on, &connected(&app), from.as_deref());
    crate::save_settings(s, &app)
}

/// One screen's look in one place.
#[tauri::command]
pub async fn set_screen_look(
    look: ScreenLook,
    wallpaper: bool,
    app: AppHandle,
) -> Result<Settings, String> {
    let mut s = crate::current_settings(&app);
    upsert(looks_mut(&mut s, wallpaper), look);
    crate::save_settings(s, &app)
}

/// The wallpaper's look when every screen shows the same one.
#[tauri::command]
pub async fn set_wall_look(look: ScreenLook, app: AppHandle) -> Result<Settings, String> {
    let mut s = crate::current_settings(&app);
    s.wall_look = Some(look);
    crate::save_settings(s, &app)
}

/// The wallpaper gets a look of its own the first time it shows: a copy of the
/// scene behind the windows, with `seed` (what an older version kept) on top.
#[tauri::command]
pub async fn start_wall_look(seed: Option<Seed>, app: AppHandle) -> Result<Settings, String> {
    let mut s = crate::current_settings(&app);
    if s.wall_look.is_some() {
        return Ok(s);
    }
    let mut look = ScreenLook::from_settings(&s, "");
    if let Some(seed) = seed {
        seed.apply(&mut look);
    }
    s.wall_look = Some(look);
    crate::save_settings(s, &app)
}

/// "Use this look on every screen".
#[tauri::command]
pub async fn screen_look_everywhere(
    screen: String,
    wallpaper: bool,
    app: AppHandle,
) -> Result<Settings, String> {
    let mut s = crate::current_settings(&app);
    let list = looks_mut(&mut s, wallpaper);
    let Some(from) = list.iter().find(|l| l.screen == screen).cloned() else {
        return Err("That screen has no look of its own yet.".into());
    };
    for l in list {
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

    /// "None" (the user's own wallpaper shows) is kept, and each screen has
    /// its own; anything unknown becomes the album art.
    #[test]
    fn a_screen_can_have_no_background() {
        let look = |screen: &str, wall: &str| ScreenLook {
            screen: screen.into(),
            stage_wallpaper: wall.into(),
            ..ScreenLook::from_settings(&Settings::default(), "")
        };
        let mut list = vec![look("A", "none"), look("B", "silk"), look("C", "nothing")];
        sanitize(&mut list);
        let walls: Vec<_> = list.iter().map(|l| l.stage_wallpaper.as_str()).collect();
        assert_eq!(walls, ["none", "silk", "art"]);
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
        set_each(&mut s, true, &screens, None);
        assert!(s.stage_each_screen);
        assert_eq!(s.screen_looks.len(), 2);
        let d1 = s.screen_looks.iter().find(|l| l.screen == "D1").unwrap();
        assert_eq!(
            d1.stage_wallpaper, "aurora",
            "a new look starts from the shared one"
        );
        let d2 = s.screen_looks.iter().find(|l| l.screen == "D2").unwrap();
        assert_eq!(d2.stage_wallpaper, "ascii", "an existing look is kept");
        assert_eq!(d2.rect, Some([100, 0, 100, 100]));

        set_each(&mut s, false, &screens, Some("D2"));
        assert!(!s.stage_each_screen);
        assert_eq!(
            s.stage_wallpaper, "ascii",
            "the shared look becomes the picked screen's"
        );
        assert_eq!(s.screen_looks.len(), 2, "the looks are remembered");
        assert_eq!(
            look_for(&s, false, "D2", [100, 0, 100, 100]),
            None,
            "but not used"
        );
    }

    fn picks(a: &[&str]) -> crate::shuffle::Section {
        crate::shuffle::Section {
            on: true,
            picks: a.iter().map(|v| v.to_string()).collect(),
        }
    }

    #[test]
    fn older_settings_give_the_wallpaper_what_it_showed() {
        let s: Settings = serde_json::from_str(
            r#"{"stageEachScreen": true, "shuffle": {"clock": {"on": true, "picks": ["flip"]}},
                "screenLooks": [{"screen": "D1", "stageWallpaper": "aurora"}]}"#,
        )
        .unwrap();
        let s = s.sanitized();
        assert_eq!(s.wall_looks, s.screen_looks);
        assert_eq!(s.wall_looks[0].stage_wallpaper, "aurora");
        let own = s.wall_looks[0].shuffle.as_ref().unwrap();
        assert_eq!(own.clock, picks(&["flip"]), "from the shared shuffle");
        // Only once: from here on they're two.
        let mut s = s;
        s.screen_looks[0].stage_wallpaper = "silk".into();
        let s = s.sanitized();
        assert_eq!(s.wall_looks[0].stage_wallpaper, "aurora");
    }

    #[test]
    fn one_look_everywhere_goes_back_to_each_places_own() {
        let mut s = Settings {
            stage_layer: "wallpaper".into(),
            ..Default::default()
        };
        let screens = [("D1".to_string(), [0, 0, 100, 100])];
        s.wall_look = Some(ScreenLook {
            stage_wallpaper: "silk".into(),
            ..look("")
        });
        set_each(&mut s, true, &screens, None);
        assert_eq!(s.wall_looks[0].stage_wallpaper, "silk");
        assert_eq!(s.screen_looks[0].stage_wallpaper, "art");
        s.wall_looks[0].stage_wallpaper = "water".into();
        s.wall_looks[0].artwork_colors = false;
        s.screen_looks[0].stage_wallpaper = "dots".into();
        set_each(&mut s, false, &screens, Some("D1"));
        assert_eq!(s.stage_wallpaper, "dots");
        assert_eq!(s.wall_look.as_ref().unwrap().stage_wallpaper, "water");
        assert_eq!(s.artwork_colors, !cfg!(windows), "the place in use");
    }

    #[test]
    fn every_screen_and_place_rolls_for_itself() {
        let screens = [
            ("D1".to_string(), [0, 0, 100, 100]),
            ("D2".to_string(), [100, 0, 100, 100]),
            ("D3".to_string(), [200, 0, 100, 100]),
        ];
        let mut s = Settings::default();
        set_each(&mut s, true, &screens, None);
        let ticks = |l: &mut ScreenLook, v: &[&str]| {
            l.shuffle.get_or_insert_default().wallpaper = picks(v);
        };
        ticks(&mut s.wall_looks[0], &["silk"]);
        ticks(&mut s.wall_looks[1], &["water"]);
        ticks(&mut s.wall_looks[2], &["dots"]);
        s.wall_looks[2].off = true;
        ticks(&mut s.screen_looks[0], &["frost"]);
        let shown = |s: &Settings, wall| -> Vec<String> {
            looks(s, wall)
                .iter()
                .map(|l| l.stage_wallpaper.clone())
                .collect()
        };
        roll(&mut s, true, &screens, None, None, || 0);
        assert_eq!(shown(&s, true), ["silk", "water", "art"]);
        assert_eq!(shown(&s, false), ["art", "art", "art"]);
        roll(&mut s, false, &screens, None, None, || 0);
        assert_eq!(shown(&s, false), ["frost", "art", "art"]);
        assert_eq!(shown(&s, true), ["silk", "water", "art"]);
        // Roll now: one section on one screen.
        ticks(&mut s.wall_looks[0], &["silk", "ascii"]);
        ticks(&mut s.wall_looks[1], &["water", "ascii"]);
        roll(&mut s, true, &screens, Some("wallpaper"), Some("D2"), || 0);
        assert_eq!(shown(&s, true), ["silk", "ascii", "art"]);
    }

    #[test]
    fn the_shared_wallpaper_rolls_apart_from_the_scene() {
        let mut s = Settings::default();
        s.shuffle.lyrics = picks(&["stars"]);
        s.wall_look = Some(ScreenLook {
            shuffle: Some(Shuffle {
                lyrics: picks(&["rain"]),
                ..Default::default()
            }),
            ..look("")
        });
        roll(&mut s, true, &[], None, None, || 0);
        assert_eq!(s.stage_lyrics_style, "bold");
        assert_eq!(s.wall_look.as_ref().unwrap().stage_lyrics_style, "rain");
        roll(&mut s, false, &[], None, None, || 0);
        assert_eq!(s.stage_lyrics_style, "stars");
        assert_eq!(s.wall_look.as_ref().unwrap().stage_lyrics_style, "rain");
    }

    #[test]
    fn everywhere_keeps_which_screen_it_is() {
        let mut a = look("A");
        a.off = true;
        a.shuffle = Some(Shuffle {
            clock: picks(&["flip"]),
            ..Default::default()
        });
        let b = ScreenLook {
            stage_clock_style: "minimal".into(),
            ..look("B")
        };
        a.take_look(&b);
        assert_eq!((a.screen.as_str(), a.off), ("A", true));
        assert_eq!(a.stage_clock_style, "minimal");
        assert_eq!(a.shuffle.unwrap().clock, picks(&["flip"]), "its own ticks");
    }

    #[test]
    fn old_settings_have_no_looks() {
        let s: Settings = serde_json::from_str(r#"{"stageWallpaper": "silk"}"#).unwrap();
        assert!(!s.stage_each_screen);
        assert!(s.screen_looks.is_empty());
    }
}
