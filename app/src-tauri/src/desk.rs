//! Glow on the desktop: Glow floats in a small see-through window near the
//! bottom-right of the screen (off unless switched on in Settings). It shows
//! what your AI agents are doing, can show your typing pace, nudges you to
//! rest your eyes, and takes files dropped on it to the notch.
//!
//! Like the notch, the window lets clicks through everywhere except where
//! Glow and its bubble are drawn (the page sends those rects). A drag moves
//! the window itself (here, following the cursor); let go fast and it glides,
//! bounces off the screen's edges, and stays where it stops. It steps aside
//! over anything full screen on its own screen, and in game mode.
//!
//!   page ──desk_rect / desk_grab / desk_home──► this thread
//!        ◄──"desk-state" {away} / "desk-drag" {on, speed} / "desk-bump"
//!        ◄──"desk-keys" {n2, n8}  (typing pace, when on)

use std::path::PathBuf;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::notch::{Rect, win};

pub const DESK: &str = "desk";
/// Logical size: room for Glow, its moons, a bubble above and the pace pill below.
const SIZE: (f64, f64) = (340.0, 400.0);
/// Where Glow's centre sits in the window (logical px; the page agrees).
const GLOW: (f64, f64) = (170.0, 250.0);
/// Glow's centre stays this far inside the screen's edges (logical px).
const EDGE: f64 = 56.0;
/// A held press that came from elsewhere (a file from Explorer) this close to
/// Glow lets the window take the mouse, so the file can be dropped on it.
const DROP_MARGIN: f64 = 90.0;
const NEAR_EVERY: Duration = Duration::from_millis(16);
const FAR_EVERY: Duration = Duration::from_millis(100);
const DRAG_EVERY: Duration = Duration::from_millis(8);
const AWAY_EVERY: Duration = Duration::from_millis(400);
const WATCH_EVERY: Duration = Duration::from_millis(500);
/// Dragged or thrown faster than this (logical px a second), Glow is startled.
const SCARE: f64 = 1700.0;
/// A throw glides this long at most.
const GLIDE: f64 = 1.4;

#[derive(Default)]
struct Wanted {
    enabled: bool,
    pace: bool,
}

#[derive(Default)]
pub struct DeskState {
    wanted: Mutex<Wanted>,
    wake: Condvar,
    rects: Mutex<Vec<Rect>>,
    dpr: Mutex<Option<f64>>,
    /// The page pressed on Glow: follow the cursor while the button is held.
    grab: Mutex<bool>,
    /// Fly back to the default spot.
    home: Mutex<bool>,
    /// Fly up into the notch and rest there.
    dock: Mutex<bool>,
    /// Resting in the notch: the window is hidden until Glow is pulled out.
    docked: Mutex<bool>,
    /// Glow was pulled out of the notch (when): it follows the cursor.
    pull: Mutex<Option<Instant>>,
}

#[derive(Serialize, Clone)]
struct Drag {
    on: bool,
    speed: f64,
}

pub fn start(app: &AppHandle) {
    app.manage(DeskState::default());
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("glowtune-desk".into())
        .spawn(move || run(app));
}

/// Settings changed.
pub fn apply(app: &AppHandle, s: &crate::settings::Settings) {
    crate::typing::set(s.desk_glow && s.typing_pace);
    let Some(state) = app.try_state::<DeskState>() else {
        return;
    };
    if let Ok(mut w) = state.wanted.lock() {
        w.enabled = s.desk_glow;
        w.pace = s.desk_glow && s.typing_pace;
    }
    state.wake.notify_all();
}

#[tauri::command]
pub fn desk_rect(rects: Vec<Rect>, dpr: Option<f64>, state: tauri::State<'_, DeskState>) {
    if let Ok(mut r) = state.rects.lock() {
        *r = rects;
    }
    if let Some(d) = dpr.filter(|d| d.is_finite() && *d > 0.2)
        && let Ok(mut s) = state.dpr.lock()
    {
        *s = Some(d);
    }
}

/// A press on Glow: the window follows the cursor until the button is let go.
#[tauri::command]
pub fn desk_grab(state: tauri::State<'_, DeskState>) {
    if let Ok(mut g) = state.grab.lock() {
        *g = true;
    }
}

/// Back to the default spot, bottom-right of the main screen.
#[tauri::command]
pub fn desk_home(state: tauri::State<'_, DeskState>) {
    tracing::info!("desk: back to my spot asked");
    if let Ok(mut h) = state.home.lock() {
        *h = true;
    }
}

/// Glow flies up into the notch and rests there. False when the notch is off.
#[tauri::command]
pub fn desk_dock(app: AppHandle, state: tauri::State<'_, DeskState>) -> bool {
    tracing::info!("desk: into the notch asked");
    if app.get_webview_window(crate::notch::NOTCH).is_none() {
        return false;
    }
    if let Ok(mut d) = state.dock.lock() {
        *d = true;
    }
    true
}

/// Glow was pulled out of the notch: it appears under the cursor and follows
/// it until the button is let go. Turns Glow on the desktop on if it was off.
#[tauri::command]
pub fn desk_pull(app: AppHandle, state: tauri::State<'_, DeskState>) {
    tracing::info!("desk: pulled out of the notch");
    if let Ok(mut d) = state.docked.lock() {
        *d = false;
    }
    if let Ok(mut p) = state.pull.lock() {
        *p = Some(Instant::now());
    }
    let on = state.wanted.lock().map(|w| w.enabled).unwrap_or(false);
    if !on {
        crate::update_settings(&app, |s| s.desk_glow = true);
    }
    state.wake.notify_all();
}

/// Files dropped on desktop Glow go to the notch, which asks what to do with them.
#[tauri::command]
/// False when the notch is off (it asks about the files, so it must be on).
pub fn desk_drop(app: AppHandle, paths: Vec<String>) -> bool {
    let paths: Vec<String> = paths.into_iter().take(12).collect();
    if paths.is_empty() || app.get_webview_window(crate::notch::NOTCH).is_none() {
        return false;
    }
    app.emit_to(crate::notch::NOTCH, "drop-into", paths).is_ok()
}

// ---------- where it was left ----------

fn saved_path(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_config_dir().ok()?.join("desk.json"))
}

fn load_pos(app: &AppHandle) -> Option<(i32, i32)> {
    let text = std::fs::read_to_string(saved_path(app)?).ok()?;
    let v: [i32; 2] = serde_json::from_str(&text).ok()?;
    Some((v[0], v[1]))
}

fn save_pos(app: &AppHandle, p: (i32, i32)) {
    if let Some(path) = saved_path(app) {
        let _ = std::fs::write(path, format!("[{},{}]", p.0, p.1));
    }
}

/// Bottom-right of the main screen's work area, Glow clear of the edges.
fn default_pos(app: &AppHandle) -> Option<(i32, i32)> {
    let m = app.primary_monitor().ok().flatten()?;
    let s = m.scale_factor();
    let a = m.work_area();
    let x = a.position.x + a.size.width as i32 - ((GLOW.0 + 150.0) * s) as i32;
    let y = a.position.y + a.size.height as i32 - ((GLOW.1 + 90.0) * s) as i32;
    Some((x, y))
}

/// The work area (physical px) of the screen under `p`, and its scale.
fn area_at(app: &AppHandle, p: (f64, f64)) -> Option<([f64; 4], f64)> {
    let m = app
        .monitor_from_point(p.0, p.1)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let a = m.work_area();
    Some((
        [
            a.position.x as f64,
            a.position.y as f64,
            (a.position.x + a.size.width as i32) as f64,
            (a.position.y + a.size.height as i32) as f64,
        ],
        m.scale_factor(),
    ))
}

/// Keeps Glow's centre inside `area`; returns the position and which edges it hit.
fn keep_in(pos: (f64, f64), area: [f64; 4], s: f64) -> ((f64, f64), bool, bool) {
    let (gx, gy) = (GLOW.0 * s, GLOW.1 * s);
    let e = EDGE * s;
    let x = pos
        .0
        .clamp(area[0] + e - gx, (area[2] - e - gx).max(area[0] + e - gx));
    let y = pos
        .1
        .clamp(area[1] + e - gy, (area[3] - e - gy).max(area[1] + e - gy));
    ((x, y), x != pos.0, y != pos.1)
}

// ---------- the window ----------

fn build(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let w = WebviewWindowBuilder::new(app, DESK, WebviewUrl::App("/desk".into()))
        .title("Glowtune Glow")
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
    win::overlay_style(&w, false);
    set_click_through(&w, true);
    crate::file_drop::install(app, &w);
    Ok(w)
}

fn set_click_through(w: &WebviewWindow, ignore: bool) {
    let _ = w.set_ignore_cursor_events(ignore);
    let w2 = w.clone();
    let _ = w.run_on_main_thread(move || win::overlay_style(&w2, false));
}

fn show(w: &WebviewWindow) {
    win::set_awake(w, true);
    let _ = w.show();
    let w2 = w.clone();
    let _ = w.run_on_main_thread(move || {
        win::overlay_style(&w2, false);
        let _ = crate::taskbar::show_on_top(&w2);
    });
}

fn hide(w: &WebviewWindow) {
    let _ = w.hide();
    win::set_awake(w, false);
}

fn put(w: &WebviewWindow, p: (f64, f64)) -> (i32, i32) {
    let p = (p.0.round() as i32, p.1.round() as i32);
    let _ = w.set_position(PhysicalPosition::new(p.0, p.1));
    p
}

fn run(app: AppHandle) {
    let state = app.state::<DeskState>();
    loop {
        {
            let Ok(mut wanted) = state.wanted.lock() else {
                return;
            };
            if !wanted.enabled {
                if let Some(w) = app.get_webview_window(DESK) {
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
            tracing::warn!("desk: {e}");
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

/// A throw: when it began, the last step, where the window is, its speed (px/s).
type Glide = (Instant, Instant, (f64, f64), (f64, f64));

/// A guided move: back to the default spot, or up into the notch.
struct Tween {
    t0: Instant,
    from: (f64, f64),
    to: (f64, f64),
    secs: f64,
    dock: bool,
}

/// While the cursor follows a press, then a glide after a throw.
struct Move {
    /// Cursor and window where the press started.
    start: ((i32, i32), (i32, i32)),
    moving: bool,
    /// Recent window positions, for the throw's speed.
    trail: Vec<(Instant, (f64, f64))>,
}

fn session(app: &AppHandle, state: &DeskState) -> tauri::Result<()> {
    let w = match app.get_webview_window(DESK) {
        Some(w) => w,
        None => build(app)?,
    };
    // Where it was left, still on a screen; else the default spot.
    let mut pos = load_pos(app)
        .filter(|p| {
            app.monitor_from_point(p.0 as f64 + 100.0, p.1 as f64 + 100.0)
                .ok()
                .flatten()
                .is_some()
        })
        .or_else(|| default_pos(app))
        .unwrap_or((0, 0));
    pos = put(&w, (pos.0 as f64, pos.1 as f64));
    let _ = w.set_size(PhysicalSize::new(
        (SIZE.0 * w.scale_factor().unwrap_or(1.0)).round() as u32,
        (SIZE.1 * w.scale_factor().unwrap_or(1.0)).round() as u32,
    ));
    let mut shown = false;
    let mut away = true;
    let mut ignoring = true;
    let mut last_watch: Option<Instant> = None;
    let mut fullscreen = false;
    let mut grab: Option<Move> = None;
    let mut glide: Option<Glide> = None;
    let mut tween: Option<Tween> = None;
    let mut last_scare = Instant::now() - Duration::from_secs(10);
    if let Ok(mut d) = state.docked.lock() {
        *d = false;
    }
    let mut was_down = false;
    let mut press_elsewhere = false;
    let mut press_at: Option<(i32, i32)> = None;
    let mut press_moved = false;
    let mut keys = (usize::MAX, usize::MAX);
    let mut first = true;
    loop {
        let (enabled, pace) = match state.wanted.lock() {
            Ok(w) => (w.enabled, w.pace),
            Err(_) => return Ok(()),
        };
        if !enabled {
            tell_notch(app, false);
            return Ok(());
        }
        let now = Instant::now();
        let scale = state
            .dpr
            .lock()
            .ok()
            .and_then(|d| *d)
            .or_else(|| w.scale_factor().ok())
            .unwrap_or(1.0);
        if last_watch.is_none_or(|t| now - t >= WATCH_EVERY) {
            last_watch = Some(now);
            let c = (pos.0 as f64 + GLOW.0 * scale, pos.1 as f64 + GLOW.1 * scale);
            let screen = app
                .monitor_from_point(c.0, c.1)
                .ok()
                .flatten()
                .map(|m| (m.position().x, m.position().y));
            fullscreen = screen.is_some() && overlay::fullscreen_screen() == screen;
            if pace {
                let k = (crate::typing::presses(2), crate::typing::presses(8));
                if k != keys {
                    keys = k;
                    let _ = w.emit("desk-keys", serde_json::json!({ "n2": k.0, "n8": k.1 }));
                }
            }
        }
        // Resting in the notch; if the notch goes away, Glow comes back out.
        let docked = state.docked.lock().map(|d| *d).unwrap_or(false);
        let notch_on = app.get_webview_window(crate::notch::NOTCH).is_some();
        if docked
            && !notch_on
            && let Ok(mut d) = state.docked.lock()
        {
            *d = false;
        }
        let docked = docked && notch_on;
        let want_away = fullscreen || crate::game_mode::is_active() || docked;
        if want_away != away || first {
            first = false;
            away = want_away;
            let _ = w.emit("desk-state", serde_json::json!({ "away": away }));
            if away && shown {
                hide(&w);
                shown = false;
                if !ignoring {
                    ignoring = true;
                    set_click_through(&w, true);
                }
            } else if !away && !shown {
                show(&w);
                shown = true;
            }
        }
        // While Glow is out on the desktop, the notch keeps only a small dot.
        tell_notch(app, shown);
        if !shown {
            grab = None;
            glide = None;
            tween = None;
            // Asleep in the notch or behind a full-screen app: look up now and then,
            // or at once when Glow is pulled out.
            if let Ok(g) = state.wanted.lock() {
                let _ = state.wake.wait_timeout(g, AWAY_EVERY);
            }
            continue;
        }

        // Back to the default spot.
        if state
            .home
            .lock()
            .map(|mut h| std::mem::take(&mut *h))
            .unwrap_or(false)
            && let Some(to) = default_pos(app)
        {
            glide = None;
            grab = None;
            tween = Some(Tween {
                t0: now,
                from: (pos.0 as f64, pos.1 as f64),
                to: (to.0 as f64, to.1 as f64),
                secs: 0.8,
                dock: false,
            });
            let _ = w.emit(
                "desk-drag",
                Drag {
                    on: true,
                    speed: 0.0,
                },
            );
        }

        // Up into the notch.
        if state
            .dock
            .lock()
            .map(|mut d| std::mem::take(&mut *d))
            .unwrap_or(false)
            && let Some(n) = app.get_webview_window(crate::notch::NOTCH)
            && let (Ok(np), Ok(ns)) = (n.outer_position(), n.outer_size())
        {
            let centre = (
                np.x as f64 + ns.width as f64 / 2.0,
                np.y as f64 + 14.0 * scale,
            );
            glide = None;
            grab = None;
            tween = Some(Tween {
                t0: now,
                from: (pos.0 as f64, pos.1 as f64),
                to: (centre.0 - GLOW.0 * scale, centre.1 - GLOW.1 * scale),
                secs: 0.7,
                dock: true,
            });
            let _ = w.emit("desk-dock", ());
        }

        let down = win::left_button_down();
        let cursor = win::cursor();
        // Pulled out of the notch: under the cursor, following it.
        if let Some(t) = state.pull.lock().ok().and_then(|mut p| p.take())
            && t.elapsed() < Duration::from_secs(4)
            && down
            && let Some(c) = cursor
        {
            glide = None;
            tween = None;
            pos = put(
                &w,
                (c.0 as f64 - GLOW.0 * scale, c.1 as f64 - GLOW.1 * scale),
            );
            grab = Some(Move {
                start: (c, pos),
                moving: true,
                trail: Vec::new(),
            });
            let _ = w.emit("desk-undock", ());
            let _ = w.emit(
                "desk-drag",
                Drag {
                    on: true,
                    speed: 0.0,
                },
            );
        }
        // A press on Glow: follow the cursor while the button is held.
        if state
            .grab
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or(false)
            && down
            && let Some(c) = cursor
        {
            glide = None;
            grab = Some(Move {
                start: (c, pos),
                moving: false,
                trail: Vec::new(),
            });
        }
        if let Some(g) = grab.as_mut() {
            if down {
                if let Some(c) = cursor {
                    let (c0, w0) = g.start;
                    let (dx, dy) = (c.0 - c0.0, c.1 - c0.1);
                    if !g.moving && (dx * dx + dy * dy) as f64 > (6.0 * scale).powi(2) {
                        g.moving = true;
                        let _ = w.emit(
                            "desk-drag",
                            Drag {
                                on: true,
                                speed: 0.0,
                            },
                        );
                    }
                    if g.moving {
                        let p = (w0.0 as f64 + dx as f64, w0.1 as f64 + dy as f64);
                        if (p.0 as i32, p.1 as i32) != pos {
                            pos = put(&w, p);
                        }
                        g.trail.push((now, (p.0, p.1)));
                        g.trail
                            .retain(|(t, _)| now - *t < Duration::from_millis(90));
                        // Shaken hard: Glow is startled.
                        if let (Some(a), Some(b)) = (g.trail.first(), g.trail.last())
                            && b.0 - a.0 >= Duration::from_millis(40)
                            && now - last_scare > Duration::from_secs(2)
                        {
                            let dt = (b.0 - a.0).as_secs_f64();
                            let sp = ((b.1.0 - a.1.0) / dt).hypot((b.1.1 - a.1.1) / dt) / scale;
                            if sp > SCARE {
                                last_scare = now;
                                let _ = w.emit("desk-scare", ());
                            }
                        }
                    }
                }
            } else {
                let g = grab.take().expect("grab");
                if g.moving {
                    let v = match (g.trail.first(), g.trail.last()) {
                        (Some(a), Some(b)) if b.0 > a.0 => {
                            let dt = (b.0 - a.0).as_secs_f64().max(0.016);
                            ((b.1.0 - a.1.0) / dt, (b.1.1 - a.1.1) / dt)
                        }
                        _ => (0.0, 0.0),
                    };
                    let max = 2600.0 * scale;
                    let v = (v.0.clamp(-max, max), v.1.clamp(-max, max));
                    let speed = v.0.hypot(v.1) / scale;
                    if speed > SCARE && now - last_scare > Duration::from_secs(1) {
                        last_scare = now;
                        let _ = w.emit("desk-scare", ());
                    }
                    if speed > 300.0 {
                        glide = Some((now, now, (pos.0 as f64, pos.1 as f64), v));
                    } else {
                        pos = settle(app, &w, pos, scale);
                        save_pos(app, pos);
                        let _ = w.emit("desk-drag", Drag { on: false, speed });
                    }
                }
            }
        }
        // A throw: glides, slowing down, bouncing off the screen's edges.
        if let Some((t0, last, p, v)) = glide.as_mut() {
            let dt = (now - *last).as_secs_f64().min(0.05);
            *last = now;
            let f = (-1.5 * dt).exp();
            v.0 *= f;
            v.1 *= f;
            let next = (p.0 + v.0 * dt, p.1 + v.1 * dt);
            let c = (next.0 + GLOW.0 * scale, next.1 + GLOW.1 * scale);
            let (area, s) = area_at(app, c).unwrap_or(([0.0, 0.0, 1e5, 1e5], scale));
            let (kept, hit_x, hit_y) = keep_in(next, area, s);
            if hit_x {
                v.0 *= -0.6;
            }
            if hit_y {
                v.1 *= -0.6;
            }
            if hit_x || hit_y {
                let _ = w.emit("desk-bump", ());
            }
            *p = kept;
            pos = put(&w, kept);
            if (now - *t0).as_secs_f64() > GLIDE || v.0.hypot(v.1) < 20.0 * scale {
                glide = None;
                save_pos(app, pos);
                let _ = w.emit(
                    "desk-drag",
                    Drag {
                        on: false,
                        speed: 0.0,
                    },
                );
            }
        }

        // A guided move: eases in or out and always arrives.
        if let Some(tw) = tween.as_ref() {
            let u = ((now - tw.t0).as_secs_f64() / tw.secs).min(1.0);
            let e = if tw.dock {
                u * u * u
            } else {
                1.0 - (1.0 - u).powi(3)
            };
            pos = put(
                &w,
                (
                    tw.from.0 + (tw.to.0 - tw.from.0) * e,
                    tw.from.1 + (tw.to.1 - tw.from.1) * e,
                ),
            );
            if u >= 1.0 {
                let dock = tw.dock;
                tween = None;
                tracing::info!(
                    "desk: {} done",
                    if dock {
                        "into the notch"
                    } else {
                        "back to my spot"
                    }
                );
                if dock {
                    if let Ok(mut d) = state.docked.lock() {
                        *d = true;
                    }
                    let _ = app.emit_to(crate::notch::NOTCH, "glow-home", ());
                } else {
                    save_pos(app, pos);
                    let _ = w.emit(
                        "desk-drag",
                        Drag {
                            on: false,
                            speed: 0.0,
                        },
                    );
                }
            }
        }

        // A press that started off Glow (a file from Explorer, maybe).
        if down && !was_down {
            press_elsewhere = grab.is_none();
            press_at = cursor;
            press_moved = false;
        }
        if !down {
            press_elsewhere = false;
        }
        was_down = down;

        let rects = state.rects.lock().map(|r| r.clone()).unwrap_or_default();
        let local =
            cursor.map(|(cx, cy)| ((cx - pos.0) as f64 / scale, (cy - pos.1) as f64 / scale));
        // A plain click near Glow never moves; a file being dragged does.
        if down
            && !press_moved
            && let (Some(a), Some(b)) = (press_at, cursor)
        {
            press_moved = ((b.0 - a.0) as f64).hypot((b.1 - a.1) as f64) > 14.0;
        }
        let carrying = down && press_elsewhere && press_moved;
        let accept = grab.is_some()
            || local.is_some_and(|(x, y)| {
                rects
                    .iter()
                    .any(|r| r.contains(x, y, if carrying { DROP_MARGIN } else { 4.0 }))
            });
        if accept == ignoring {
            ignoring = !accept;
            set_click_through(&w, ignoring);
        }
        let near = local.is_some_and(|(x, y)| {
            x > -200.0 && y > -200.0 && x < SIZE.0 + 200.0 && y < SIZE.1 + 200.0
        });
        std::thread::sleep(
            if grab.as_ref().is_some_and(|g| g.moving) || glide.is_some() || tween.is_some() {
                DRAG_EVERY
            } else if near || down {
                NEAR_EVERY
            } else {
                FAR_EVERY
            },
        );
    }
}

/// Tells the notch whether Glow is out on the desktop (only when that changes).
fn tell_notch(app: &AppHandle, out: bool) {
    static LAST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if LAST.swap(out, std::sync::atomic::Ordering::Relaxed) != out {
        let _ = app.emit_to(crate::notch::NOTCH, "desk-out", out);
    }
}

/// After a slow drop: back inside the screen it was dropped on.
fn settle(app: &AppHandle, w: &WebviewWindow, pos: (i32, i32), scale: f64) -> (i32, i32) {
    let p = (pos.0 as f64, pos.1 as f64);
    let c = (p.0 + GLOW.0 * scale, p.1 + GLOW.1 * scale);
    let Some((area, s)) = area_at(app, c) else {
        return pos;
    };
    let (kept, hx, hy) = keep_in(p, area, s);
    if hx || hy { put(w, kept) } else { pos }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glow_stays_inside_the_screen() {
        let area = [0.0, 0.0, 1920.0, 1040.0];
        // Thrown past the right edge: Glow's centre stops EDGE px inside.
        let ((x, y), hx, hy) = keep_in((1900.0, 300.0), area, 1.0);
        assert!(hx && !hy);
        assert_eq!(x + GLOW.0, 1920.0 - EDGE);
        assert_eq!(y, 300.0);
        // Already inside: untouched.
        let (p, hx, hy) = keep_in((500.0, 300.0), area, 1.0);
        assert_eq!(p, (500.0, 300.0));
        assert!(!hx && !hy);
    }
}
