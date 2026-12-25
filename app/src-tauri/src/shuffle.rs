//! Shuffle: on every new song, each section you switched on picks one of its
//! ticked looks at random (never the same one twice in a row when two or more
//! are ticked). Only the ticks are saved. Nothing is remembered per song.
//! Every screen has its own ticks, in each of the scene's two places
//! (`screens`); the light is one for all of them.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::settings::{
    Settings, art_style_ok, clock_style_ok, dock_style_ok, lyrics_style_ok, wallpaper_ok,
};

/// One section's shuffle: whether it rolls on a new song, and the looks in
/// its rotation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Section {
    pub on: bool,
    pub picks: Vec<String>,
}

/// The six sections that can shuffle.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Shuffle {
    pub lyrics: Section,
    pub wallpaper: Section,
    pub light: Section,
    pub art: Section,
    pub clock: Section,
    pub dock: Section,
}

const MAX_PICKS: usize = 40;

fn light_ok(v: &str) -> bool {
    crate::presets::glow_effect(v).is_some()
}

impl Shuffle {
    /// Drops unknown or repeated looks, so a bad file can't break a roll.
    pub fn sanitize(&mut self) {
        fn clean(s: &mut Section, ok: fn(&str) -> bool) {
            let mut seen = Vec::<String>::new();
            for p in s.picks.drain(..) {
                if ok(&p) && !seen.contains(&p) && seen.len() < MAX_PICKS {
                    seen.push(p);
                }
            }
            s.picks = seen;
        }
        clean(&mut self.lyrics, lyrics_style_ok);
        clean(&mut self.wallpaper, wallpaper_ok);
        clean(&mut self.light, light_ok);
        clean(&mut self.art, art_style_ok);
        clean(&mut self.clock, clock_style_ok);
        clean(&mut self.dock, dock_style_ok);
    }

    /// Takes over the scene's sections; the light is one for every screen.
    pub fn take_scene(&mut self, own: &Shuffle) {
        *self = Shuffle {
            light: self.light.clone(),
            ..own.clone()
        };
    }
}

/// A cheap random number (nothing here needs to be unpredictable).
fn random() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    let n = COUNTER.fetch_add(0xA076_1D64_78BD_642F, Ordering::Relaxed);
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let mut x = n ^ t.rotate_left(17) ^ 0xD6E8_FEB8_6659_FD93;
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 33;
    x = x.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    x ^ (x >> 33)
}

/// Picks the next look: one of `picks`, but not `current` when there is a
/// choice. None when nothing is ticked.
pub fn choose(picks: &[String], current: &str, r: u64) -> Option<String> {
    let others: Vec<&String> = picks.iter().filter(|p| p.as_str() != current).collect();
    let pool: Vec<&String> = if others.is_empty() {
        picks.iter().collect()
    } else {
        others
    };
    if pool.is_empty() {
        return None;
    }
    Some(pool[(r % pool.len() as u64) as usize].clone())
}

/// The current light shape's id (e.g. "lava-lamp").
fn current_light(app: &AppHandle) -> String {
    use tauri::Manager;
    let themes = app.state::<std::sync::Arc<crate::ThemeService>>();
    serde_json::to_value(themes.current().glow.effect)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Rolls every section that is switched on (or just `only`, whether it is on
/// or not, for the roll-now buttons), each screen from its own ticks, in the
/// place the scene is in. `from`: the place and screen of the page that asked.
pub fn roll(app: &AppHandle, only: Option<&str>, from: Option<(bool, Option<&str>)>) {
    let now = crate::current_settings(app);
    let (wallpaper, screen) = from.unwrap_or_else(|| (crate::screens::in_wallpaper(&now), None));
    let screens = if now.stage_each_screen {
        crate::screens::connected(app)
    } else {
        Vec::new()
    };
    let turn = |s: &mut Settings| {
        crate::screens::roll(s, wallpaper, &screens, only, screen, random);
    };
    let mut next = now.clone();
    turn(&mut next);
    if next != now {
        crate::update_settings(app, turn);
    }
    if only.map_or(now.shuffle.light.on, |o| o == "light")
        && let Some(l) = choose(&now.shuffle.light.picks, &current_light(app), random())
    {
        crate::presets::set_glow(app, Some(&l), None);
    }
}

#[tauri::command]
pub fn shuffle_roll(
    app: AppHandle,
    section: Option<String>,
    wallpaper: Option<bool>,
    screen: Option<String>,
) {
    roll(
        &app,
        section.as_deref(),
        wallpaper.map(|w| (w, screen.as_deref())),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn never_repeats_with_two_or_more() {
        let picks = v(&["a", "b", "c"]);
        for r in 0..200u64 {
            assert_ne!(choose(&picks, "b", r).unwrap(), "b");
        }
        let two = v(&["x", "y"]);
        for r in 0..50u64 {
            assert_eq!(choose(&two, "x", r).unwrap(), "y");
        }
    }

    #[test]
    fn one_tick_stays_and_none_does_nothing() {
        assert_eq!(choose(&v(&["a"]), "a", 7).unwrap(), "a");
        assert_eq!(choose(&v(&["a"]), "z", 7).unwrap(), "a");
        assert!(choose(&[], "a", 7).is_none());
    }

    #[test]
    fn every_pick_comes_up() {
        let picks = v(&["a", "b", "c", "d"]);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..200 {
            seen.insert(choose(&picks, "none", random()).unwrap());
        }
        assert_eq!(seen.len(), 4);
    }

    #[test]
    fn sanitize_drops_unknown_and_repeats() {
        let mut s = Shuffle::default();
        s.lyrics.picks = v(&["bold", "bold", "nope", "stars"]);
        s.dock.picks = v(&["bar", "orb", "side"]);
        s.sanitize();
        assert_eq!(s.lyrics.picks, v(&["bold", "stars"]));
        assert_eq!(s.dock.picks, v(&["bar", "orb"]));
    }
}
