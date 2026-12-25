//! The notch's to-do list, reminders/alarms and focus timer.
//!
//! ```text
//!  notch page ──todo_* / reminder_* / focus_*──► Planner (planner.json)
//!                                                 │
//!  timer thread: sleeps until the next reminder or the end of a focus
//!  stretch (no polling), then:
//!     reminder due ─► alert queued ─► "planner" event, the notch opens it
//!     focus ends   ─► break (its length picked at start, 5 min if not)
//!                  ─► then a "Focus done" alert ("Back to focus" skips it)
//!  Quiet focus: plain reminders wait until the focus stretch is over
//!  (alarms still ring, and so does a countdown: that's the pizza).
//!  A reminder is "at a time" (total_ms 0) or a countdown (can be paused).
//! ```
//! Lives in Rust so a reminder still fires while the notch is hidden, away
//! or switched off (then the hotkey toast says it, and the alert waits).

use std::path::PathBuf;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

/// The break after each focus stretch, unless another length was picked.
const BREAK_MIN: u32 = 5;
const MAX_FOCUS_MIN: u32 = 180;
const MAX_BREAK_MIN: u32 = 60;
/// Done reminders older than this are dropped from the file.
const KEEP_DONE_MS: u64 = 30 * 24 * 3600 * 1000;
const MAX_TEXT: usize = 200;
const MAX_ITEMS: usize = 500;
/// The longest countdown, and what "+5 min" can grow it to.
const MAX_COUNT_MS: u64 = 48 * 3600 * 1000;
/// A reminder's own picture (128 px, as text). The page makes it smaller
/// than this; anything bigger isn't from there.
const MAX_PICTURE: usize = 60_000;
/// The color of a reminder that has none (made before colors came).
const PLAIN_COLOR: [u8; 3] = [255, 125, 112];
/// The light when the break begins and when it's over, like the timer's own
/// colors on the notch.
const BREAK_COLOR: [u8; 3] = [0x7e, 0xe2, 0xa8];
/// (Once a color is picked, that one.)
const FOCUS_COLOR: [u8; 3] = [0xff, 0xb5, 0x47];
/// The break began this short ago: news. Later (the app was closed): not.
const BREAK_NEWS_MS: u64 = 5_000;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Todo {
    pub id: u64,
    pub text: String,
    pub done: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: u64,
    /// When, in ms since 1970 (the page turns local date + time into this).
    pub at_ms: u64,
    pub text: String,
    /// "reminder" or "alarm" (rings until answered).
    pub kind: String,
    /// It went off (or was answered).
    #[serde(default)]
    pub fired: bool,
    /// Which of our icons ("" = the bell), its color "#rrggbb" ("" = plain)
    /// and, in place of the icon, a picture of yours (a small data: URL).
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    /// A countdown: how long it runs in all. 0: it's set to a time.
    #[serde(default)]
    pub total_ms: u64,
    /// The countdown is paused with this much left (`at_ms` means nothing then).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_ms: Option<u64>,
}

impl Reminder {
    fn waiting(&self) -> bool {
        !self.fired && self.paused_ms.is_none()
    }

    fn rgb(&self) -> [u8; 3] {
        rgb(&self.color).unwrap_or(PLAIN_COLOR)
    }

    /// (Re)starts it as a countdown.
    fn count_down(&mut self, ms: u64, now: u64) {
        self.at_ms = now + ms;
        self.total_ms = ms;
        self.paused_ms = None;
        self.fired = false;
    }

    /// Pauses a countdown, or lets it go on.
    fn toggle_pause(&mut self, now: u64) {
        if self.fired || self.total_ms == 0 {
            return;
        }
        match self.paused_ms.take() {
            Some(left) => self.at_ms = now + left,
            None => self.paused_ms = Some(self.at_ms.saturating_sub(now)),
        }
    }

    /// More time on a countdown, paused or not.
    fn add_time(&mut self, ms: u64, now: u64) {
        if self.fired || self.total_ms == 0 {
            return;
        }
        let left = self
            .paused_ms
            .unwrap_or_else(|| self.at_ms.saturating_sub(now));
        let left = (left + ms).min(MAX_COUNT_MS);
        match self.paused_ms.as_mut() {
            Some(p) => *p = left,
            None => self.at_ms = now + left,
        }
        self.total_ms = self.total_ms.max(left);
    }
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// An icon's name as the page sends it, or none if it can't be one.
fn icon(name: String) -> String {
    let known = name.len() <= 24 && name.chars().all(|c| c.is_ascii_alphabetic());
    if known { name } else { String::new() }
}

/// "#rrggbb" as numbers.
fn rgb(color: &str) -> Option<[u8; 3]> {
    let hex = color
        .strip_prefix('#')
        .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// A reminder as the page's form sends it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Form {
    /// The one being changed; none: a new one.
    pub id: Option<u64>,
    pub at_ms: u64,
    pub text: String,
    pub kind: String,
    pub icon: String,
    pub color: String,
    pub picture: Option<String>,
    /// A countdown this long, from now (`at_ms` isn't looked at).
    pub total_ms: u64,
    /// Only its words or looks changed: the countdown runs on as it was.
    pub keep_time: bool,
}

impl Form {
    /// The reminder it makes (without its id), or why not.
    fn read(self, now: u64) -> Result<Reminder, String> {
        let text = clean(&self.text)?;
        let total_ms = self.total_ms.min(MAX_COUNT_MS);
        let at_ms = if total_ms > 0 {
            now + total_ms
        } else {
            self.at_ms
        };
        if at_ms + 60_000 < now {
            return Err("That time has passed".into());
        }
        let picture = self.picture.filter(|p| !p.is_empty());
        if picture.as_ref().is_some_and(|p| !is_picture(p)) {
            return Err("That picture doesn't work here".into());
        }
        Ok(Reminder {
            id: 0,
            at_ms,
            text,
            kind: if self.kind == "alarm" {
                "alarm"
            } else {
                "reminder"
            }
            .into(),
            fired: false,
            icon: icon(self.icon),
            color: rgb(&self.color).map(hex).unwrap_or_default(),
            picture,
            total_ms,
            paused_ms: None,
        })
    }
}

/// Only a small picture made by our page: nothing that could point elsewhere
/// or break out of where it's shown.
fn is_picture(p: &str) -> bool {
    p.len() <= MAX_PICTURE
        && ["webp", "png", "jpeg"]
            .iter()
            .find_map(|t| p.strip_prefix(&format!("data:image/{t};base64,")))
            .is_some_and(|b| {
                !b.is_empty()
                    && b.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'='))
            })
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Focus {
    pub task: String,
    /// The to-do it's for, if any ("Mark it done").
    pub todo_id: Option<u64>,
    pub minutes: u32,
    /// "focus" or "break".
    pub phase: String,
    pub ends_ms: u64,
    pub total_ms: u64,
    /// Plain reminders wait until the focus stretch is over.
    pub quiet: bool,
    /// How long the break after each stretch lasts (files from before
    /// this was picked: 5).
    #[serde(default = "break_min")]
    pub break_min: u32,
    /// "Take the break now" was pressed: no sound or light for it.
    #[serde(default)]
    pub by_hand: bool,
}

impl Focus {
    /// Longer, up to the longest there is.
    fn more(&mut self, minutes: u32) {
        let most = u64::from(MAX_FOCUS_MIN) * 60_000;
        let ms = (u64::from(minutes.min(MAX_FOCUS_MIN)) * 60_000)
            .min(most.saturating_sub(self.total_ms));
        self.ends_ms += ms;
        self.total_ms += ms;
        if self.phase == "focus" {
            self.minutes += (ms / 60_000) as u32;
        }
    }
}

fn break_min() -> u32 {
    BREAK_MIN
}

/// The focus choices used last time, offered again next time.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Last {
    pub minutes: u32,
    pub break_min: u32,
    pub quiet: bool,
    /// Its icon and color, also those of the stretch that runs now.
    pub icon: String,
    pub color: String,
}

impl Default for Last {
    fn default() -> Self {
        Self {
            minutes: 25,
            break_min: BREAK_MIN,
            quiet: true,
            icon: "Clock".into(),
            color: hex(FOCUS_COLOR),
        }
    }
}

/// Something the notch should open by itself.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    /// "reminder", "alarm" or "focus" (a focus stretch and its break are over).
    pub kind: String,
    /// The reminder's id, or the to-do's for "focus".
    pub id: Option<u64>,
    pub text: String,
    pub at_ms: u64,
    /// For "focus": how long it was.
    #[serde(default)]
    pub minutes: u32,
    /// For a countdown: how long it was.
    #[serde(default)]
    pub total_ms: u64,
}

impl Alert {
    /// Quiet focus holds it back (not an alarm, not a countdown).
    fn can_wait(&self) -> bool {
        self.kind == "reminder" && self.total_ms == 0
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Data {
    pub todos: Vec<Todo>,
    pub reminders: Vec<Reminder>,
    pub focus: Option<Focus>,
    pub alerts: Vec<Alert>,
    pub next_id: u64,
    pub last: Last,
}

impl Data {
    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Whether a plain reminder has to wait (quiet focus running).
    fn quiet_now(&self) -> bool {
        self.focus
            .as_ref()
            .is_some_and(|f| f.quiet && f.phase == "focus")
    }

    /// The alert the notch shows now, if any.
    pub fn shown_alert(&self) -> Option<&Alert> {
        let quiet = self.quiet_now();
        self.alerts.iter().find(|a| !(quiet && a.can_wait()))
    }

    /// What the notch's light shines for: the alert on it, else a break that
    /// just began.
    fn bell(&self, now: u64) -> Option<crate::notch_light::Bell> {
        let Some(a) = self.shown_alert() else {
            let f = self.focus.as_ref()?;
            let began = f.ends_ms.saturating_sub(f.total_ms);
            let news = f.phase == "break" && !f.by_hand && now < began + BREAK_NEWS_MS;
            return news.then_some(crate::notch_light::Bell {
                key: (0, began),
                color: BREAK_COLOR,
                brief: true,
            });
        };
        if a.kind == "focus" {
            return Some(crate::notch_light::Bell {
                key: (0, a.at_ms),
                color: rgb(&self.last.color).unwrap_or(FOCUS_COLOR),
                brief: false,
            });
        }
        let id = a.id?;
        let r = self.reminders.iter().find(|r| r.id == id);
        Some(crate::notch_light::Bell {
            key: (id, a.at_ms),
            color: r.map_or(PLAIN_COLOR, Reminder::rgb),
            brief: false,
        })
    }

    /// Adds the reminder, or puts it in place of the one it changes.
    /// `keep_time`: a countdown runs on (or stays paused) as it was.
    fn put(&mut self, id: Option<u64>, mut r: Reminder, keep_time: bool) -> Result<(), String> {
        match self
            .reminders
            .iter_mut()
            .find(|x| Some(x.id) == id && !x.fired)
        {
            Some(old) => {
                r.id = old.id;
                if keep_time && old.total_ms > 0 && r.total_ms > 0 {
                    (r.at_ms, r.total_ms, r.paused_ms) = (old.at_ms, old.total_ms, old.paused_ms);
                }
                *old = r;
            }
            None => {
                if self.reminders.len() >= MAX_ITEMS {
                    return Err("Too many reminders".to_string());
                }
                r.id = self.id();
                self.reminders.push(r);
            }
        }
        self.reminders.sort_by_key(|r| r.at_ms);
        Ok(())
    }

    /// Moves time on to `now`: fires due reminders and focus phases.
    /// Returns the alerts that just became due (for the toast).
    fn advance(&mut self, now: u64) -> Vec<Alert> {
        let mut fresh = Vec::new();
        for r in self.reminders.iter_mut() {
            if r.waiting() && r.at_ms <= now {
                r.fired = true;
                let a = Alert {
                    kind: r.kind.clone(),
                    id: Some(r.id),
                    text: r.text.clone(),
                    at_ms: r.at_ms,
                    minutes: 0,
                    total_ms: r.total_ms,
                };
                fresh.push(a.clone());
                self.alerts.push(a);
            }
        }
        if let Some(f) = self.focus.as_mut()
            && f.ends_ms <= now
        {
            if f.phase == "focus" {
                let ms = u64::from(f.break_min.clamp(1, MAX_BREAK_MIN)) * 60_000;
                f.phase = "break".into();
                f.ends_ms = now + ms;
                f.total_ms = ms;
            } else {
                let a = Alert {
                    kind: "focus".into(),
                    id: f.todo_id,
                    text: f.task.clone(),
                    at_ms: now,
                    minutes: f.minutes,
                    total_ms: 0,
                };
                fresh.push(a.clone());
                self.alerts.push(a);
                self.focus = None;
            }
        }
        // Old answered reminders go.
        self.reminders
            .retain(|r| !r.fired || r.at_ms + KEEP_DONE_MS > now);
        fresh
    }

    /// When the timer thread must wake next.
    fn next_due(&self) -> Option<u64> {
        let r = self
            .reminders
            .iter()
            .filter(|r| r.waiting())
            .map(|r| r.at_ms)
            .min();
        let f = self.focus.as_ref().map(|f| f.ends_ms);
        match (r, f) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
}

pub struct Planner {
    data: Mutex<Data>,
    wake: Condvar,
    path: PathBuf,
    side: Mutex<Side>,
}

/// What focus last did outside the notch, so each change acts once.
#[derive(Default)]
struct Side {
    /// Seen once already (the first look, at start, only takes note).
    ready: bool,
    phase: Option<String>,
    /// Windows Do not disturb asked for, until this end.
    dnd_until: Option<u64>,
    /// What Discord was told: (on a break, ends).
    card: Option<(bool, u64)>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn clean(text: &str) -> Result<String, String> {
    let t: String = text
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TEXT)
        .collect();
    if t.is_empty() {
        Err("Write something first".into())
    } else {
        Ok(t)
    }
}

fn load(path: &PathBuf) -> Data {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

impl Planner {
    fn save(&self, d: &Data) {
        let run = || -> std::io::Result<()> {
            if let Some(dir) = self.path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = self.path.with_extension("json.tmp");
            std::fs::write(
                &tmp,
                serde_json::to_vec_pretty(d).map_err(std::io::Error::other)?,
            )?;
            std::fs::rename(tmp, &self.path)
        };
        if let Err(e) = run() {
            tracing::warn!("planner: could not save: {e}");
        }
    }

    /// Changes the data, saves it, tells the pages and the timer.
    fn change<T>(&self, app: &AppHandle, f: impl FnOnce(&mut Data) -> T) -> T {
        let (out, view) = {
            let mut d = self.data.lock().unwrap_or_else(|e| e.into_inner());
            let out = f(&mut d);
            d.advance(now_ms());
            self.save(&d);
            (out, d.clone())
        };
        self.wake.notify_all();
        publish(app, &view);
        out
    }

    pub fn view(&self) -> Data {
        self.data.lock().map(|d| d.clone()).unwrap_or_default()
    }
}

fn publish(app: &AppHandle, d: &Data) {
    crate::notch::set_alerting(
        app,
        d.shown_alert().map(|a| a.kind.as_str()),
        d.bell(now_ms()),
    );
    focus_effects(app, d);
    let _ = app.emit("planner", d);
}

/// Focus reaching outside the notch: the music rests on the break and comes
/// back with focus, Windows Do not disturb while a quiet stretch runs, and a
/// "Focusing" card on Discord.
fn focus_effects(app: &AppHandle, d: &Data) {
    let Some(planner) = app.try_state::<Planner>() else {
        return;
    };
    let Ok(mut side) = planner.side.lock() else {
        return;
    };
    let phase = d.focus.as_ref().map(|f| f.phase.clone());
    if side.ready && phase != side.phase {
        let was_focus = side.phase.as_deref() == Some("focus");
        match phase.as_deref() {
            Some("break") if was_focus && music(app).1 => {
                crate::transport(app.clone(), "playPause");
            }
            Some("focus") => {
                let (track, playing) = music(app);
                // Back to focus (a new stretch, or 5 more min): music on.
                if track && !playing {
                    crate::transport(app.clone(), "playPause");
                }
            }
            _ => {}
        }
    }
    side.ready = true;
    side.phase = phase;

    let dnd = d
        .focus
        .as_ref()
        .filter(|f| f.quiet && f.phase == "focus")
        .map(|f| f.ends_ms);
    if dnd != side.dnd_until {
        match dnd {
            Some(end) => crate::focus_os::start(end),
            None => crate::focus_os::stop(),
        }
        side.dnd_until = dnd;
    }

    let card = d.focus.as_ref().map(|f| (f.phase == "break", f.ends_ms));
    if card != side.card {
        if let Some(discord) = app.try_state::<crate::discord::Discord>() {
            discord.focus(card);
        }
        side.card = card;
    }
}

/// (a song is there, it's playing)
fn music(app: &AppHandle) -> (bool, bool) {
    app.try_state::<std::sync::Arc<crate::hub::Shared>>()
        .and_then(|s| {
            s.snapshot
                .lock()
                .ok()
                .map(|s| (s.track.is_some(), s.playback.status == "playing"))
        })
        .unwrap_or_default()
}

/// Loads planner.json and starts the timer thread.
pub fn start(app: &AppHandle, dir: PathBuf) {
    let path = dir.join("planner.json");
    let mut data = load(&path);
    // Anything due while Glowtune was closed fires now.
    data.advance(now_ms());
    app.manage(Planner {
        data: Mutex::new(data),
        wake: Condvar::new(),
        path,
        side: Mutex::default(),
    });
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("glowtune-planner".into())
        .spawn(move || run(app));
}

fn run(app: AppHandle) {
    let planner = app.state::<Planner>();
    publish(&app, &planner.view());
    loop {
        // Move time on; tell everyone only if something changed.
        let (changed, fresh, view) = {
            let mut d = planner.data.lock().unwrap_or_else(|e| e.into_inner());
            let before = d.clone();
            let fresh = d.advance(now_ms());
            let changed = *d != before;
            if changed {
                planner.save(&d);
            }
            (changed, fresh, d.clone())
        };
        if changed {
            publish(&app, &view);
        }
        if !fresh.is_empty() && !crate::current_settings(&app).notch_enabled {
            for a in &fresh {
                crate::osd::show(&app, crate::osd::Toast::new("sleep", toast_text(a)));
            }
        }
        // Sleep until the next thing is due, or until something changes.
        // The wait is worked out under the same lock it waits on, so a
        // change made meanwhile can't be missed.
        let d = planner.data.lock().unwrap_or_else(|e| e.into_inner());
        let now = now_ms();
        let wait = d
            .next_due()
            .map(|t| Duration::from_millis(t.saturating_sub(now).clamp(20, 3_600_000)))
            .unwrap_or(Duration::from_secs(3600));
        let _ = planner.wake.wait_timeout(d, wait);
    }
}

fn toast_text(a: &Alert) -> String {
    match a.kind.as_str() {
        "focus" => format!("Focus done · {}", a.text),
        _ if a.total_ms > 0 => format!("Time's up · {}", a.text),
        "alarm" => format!("Alarm · {}", a.text),
        _ => format!("Reminder · {}", a.text),
    }
}

type R<T> = Result<T, String>;

#[tauri::command]
pub fn planner_get(planner: tauri::State<'_, Planner>) -> Data {
    planner.view()
}

#[tauri::command]
pub fn todo_add(text: String, app: AppHandle, planner: tauri::State<'_, Planner>) -> R<()> {
    let text = clean(&text)?;
    planner.change(&app, |d| {
        if d.todos.len() >= MAX_ITEMS {
            return Err("The list is full".to_string());
        }
        let id = d.id();
        d.todos.insert(
            0,
            Todo {
                id,
                text,
                done: false,
            },
        );
        Ok(())
    })
}

#[tauri::command]
pub fn todo_set(id: u64, done: bool, app: AppHandle, planner: tauri::State<'_, Planner>) {
    planner.change(&app, |d| {
        if let Some(t) = d.todos.iter_mut().find(|t| t.id == id) {
            t.done = done;
        }
    });
}

#[tauri::command]
pub fn todo_remove(id: u64, app: AppHandle, planner: tauri::State<'_, Planner>) {
    planner.change(&app, |d| d.todos.retain(|t| t.id != id));
}

/// Clears the ticked ones.
#[tauri::command]
pub fn todo_clear_done(app: AppHandle, planner: tauri::State<'_, Planner>) {
    planner.change(&app, |d| d.todos.retain(|t| !t.done));
}

/// Adds a reminder, or changes one (`item.id`).
#[tauri::command]
pub fn reminder_save(item: Form, app: AppHandle, planner: tauri::State<'_, Planner>) -> R<()> {
    let (id, keep_time) = (item.id, item.keep_time);
    let r = item.read(now_ms())?;
    planner.change(&app, |d| d.put(id, r, keep_time))
}

/// Pauses a countdown, or lets it go on.
#[tauri::command]
pub fn reminder_pause(id: u64, app: AppHandle, planner: tauri::State<'_, Planner>) {
    planner.change(&app, |d| {
        if let Some(r) = d.reminders.iter_mut().find(|r| r.id == id) {
            r.toggle_pause(now_ms());
        }
        d.reminders.sort_by_key(|r| r.at_ms);
    });
}

/// "+5 min" on a countdown.
#[tauri::command]
pub fn reminder_more(id: u64, minutes: u32, app: AppHandle, planner: tauri::State<'_, Planner>) {
    planner.change(&app, |d| {
        if let Some(r) = d.reminders.iter_mut().find(|r| r.id == id) {
            r.add_time(u64::from(minutes.min(24 * 60)) * 60_000, now_ms());
        }
        d.reminders.sort_by_key(|r| r.at_ms);
    });
}

#[tauri::command]
pub fn reminder_remove(id: u64, app: AppHandle, planner: tauri::State<'_, Planner>) {
    planner.change(&app, |d| {
        d.reminders.retain(|r| r.id != id);
        d.alerts
            .retain(|a| !(a.kind != "focus" && a.id == Some(id)));
    });
}

/// The shown alert was answered. `snooze_min` > 0 brings a reminder back
/// later; for "focus", it's "N more minutes".
#[tauri::command]
pub fn alert_answer(
    kind: String,
    id: Option<u64>,
    snooze_min: u32,
    mark_done: bool,
    app: AppHandle,
    planner: tauri::State<'_, Planner>,
) {
    crate::notch::stop_sound();
    planner.change(&app, |d| {
        let Some(i) = d.alerts.iter().position(|a| a.kind == kind && a.id == id) else {
            return;
        };
        let a = d.alerts.remove(i);
        let now = now_ms();
        if a.kind == "focus" {
            if mark_done && let Some(t) = d.todos.iter_mut().find(|t| Some(t.id) == a.id) {
                t.done = true;
            }
            if snooze_min > 0 {
                let ms = u64::from(snooze_min.min(120)) * 60_000;
                d.focus = Some(Focus {
                    task: a.text,
                    todo_id: a.id,
                    minutes: snooze_min,
                    phase: "focus".into(),
                    ends_ms: now + ms,
                    total_ms: ms,
                    quiet: true,
                    break_min: d.last.break_min,
                    by_hand: false,
                });
            }
        } else if snooze_min > 0
            && let Some(r) = d.reminders.iter_mut().find(|r| Some(r.id) == a.id)
        {
            r.count_down(u64::from(snooze_min.min(24 * 60)) * 60_000, now);
            d.reminders.sort_by_key(|r| r.at_ms);
        } else if let Some(r) = d.reminders.iter_mut().find(|r| Some(r.id) == a.id) {
            // Kept a while as done, without its picture.
            r.picture = None;
        }
    });
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn focus_start(
    minutes: u32,
    break_min: Option<u32>,
    task: String,
    todo_id: Option<u64>,
    quiet: bool,
    icon: String,
    color: String,
    app: AppHandle,
    planner: tauri::State<'_, Planner>,
) {
    let minutes = minutes.clamp(1, MAX_FOCUS_MIN);
    let task: String = task.trim().chars().take(MAX_TEXT).collect();
    let ms = u64::from(minutes) * 60_000;
    planner.change(&app, |d| {
        let break_min = break_min
            .unwrap_or(d.last.break_min)
            .clamp(1, MAX_BREAK_MIN);
        d.last = Last {
            minutes,
            break_min,
            quiet,
            icon: self::icon(icon),
            color: hex(rgb(&color).unwrap_or(FOCUS_COLOR)),
        };
        d.focus = Some(Focus {
            task,
            todo_id,
            minutes,
            phase: "focus".into(),
            ends_ms: now_ms() + ms,
            total_ms: ms,
            quiet,
            break_min,
            by_hand: false,
        });
    });
}

#[tauri::command]
pub fn focus_stop(app: AppHandle, planner: tauri::State<'_, Planner>) {
    planner.change(&app, |d| d.focus = None);
}

/// "Take the break now".
#[tauri::command]
pub fn focus_break_now(app: AppHandle, planner: tauri::State<'_, Planner>) {
    planner.change(&app, |d| {
        if let Some(f) = d.focus.as_mut()
            && f.phase == "focus"
        {
            f.ends_ms = now_ms();
            f.by_hand = true;
        }
    });
}

/// "+5 min" on the stretch or the break that runs.
#[tauri::command]
pub fn focus_more(minutes: u32, app: AppHandle, planner: tauri::State<'_, Planner>) {
    planner.change(&app, |d| {
        if let Some(f) = d.focus.as_mut() {
            f.more(minutes);
        }
    });
}

/// "Back to focus": ends the break early and starts the next stretch.
#[tauri::command]
pub fn focus_back(app: AppHandle, planner: tauri::State<'_, Planner>) {
    planner.change(&app, |d| back_to_focus(d, now_ms()));
}

/// The next stretch is as long as the one picked at Start (not the "5 more
/// min" that may have come after it).
fn back_to_focus(d: &mut Data, now: u64) {
    let minutes = d.last.minutes.clamp(1, MAX_FOCUS_MIN);
    if let Some(f) = d.focus.as_mut()
        && f.phase == "break"
    {
        let ms = u64::from(minutes) * 60_000;
        f.minutes = minutes;
        f.phase = "focus".into();
        f.by_hand = false;
        f.ends_ms = now + ms;
        f.total_ms = ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reminder(id: u64, at_ms: u64, kind: &str) -> Reminder {
        Reminder {
            id,
            at_ms,
            text: format!("r{id}"),
            kind: kind.into(),
            fired: false,
            icon: String::new(),
            color: String::new(),
            picture: None,
            total_ms: 0,
            paused_ms: None,
        }
    }

    #[test]
    fn a_due_reminder_becomes_an_alert_once() {
        let mut d = Data {
            reminders: vec![reminder(1, 1_000, "reminder"), reminder(2, 5_000, "alarm")],
            ..Default::default()
        };
        assert_eq!(d.next_due(), Some(1_000));
        assert_eq!(d.advance(2_000).len(), 1);
        assert_eq!(d.advance(3_000).len(), 0);
        assert_eq!(d.next_due(), Some(5_000));
        assert_eq!(d.shown_alert().map(|a| a.id), Some(Some(1)));
    }

    #[test]
    fn focus_then_break_then_done() {
        let mut d = Data {
            focus: Some(Focus {
                task: "Write".into(),
                todo_id: Some(7),
                minutes: 25,
                phase: "focus".into(),
                ends_ms: 10_000,
                total_ms: 10_000,
                quiet: true,
                break_min: BREAK_MIN,
                by_hand: false,
            }),
            ..Default::default()
        };
        assert!(d.advance(10_000).is_empty());
        let f = d.focus.as_ref().unwrap();
        assert_eq!(f.phase, "break");
        assert_eq!(f.ends_ms, 10_000 + 5 * 60_000);
        // The break's own light: for a moment, and not for one taken by hand.
        let b = d.bell(10_100).unwrap();
        assert_eq!((b.key, b.color, b.brief), ((0, 10_000), BREAK_COLOR, true));
        assert!(d.bell(60_000).is_none());
        d.focus.as_mut().unwrap().by_hand = true;
        assert!(d.bell(10_100).is_none());
        let fresh = d.advance(10_000 + 5 * 60_000);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].kind, "focus");
        assert_eq!(fresh[0].id, Some(7));
        assert!(d.focus.is_none());
        // Over: lit until it's answered.
        let b = d.bell(u64::MAX).unwrap();
        assert_eq!((b.color, b.brief), (FOCUS_COLOR, false));
        d.last.color = "#74acff".into();
        assert_eq!(d.bell(u64::MAX).unwrap().color, [0x74, 0xac, 0xff]);
    }

    #[test]
    fn quiet_focus_holds_reminders_but_not_alarms() {
        let mut d = Data {
            reminders: vec![reminder(1, 1_000, "reminder")],
            focus: Some(Focus {
                task: String::new(),
                todo_id: None,
                minutes: 25,
                phase: "focus".into(),
                ends_ms: 99_000,
                total_ms: 99_000,
                quiet: true,
                break_min: BREAK_MIN,
                by_hand: false,
            }),
            ..Default::default()
        };
        d.advance(2_000);
        assert!(d.shown_alert().is_none());
        d.reminders.push(reminder(2, 3_000, "alarm"));
        d.advance(4_000);
        assert_eq!(d.shown_alert().map(|a| a.kind.as_str()), Some("alarm"));
    }

    #[test]
    fn the_picked_break_length_is_used_and_back_to_focus_skips_the_rest() {
        let mut d = Data {
            focus: Some(Focus {
                task: String::new(),
                todo_id: None,
                minutes: 40,
                phase: "focus".into(),
                ends_ms: 1_000,
                total_ms: 1_000,
                quiet: false,
                break_min: 12,
                by_hand: false,
            }),
            last: Last {
                minutes: 40,
                break_min: 12,
                quiet: false,
                ..Default::default()
            },
            ..Default::default()
        };
        d.advance(1_000);
        let f = d.focus.as_ref().unwrap();
        assert_eq!(
            (f.phase.as_str(), f.ends_ms),
            ("break", 1_000 + 12 * 60_000)
        );
        // More time on the break doesn't make it news again, nor the stretch longer.
        let f = d.focus.as_mut().unwrap();
        f.more(5);
        assert_eq!((f.ends_ms, f.minutes), (1_000 + 17 * 60_000, 40));
        assert_eq!(d.bell(1_000).unwrap().key, (0, 1_000));
        back_to_focus(&mut d, 5_000);
        let f = d.focus.as_ref().unwrap();
        assert_eq!(f.phase, "focus");
        assert_eq!((f.ends_ms, f.total_ms), (5_000 + 40 * 60_000, 40 * 60_000));
        // Only from a break: a running stretch is left alone.
        back_to_focus(&mut d, 9_000);
        assert_eq!(d.focus.as_ref().unwrap().ends_ms, 5_000 + 40 * 60_000);
        let f = d.focus.as_mut().unwrap();
        f.more(5);
        assert_eq!((f.minutes, f.total_ms), (45, 45 * 60_000));
        f.more(999);
        assert_eq!(f.minutes, MAX_FOCUS_MIN);
    }

    #[test]
    fn files_from_before_get_a_five_minute_break_and_the_usual_choices() {
        let old = r#"{"focus":{"task":"","todoId":null,"minutes":25,"phase":"focus","endsMs":1,"totalMs":1,"quiet":true}}"#;
        let d: Data = serde_json::from_str(old).unwrap();
        assert_eq!(d.focus.unwrap().break_min, 5);
        assert_eq!(d.last, Last::default());
    }

    #[test]
    fn text_is_trimmed_and_needed() {
        assert_eq!(clean("  hi \n").unwrap(), "hi");
        assert!(clean("   ").is_err());
        assert_eq!(clean(&"x".repeat(500)).unwrap().len(), MAX_TEXT);
    }

    #[test]
    fn old_reminders_still_load() {
        let old = r#"{"reminders":[{"id":1,"atMs":5,"text":"x","kind":"alarm"}],
            "alerts":[{"kind":"alarm","id":1,"text":"x","atMs":5}],"nextId":1}"#;
        let d: Data = serde_json::from_str(old).unwrap();
        assert_eq!(d.reminders[0].rgb(), PLAIN_COLOR);
        assert_eq!(d.bell(0).unwrap().key, (1, 5));
        assert!(!serde_json::to_string(&d).unwrap().contains("picture"));
    }

    #[test]
    fn a_countdown_pauses_grows_and_rings() {
        let mut d = Data::default();
        let form = |text: &str, total_ms| Form {
            text: text.into(),
            color: "#74ACFF".into(),
            icon: "Food".into(),
            total_ms,
            ..Form::default()
        };
        d.put(None, form("pizza", 60_000).read(1_000).unwrap(), false)
            .unwrap();
        assert_eq!(d.next_due(), Some(61_000));
        d.reminders[0].toggle_pause(21_000);
        assert_eq!(d.reminders[0].paused_ms, Some(40_000));
        // Paused, nothing is due, however late it gets.
        assert!(d.next_due().is_none() && d.advance(999_000).is_empty());
        d.reminders[0].add_time(300_000, 999_000);
        assert_eq!(d.reminders[0].total_ms, 340_000);
        d.reminders[0].toggle_pause(1_000_000);
        assert_eq!(d.next_due(), Some(1_340_000));
        // It rings even through a quiet focus stretch, in its color.
        d.focus = Some(Focus {
            task: String::new(),
            todo_id: None,
            minutes: 60,
            phase: "focus".into(),
            ends_ms: 9_000_000,
            total_ms: 1,
            quiet: true,
            break_min: 5,
            by_hand: false,
        });
        d.put(None, reminder(0, 1_340_000, "reminder"), false)
            .unwrap();
        assert_eq!(d.advance(1_340_000).len(), 2);
        assert_eq!(d.shown_alert().unwrap().text, "pizza");
        assert_eq!(d.bell(0).unwrap().color, [0x74, 0xac, 0xff]);
        // A plain one waits, then "at a time" can't be paused.
        d.alerts.retain(|a| a.text != "pizza");
        assert!(d.shown_alert().is_none() && d.bell(0).is_none());
        let mut r = reminder(3, 50, "reminder");
        r.toggle_pause(10);
        r.add_time(10, 10);
        assert_eq!(r, reminder(3, 50, "reminder"));
        // Snoozed, it counts down.
        r.fired = true;
        r.count_down(600_000, 100);
        assert_eq!((r.at_ms, r.total_ms, r.fired), (600_100, 600_000, false));
    }

    #[test]
    fn renaming_a_countdown_leaves_its_time_alone() {
        let form = |text: &str, total_ms| Form {
            text: text.into(),
            total_ms,
            ..Form::default()
        };
        let mut d = Data::default();
        d.put(None, form("tea", 900_000).read(0).unwrap(), false)
            .unwrap();
        let id = Some(d.reminders[0].id);
        // 5 min in, a new name: still due when it was.
        d.put(id, form("green tea", 600_000).read(300_000).unwrap(), true)
            .unwrap();
        let r = &d.reminders[0];
        assert_eq!(
            (&*r.text, r.at_ms, r.total_ms),
            ("green tea", 900_000, 900_000)
        );
        // Paused, it stays paused with the same time left.
        d.reminders[0].toggle_pause(400_000);
        d.put(id, form("black tea", 480_000).read(800_000).unwrap(), true)
            .unwrap();
        assert_eq!(d.reminders[0].paused_ms, Some(500_000));
        // A new length starts it over.
        d.put(id, form("black tea", 60_000).read(800_000).unwrap(), false)
            .unwrap();
        let r = &d.reminders[0];
        assert_eq!((r.at_ms, r.total_ms, r.paused_ms), (860_000, 60_000, None));
    }

    #[test]
    fn changing_a_reminder_keeps_its_place() {
        let mut d = Data::default();
        let form = |text: &str, at_ms| Form {
            at_ms,
            text: text.into(),
            ..Form::default()
        };
        d.put(None, form("a", 500_000).read(0).unwrap(), false)
            .unwrap();
        d.put(None, form("b", 600_000).read(0).unwrap(), false)
            .unwrap();
        let id = d.reminders[0].id;
        d.put(Some(id), form("a2", 700_000).read(0).unwrap(), false)
            .unwrap();
        assert_eq!(d.reminders.len(), 2);
        assert_eq!((d.reminders[1].id, &*d.reminders[1].text), (id, "a2"));
        // Gone off meanwhile: saving it makes a new one.
        d.reminders[1].fired = true;
        d.put(Some(id), form("a3", 800_000).read(0).unwrap(), false)
            .unwrap();
        assert_eq!(d.reminders.len(), 3);
        assert!(form("late", 1).read(500_000).is_err());
    }

    #[test]
    fn only_small_pictures_and_real_colors_get_in() {
        assert!(is_picture("data:image/webp;base64,UklGRg=="));
        for bad in [
            "https://example.com/a.png",
            "data:image/svg+xml;base64,PHN2Zz4=",
            "data:image/png;base64,",
            "data:image/png;base64,ab)url(x",
        ] {
            assert!(!is_picture(bad), "{bad}");
        }
        let big = format!("data:image/png;base64,{}", "A".repeat(MAX_PICTURE));
        assert!(!is_picture(&big));
        assert_eq!(rgb("#0a1b2c"), Some([10, 27, 44]));
        for bad in ["", "red", "#fff", "#12345g", "#+12345", "#1234567"] {
            assert_eq!(rgb(bad), None, "{bad}");
        }
    }
}
