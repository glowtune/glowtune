//! The notch: a small black shape at the top centre of the main screen that
//! shows the song and opens into a little player when the cursor rests on it.
//! On by default (Settings → Player → Notch; Ctrl+Alt+I hides and shows it).
//!
//! ```text
//!  setting on ─► window "notch" (/notch): transparent, topmost, never focused
//!                 │  720×480 logical, but only the drawn shapes take the mouse:
//!                 │  the page sends them (notch_rect), a thread reads the
//!                 │  cursor and turns click-through off only over it
//!                 ├─ "notch-hover"  cursor entered / left the shape
//!                 └─ "notch-state"  hidden by hand (wake strip), away, small
//!  away (the window is hidden, its webview kept small):
//!     a full-screen window in front on that screen, or the desktop scene
//!     running "Behind your windows" (an alert shows anyway; an alarm even
//!     over the full-screen window)
//!  away (only slid up): a window being dragged (Snap layouts live up there)
//!  small: a maximized window in front on that screen
//!  setting off ─► window destroyed, thread parked: costs nothing
//! ```
//! The cursor is read 60 times a second only near the shape, 10 times a
//! second elsewhere, and not at all while the notch is away or off.

// Adapted from Coucou (c) 2026 Louis Raillé, MIT License.

use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

pub const NOTCH: &str = "notch";
/// Logical size of the window: room for the open notch and its shadow.
const SIZE: (f64, f64) = (720.0, 480.0);
/// Around the shape, how far still counts as on it (a click must never miss).
const HIT_MARGIN: f64 = 10.0;
/// A press that began elsewhere and is held this close to the shape (a file
/// dragged from Explorer, most likely) lets the notch take the mouse, so the
/// file can be dropped on Glow.
const DROP_MARGIN: f64 = 140.0;
/// Within this distance of the shape the cursor is read at 60 Hz.
const NEAR: f64 = 260.0;
const NEAR_EVERY: Duration = Duration::from_millis(16);
const FAR_EVERY: Duration = Duration::from_millis(100);
/// While away: only the reasons to come back are checked.
const AWAY_EVERY: Duration = Duration::from_millis(400);
/// How often to look for a full-screen or maximized window in front.
const WATCH_EVERY: Duration = Duration::from_millis(400);
/// How often to check the screen layout (plugged in, rescaled, moved).
const SCREEN_EVERY: Duration = Duration::from_secs(2);

/// The drawn shape in window-logical px, sent by the page.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub(crate) fn contains(&self, x: f64, y: f64, margin: f64) -> bool {
        self.w > 0.0
            && x >= self.x - margin
            && x <= self.x + self.w + margin
            && y >= self.y - margin
            && y <= self.y + self.h + margin
    }

    fn near(&self, x: f64, y: f64) -> bool {
        self.w <= 0.0 || self.contains(x, y, NEAR)
    }
}

/// What the page draws, besides the music.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    /// Hidden by hand (Ctrl+Alt+I, the menu): only the wake strip is left.
    pub hidden: bool,
    /// "fullscreen", "scene" or "drag" while it steps aside.
    pub away: Option<&'static str>,
    /// A maximized window is in front: smaller and quieter.
    pub small: bool,
    /// "notch" (joined to the top edge) or "island" (floating).
    pub shape: String,
    /// "glow", "vinyl" or "none" (the cover).
    pub buddy: String,
    /// "pause" or "click": what opens the notch.
    pub open_on: String,
}

#[derive(Default)]
struct Wanted {
    enabled: bool,
    hidden: bool,
    scene_behind: bool,
    shape: String,
    buddy: String,
    open_on: String,
    /// A reminder, alarm or focus alert is waiting: shown even when hidden
    /// by hand or with the scene behind the windows.
    alerting: bool,
    /// ...and it's an alarm: shown over a full-screen game or video too.
    alarm: bool,
    /// An AI agent waits for a click on its card (agents.rs).
    agent_ask: bool,
}

/// The page is taking typing (a text box has focus): the window may take
/// the keyboard. Off again when the box loses focus or the notch closes.
static KEYBOARD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The window that was in front before typing started, to hand it back after.
static BEFORE_TYPING: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// A slider on the page is being dragged: the notch stays open and keeps the
/// mouse until the button is let go, even if the cursor slips off its edge.
static GRAB: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The quick menu is open on the page: a click anywhere else closes it.
static MENU: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The notch is closed and shows nothing to click: with "open on a pause" it
/// lets clicks through to whatever is behind it (the cursor is still read, so
/// resting on it still opens it).
static IDLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Default)]
pub struct NotchState {
    wanted: Mutex<Wanted>,
    wake: Condvar,
    /// The notch, and the quick menu while it's open.
    rects: Mutex<Vec<Rect>>,
    /// The page's devicePixelRatio: cursor px → the page's CSS px.
    dpr: Mutex<Option<f64>>,
    view: Mutex<View>,
}

impl NotchState {
    fn enabled(&self) -> bool {
        self.wanted.lock().map(|w| w.enabled).unwrap_or(false)
    }
}

/// Starts the watcher thread (parked until the notch is switched on).
pub fn start(app: &AppHandle) {
    app.manage(NotchState::default());
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("glowtune-notch".into())
        .spawn(move || run(app));
}

/// Settings changed: on/off, shape, and whether the scene sits behind windows.
pub fn apply(app: &AppHandle, s: &crate::settings::Settings) {
    let Some(state) = app.try_state::<NotchState>() else {
        return;
    };
    if let Ok(mut w) = state.wanted.lock() {
        if !s.notch_enabled {
            w.hidden = false;
        }
        w.enabled = s.notch_enabled;
        w.scene_behind = s.stage_enabled && s.stage_layer != "wallpaper";
        w.shape.clone_from(&s.notch_shape);
        w.buddy.clone_from(&s.notch_buddy);
        w.open_on.clone_from(&s.notch_open_on);
    }
    state.wake.notify_all();
}

/// The planner has an alert to show (its kind), or none.
pub fn set_alerting(app: &AppHandle, kind: Option<&str>) {
    let Some(state) = app.try_state::<NotchState>() else {
        return;
    };
    if let Ok(mut w) = state.wanted.lock() {
        w.alerting = kind.is_some();
        w.alarm = kind == Some("alarm");
    }
    state.wake.notify_all();
}

/// An agent's permission card is up (or gone): shown like a reminder.
pub fn set_agent_ask(app: &AppHandle, on: bool) {
    let Some(state) = app.try_state::<NotchState>() else {
        return;
    };
    if let Ok(mut w) = state.wanted.lock() {
        w.agent_ask = on;
    }
    state.wake.notify_all();
}

/// What the notch shows now.
pub fn current_view(state: &NotchState) -> View {
    state.view.lock().map(|v| v.clone()).unwrap_or_default()
}

/// A text box in the notch is about to be used (true) or is done (false).
/// `take` (default yes) also brings the notch to the front; the page asks
/// without it while the pointer is only over a box, so the click itself
/// activates the window.
#[tauri::command]
pub fn notch_keyboard(on: bool, take: Option<bool>, app: AppHandle) {
    use std::sync::atomic::Ordering::Relaxed;
    KEYBOARD.store(on, Relaxed);
    let Some(w) = app.get_webview_window(NOTCH) else {
        return;
    };
    let w2 = w.clone();
    let _ = w.run_on_main_thread(move || {
        win::make_overlay(&w2);
        if on && !win::in_front(&w2) {
            BEFORE_TYPING.store(win::front(), Relaxed);
            if take.unwrap_or(true) {
                let _ = w2.set_focus();
            }
        } else if !on && win::in_front(&w2) {
            // Done typing (Escape, closed): the app that was in front gets the keys again.
            win::bring_back(BEFORE_TYPING.swap(0, Relaxed));
        }
    });
}

/// The Windows reminder (or alarm) sound, for when the page can't play its own.
#[tauri::command]
pub fn notch_sound(alarm: bool) {
    tracing::info!("notch: Windows sound (the page can't play its own yet)");
    win::sound(alarm);
}

/// Our pages share one WebView2 audio session, and Windows keeps one volume
/// for every WebView2 program: while Sound effects whisper the music window,
/// our session can start at that whisper and the ding is silent. Puts ours
/// back to full before a sound, and again for a moment after it starts (a new
/// session only shows up once it plays). Never touches the music window's.
#[tauri::command]
pub async fn notch_sound_level(app: AppHandle) {
    #[cfg(windows)]
    {
        let Some(w) = app.get_webview_window(NOTCH) else {
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = w.with_webview(move |webview| {
            let mut pid = 0u32;
            // SAFETY: COM call on the webview's own thread, inside with_webview.
            let ok = unsafe {
                webview
                    .controller()
                    .CoreWebView2()
                    .and_then(|core| core.BrowserProcessId(&mut pid))
            };
            let _ = tx.send(if ok.is_ok() { pid } else { 0 });
        });
        let pid = tauri::async_runtime::spawn_blocking(move || {
            rx.recv_timeout(Duration::from_millis(500)).unwrap_or(0)
        })
        .await
        .unwrap_or(0);
        if pid == 0 {
            return;
        }
        let _ = tauri::async_runtime::spawn_blocking(move || full_volume(pid, 1)).await;
        let _ = std::thread::Builder::new()
            .name("glowtune-notch-sound".into())
            .spawn(move || full_volume(pid, 12));
    }
    #[cfg(not(windows))]
    let _ = app;
}

/// `passes` looks, 100 ms apart.
#[cfg(windows)]
fn full_volume(browser_pid: u32, passes: u32) {
    use audio_engine::sessions;
    if !sessions::init_com() {
        return;
    }
    for i in 0..passes {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(100));
        }
        let tree = sessions::process_tree(browser_pid);
        if let Ok((_, fixed)) = sessions::undo_leftover_whisper(&tree)
            && fixed > 0
        {
            tracing::info!(
                "notch: our sound was near silent (shared WebView2 volume); back to full"
            );
        }
    }
}

/// Stops that sound (an answered alarm).
pub fn stop_sound() {
    win::sound_off();
}

/// Ctrl+Alt+I: switches the notch on if it's off, else hides it (wake strip)
/// or brings it back.
pub fn toggle(app: &AppHandle) {
    use crate::osd::{self, Toast};
    let Some(state) = app.try_state::<NotchState>() else {
        return;
    };
    if !state.enabled() {
        crate::update_settings(app, |s| s.notch_enabled = true);
        osd::show(app, Toast::new("player", "Notch on"));
        return;
    }
    let hidden = state
        .wanted
        .lock()
        .map(|mut w| {
            w.hidden = !w.hidden;
            w.hidden
        })
        .unwrap_or(false);
    state.wake.notify_all();
    let text = if hidden {
        "Notch hidden · Ctrl+Alt+I brings it back"
    } else {
        "Notch shown"
    };
    osd::show(app, Toast::new("player", text));
}

#[tauri::command]
pub fn notch_rect(rects: Vec<Rect>, dpr: Option<f64>, state: tauri::State<'_, NotchState>) {
    if let Ok(mut r) = state.rects.lock() {
        *r = rects;
    }
    if let Some(d) = dpr.filter(|d| d.is_finite() && *d > 0.2)
        && let Ok(mut s) = state.dpr.lock()
    {
        *s = Some(d);
    }
}

/// The page is closed with nothing to click (true), or not (false).
#[tauri::command]
pub fn notch_idle(on: bool) {
    IDLE.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The page's quick menu opened (true) or closed (false).
#[tauri::command]
pub fn notch_menu(on: bool) {
    MENU.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The page starts (true) or ends (false) dragging a slider.
#[tauri::command]
pub fn notch_grab(on: bool) {
    GRAB.store(on, std::sync::atomic::Ordering::Relaxed);
}

#[tauri::command]
pub fn notch_view(state: tauri::State<'_, NotchState>) -> View {
    state.view.lock().map(|v| v.clone()).unwrap_or_default()
}

/// The wake strip was touched (false), or the page hides the notch (true).
#[tauri::command]
pub fn notch_hide(hidden: bool, state: tauri::State<'_, NotchState>) {
    if let Ok(mut w) = state.wanted.lock() {
        w.hidden = hidden;
    }
    state.wake.notify_all();
}

/// The screen the notch lives on (physical px) and its scale.
#[derive(Clone, Copy, PartialEq)]
struct Screen {
    x: i32,
    /// Below a taskbar that sits at the top.
    y: i32,
    width: u32,
    scale: f64,
    /// The monitor's own top-left, to match "full screen on this screen".
    origin: (i32, i32),
}

fn screen(app: &AppHandle) -> Option<Screen> {
    let m = app.primary_monitor().ok().flatten()?;
    let (p, s, work) = (*m.position(), *m.size(), m.work_area().position);
    let inset = work.y - p.y;
    Some(Screen {
        x: p.x,
        y: p.y + if (0..200).contains(&inset) { inset } else { 0 },
        width: s.width,
        scale: m.scale_factor(),
        origin: (p.x, p.y),
    })
}

fn build(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let w = WebviewWindowBuilder::new(app, NOTCH, WebviewUrl::App("/notch".into()))
        .title("Glowtune notch")
        .inner_size(SIZE.0, SIZE.1)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .visible(false)
        .disable_drag_drop_handler()
        .build()?;
    win::make_overlay(&w);
    set_click_through(&w, true);
    crate::file_drop::install(app, &w);
    // Which drag events reach the window (counts only, never the files).
    w.on_window_event(|e| {
        if let tauri::WindowEvent::DragDrop(d) = e {
            match d {
                tauri::DragDropEvent::Enter { paths, .. } => {
                    tracing::info!("notch: a drag came in ({} file(s))", paths.len())
                }
                tauri::DragDropEvent::Drop { paths, .. } => {
                    tracing::info!("notch: dropped ({} file(s))", paths.len())
                }
                tauri::DragDropEvent::Leave => tracing::info!("notch: the drag left"),
                _ => {}
            }
        }
    });
    Ok(w)
}

/// Puts the window at the top centre of `s`; returns its top-left (physical px).
fn place(w: &WebviewWindow, s: &Screen) -> (i32, i32) {
    let pw = (SIZE.0 * s.scale).round() as u32;
    let ph = (SIZE.1 * s.scale).round() as u32;
    let x = s.x + (s.width as i32 - pw as i32) / 2;
    let _ = w.set_size(PhysicalSize::new(pw, ph));
    let _ = w.set_position(PhysicalPosition::new(x, s.y));
    // Moving between screens can rescale the window: ask for the size again.
    let _ = w.set_size(PhysicalSize::new(pw, ph));
    (x, s.y)
}

/// Click-through on or off, keeping the window out of the taskbar, Alt+Tab
/// and focus (the windowing layer rebuilds the style when it changes this).
fn set_click_through(w: &WebviewWindow, ignore: bool) {
    let _ = w.set_ignore_cursor_events(ignore);
    let w2 = w.clone();
    let _ = w.run_on_main_thread(move || win::make_overlay(&w2));
}

/// Shown through the windowing layer, so it knows: it re-applies its own idea
/// of the window on every click-through change, and a window it believes
/// hidden would be hidden again the moment the cursor reached the notch.
/// (Built unfocused, it shows without taking focus.)
fn show(w: &WebviewWindow) {
    win::set_awake(w, true);
    let _ = w.show();
    let w2 = w.clone();
    let _ = w.run_on_main_thread(move || {
        win::make_overlay(&w2);
        let _ = crate::taskbar::show_on_top(&w2);
    });
}

fn hide(w: &WebviewWindow) {
    let _ = w.hide();
    win::set_awake(w, false);
}

fn run(app: AppHandle) {
    let state = app.state::<NotchState>();
    loop {
        // Off: parked, and the window is gone.
        {
            let mut wanted = match state.wanted.lock() {
                Ok(w) => w,
                Err(_) => return,
            };
            if !wanted.enabled {
                if let Some(w) = app.get_webview_window(NOTCH) {
                    let _ = w.destroy();
                }
                while !wanted.enabled {
                    wanted = match state.wake.wait(wanted) {
                        Ok(w) => w,
                        Err(_) => return,
                    };
                }
            }
        }
        if let Err(e) = session(&app, &state) {
            tracing::warn!("notch: {e}");
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

/// One stretch of the notch being switched on.
fn session(app: &AppHandle, state: &NotchState) -> tauri::Result<()> {
    let w = match app.get_webview_window(NOTCH) {
        Some(w) => w,
        None => build(app)?,
    };
    let mut scr = screen(app);
    // Where the window is, kept here: asking the window costs a trip to the
    // main thread on every tick.
    let mut origin = scr.as_ref().map(|s| place(&w, s));
    let mut last_screen = Instant::now();
    let mut shown = false;
    let mut ignoring = true;
    let mut inside = false;
    let mut last_watch: Option<Instant> = None;
    let (mut fullscreen, mut small) = (false, false);
    // A press that started off the notch, and where the window in front was.
    let mut was_down = false;
    let mut press: Option<Option<win::Front>> = None;
    // Where that press began, and whether the cursor has since moved like a drag.
    let mut press_at: Option<(f64, f64)> = None;
    let mut press_moved = false;
    let mut dragging = false;
    let mut was_any = false;
    loop {
        let (enabled, hidden, scene_behind, shape, buddy, open_on, alarm) =
            match state.wanted.lock() {
                Ok(w) => (
                    w.enabled,
                    w.hidden && !(w.alerting || w.agent_ask),
                    w.scene_behind && !(w.alerting || w.agent_ask),
                    w.shape.clone(),
                    w.buddy.clone(),
                    w.open_on.clone(),
                    w.alarm,
                ),
                Err(_) => return Ok(()),
            };
        if !enabled {
            return Ok(());
        }
        let now = Instant::now();
        if last_watch.is_none_or(|t| now - t >= WATCH_EVERY) {
            last_watch = Some(now);
            if now - last_screen >= SCREEN_EVERY {
                last_screen = now;
                let s = screen(app);
                if s.is_some() && s != scr {
                    scr = s;
                    origin = scr.as_ref().map(|s| place(&w, s));
                }
            }
            let monitor = scr.map(|s| s.origin);
            fullscreen = monitor.is_some() && overlay::fullscreen_screen() == monitor;
            small = monitor.is_some_and(win::maximized_in_front);
        }

        // The cursor, in window-logical px.
        let cursor = if shown {
            match (origin, win::cursor()) {
                (Some(o), Some((cx, cy))) => {
                    let scale = state
                        .dpr
                        .lock()
                        .ok()
                        .and_then(|d| *d)
                        .or(scr.map(|s| s.scale))
                        .unwrap_or(1.0);
                    Some(((cx - o.0) as f64 / scale, (cy - o.1) as f64 / scale))
                }
                _ => None,
            }
        } else {
            None
        };
        let rects = state.rects.lock().map(|r| r.clone()).unwrap_or_default();
        let on = |x: f64, y: f64, m: f64| rects.iter().any(|r| r.contains(x, y, m));

        // A window being dragged: step aside until the button is let go.
        let down = shown && win::left_button_down();
        // A click anywhere off the menu (even in another window, which never
        // tells us) closes the quick menu, like any Windows menu.
        let any = shown && win::any_button_down();
        if any
            && !was_any
            && MENU.load(std::sync::atomic::Ordering::Relaxed)
            && !cursor.is_some_and(|(x, y)| on(x, y, 0.0))
        {
            let _ = w.emit("notch-outside", ());
        }
        was_any = any;
        if down && !was_down {
            let on_shape = cursor.is_some_and(|(x, y)| on(x, y, HIT_MARGIN));
            press = (!on_shape).then(win::foreground_rect);
            press_at = cursor;
            press_moved = false;
        }
        // A plain click (a window's close button near the notch) never moves;
        // a file being dragged does, so only then is the wider target used.
        if down
            && !press_moved
            && let (Some(a), Some(b)) = (press_at, cursor)
        {
            press_moved = (b.0 - a.0).hypot(b.1 - a.1) > 14.0;
        }
        if !down {
            press = None;
            dragging = false;
        } else if !dragging
            && let Some(Some((start_w, start_r))) = press
            && let Some((now_w, now_r)) = win::foreground_rect()
            && now_w == start_w
            && now_r != start_r
        {
            dragging = true;
        }
        was_down = down;

        // An alarm breaks through a full-screen game or video (Preet, 2026-12-13).
        let away = if fullscreen && !alarm {
            Some("fullscreen")
        } else if scene_behind {
            Some("scene")
        } else if dragging {
            Some("drag")
        } else {
            None
        };
        let view = View {
            hidden,
            away,
            small,
            shape,
            buddy,
            open_on: open_on.clone(),
        };
        let changed = state
            .view
            .lock()
            .map(|mut v| {
                let changed = *v != view;
                *v = view.clone();
                changed
            })
            .unwrap_or(false);
        if changed {
            let _ = w.emit("notch-state", &view);
        }

        // Fully away: the window is hidden and its webview kept small.
        let want_shown = !matches!(away, Some("fullscreen" | "scene"));
        if want_shown != shown {
            shown = want_shown;
            if shown {
                show(&w);
            } else {
                hide(&w);
                if !ignoring {
                    ignoring = true;
                    set_click_through(&w, true);
                }
                if inside {
                    inside = false;
                    let _ = w.emit("notch-hover", false);
                }
            }
        }
        if !shown {
            std::thread::sleep(AWAY_EVERY);
            continue;
        }

        // Carrying something from elsewhere: no hover (that opens the notch),
        // but a wider target so a file can land.
        let carrying = down && press.is_some() && press_moved;
        // A slider held by the page (only while the button really is down).
        let grabbed = down && GRAB.load(std::sync::atomic::Ordering::Relaxed);
        let (accept, now_inside, near) = match cursor {
            _ if grabbed => (true, true, true),
            Some((x, y)) if !dragging => (
                on(x, y, if carrying { DROP_MARGIN } else { HIT_MARGIN }),
                !carrying && on(x, y, 0.0),
                rects.is_empty() || rects.iter().any(|r| r.near(x, y)),
            ),
            Some((x, y)) => (false, false, rects.iter().any(|r| r.near(x, y))),
            None => (false, false, false),
        };
        // Closed and nothing to click: clicks go to what's behind it (a browser's
        // tab, a close button). A file being carried or a slider held still lands.
        let accept = takes_mouse(
            accept,
            IDLE.load(std::sync::atomic::Ordering::Relaxed),
            &open_on,
            carrying,
            grabbed,
        );
        if accept == ignoring {
            ignoring = !accept;
            set_click_through(&w, ignoring);
            if carrying {
                tracing::info!(
                    "notch: {} a drag",
                    if accept { "taking" } else { "letting go of" }
                );
            }
        }
        if now_inside != inside {
            inside = now_inside;
            let _ = w.emit("notch-hover", inside);
        }
        std::thread::sleep(if near || down { NEAR_EVERY } else { FAR_EVERY });
    }
}

/// Whether the window takes the mouse: the cursor is on a shape (`on_shape`),
/// unless the notch is closed with nothing to click and opens on a pause
/// (then clicks pass through), except for a file being carried or a slider held.
fn takes_mouse(on_shape: bool, idle: bool, open_on: &str, carrying: bool, grabbed: bool) -> bool {
    on_shape && (open_on == "click" || !idle || carrying || grabbed)
}

#[cfg(windows)]
pub(crate) mod win {
    use tauri::WebviewWindow;
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, IsZoomed,
        SetForegroundWindow, SetWindowLongPtrW, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW,
    };

    /// The window in front and where it is (physical px).
    pub type Front = (isize, [i32; 4]);

    fn hwnd(w: &WebviewWindow) -> Option<HWND> {
        w.hwnd().ok().filter(|h| !h.is_invalid())
    }

    /// Never takes focus (a click on ⏯ leaves the game or editor in front),
    /// and no taskbar button or Alt+Tab entry.
    pub fn make_overlay(w: &WebviewWindow) {
        overlay_style(
            w,
            super::KEYBOARD.load(std::sync::atomic::Ordering::Relaxed),
        );
    }

    /// No focus, no taskbar button, no Alt+Tab (`keys`: may take the keyboard).
    pub fn overlay_style(w: &WebviewWindow, keys: bool) {
        let Some(h) = hwnd(w) else { return };
        // SAFETY: style bits on our own window handle.
        unsafe {
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            let mut want = (ex | WS_EX_NOACTIVATE.0 as isize | WS_EX_TOOLWINDOW.0 as isize)
                & !(WS_EX_APPWINDOW.0 as isize);
            if keys {
                want &= !(WS_EX_NOACTIVATE.0 as isize);
            }
            if want != ex {
                SetWindowLongPtrW(h, GWL_EXSTYLE, want);
            }
        }
    }

    /// Hidden: the webview stops drawing and gives back what memory it can.
    pub fn set_awake(w: &WebviewWindow, awake: bool) {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19,
        };
        use windows::core::Interface;
        let result = w.with_webview(move |webview| {
            let controller = webview.controller();
            // SAFETY: COM calls on the webview's own (main) thread, inside with_webview.
            unsafe {
                let _ = controller.SetIsVisible(awake);
                if let Ok(core) = controller.CoreWebView2()
                    && let Ok(core) = core.cast::<ICoreWebView2_19>()
                {
                    let _ = core.SetMemoryUsageTargetLevel(if awake {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                    } else {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                    });
                }
            }
        });
        if let Err(e) = result {
            tracing::warn!("notch sleep: {e}");
        }
    }

    /// Cursor position in physical screen px.
    pub fn cursor() -> Option<(i32, i32)> {
        let mut p = POINT::default();
        // SAFETY: plain read of the cursor position.
        unsafe { GetCursorPos(&mut p).ok()? };
        Some((p.x, p.y))
    }

    pub fn left_button_down() -> bool {
        // SAFETY: plain key state read.
        unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
    }

    /// Left or right button held.
    pub fn any_button_down() -> bool {
        // SAFETY: plain key state reads.
        unsafe {
            (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16 & 0x8000) != 0
        }
    }

    /// The window in front.
    pub fn front() -> isize {
        // SAFETY: plain read of the foreground window.
        unsafe { GetForegroundWindow().0 as isize }
    }

    pub fn in_front(w: &WebviewWindow) -> bool {
        hwnd(w).is_some_and(|h| h.0 as isize == front())
    }

    /// Puts `h` back in front (it was there a moment ago, so Windows allows it).
    pub fn bring_back(h: isize) {
        if h == 0 {
            return;
        }
        // SAFETY: a window handle we read from the system; a stale one just fails.
        unsafe {
            let _ = SetForegroundWindow(HWND(h as *mut _));
        }
    }

    /// Where the window in front is (physical px), to notice it moving.
    pub fn foreground_rect() -> Option<Front> {
        // SAFETY: read-only queries of the foreground window.
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_invalid() {
                return None;
            }
            let mut r = RECT::default();
            GetWindowRect(fg, &mut r).ok()?;
            Some((fg.0 as isize, [r.left, r.top, r.right, r.bottom]))
        }
    }

    /// A maximized window is in front on the screen whose top-left is `origin`.
    pub fn maximized_in_front(origin: (i32, i32)) -> bool {
        // SAFETY: read-only queries of the foreground window and its monitor.
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_invalid() || !IsZoomed(fg).as_bool() {
                return false;
            }
            let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONULL);
            if monitor.is_invalid() {
                return false;
            }
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info).as_bool()
                && (info.rcMonitor.left, info.rcMonitor.top) == origin
        }
    }

    /// Plays the user's own Windows reminder or alarm sound, without waiting.
    pub fn sound(alarm: bool) {
        use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT};
        use windows::core::w;
        let name = if alarm {
            w!("Notification.Looping.Alarm")
        } else {
            w!("Notification.Reminder")
        };
        // SAFETY: a static alias name; SND_ASYNC returns at once.
        unsafe {
            let _ = PlaySoundW(name, None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT);
        }
    }

    /// Stops a sound `sound` started.
    pub fn sound_off() {
        use windows::Win32::Media::Audio::{PlaySoundW, SND_PURGE};
        // SAFETY: no name means "stop what this process is playing".
        unsafe {
            let _ = PlaySoundW(None, None, SND_PURGE);
        }
    }
}

#[cfg(not(windows))]
pub(crate) mod win {
    use tauri::WebviewWindow;
    pub type Front = (isize, [i32; 4]);
    pub fn make_overlay(_w: &WebviewWindow) {}
    pub fn overlay_style(_w: &WebviewWindow, _keys: bool) {}
    pub fn set_awake(_w: &WebviewWindow, _awake: bool) {}
    pub fn cursor() -> Option<(i32, i32)> {
        None
    }
    pub fn left_button_down() -> bool {
        false
    }
    pub fn any_button_down() -> bool {
        false
    }
    pub fn foreground_rect() -> Option<Front> {
        None
    }
    pub fn maximized_in_front(_origin: (i32, i32)) -> bool {
        false
    }
    pub fn sound(_alarm: bool) {}
    pub fn sound_off() {}
    pub fn front() -> isize {
        0
    }
    pub fn in_front(_w: &WebviewWindow) -> bool {
        false
    }
    pub fn bring_back(_h: isize) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_notch_lets_clicks_through_unless_it_opens_on_a_click() {
        // Closed and idle, opens on a pause: clicks pass through.
        assert!(!takes_mouse(true, true, "pause", false, false));
        // Open (not idle): the shape takes the mouse.
        assert!(takes_mouse(true, false, "pause", false, false));
        // Opens on a click: the closed notch must take the click.
        assert!(takes_mouse(true, true, "click", false, false));
        // A file carried to it, or a slider held, still lands.
        assert!(takes_mouse(true, true, "pause", true, false));
        assert!(takes_mouse(true, true, "pause", false, true));
        // Off the shape: never.
        assert!(!takes_mouse(false, false, "click", true, true));
    }

    #[test]
    fn only_the_shape_takes_the_mouse() {
        let r = Rect {
            x: 240.0,
            y: 0.0,
            w: 200.0,
            h: 34.0,
        };
        assert!(r.contains(300.0, 10.0, 0.0));
        assert!(!r.contains(235.0, 10.0, 0.0));
        assert!(r.contains(235.0, 10.0, HIT_MARGIN));
        assert!(!r.contains(100.0, 10.0, HIT_MARGIN));
        assert!(!r.contains(300.0, 60.0, HIT_MARGIN));
        // Nothing drawn yet: nothing takes the mouse.
        assert!(!Rect::default().contains(0.0, 0.0, HIT_MARGIN));
    }

    #[test]
    fn far_from_the_shape_is_not_near() {
        let r = Rect {
            x: 240.0,
            y: 0.0,
            w: 200.0,
            h: 34.0,
        };
        assert!(r.near(340.0, 200.0));
        assert!(!r.near(340.0, 900.0));
        assert!(!r.near(-400.0, 10.0));
    }
}
