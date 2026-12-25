//! Desktop scene ("stage"): a full-screen live wallpaper that sits *behind*
//! every other window. Album art, a big clock, lyrics, recently played and a
//! dock with controls + search, all lit by the song.
//!
//! ```text
//!  settings.stage_enabled ─► "stage" + optional "stage-<n>" windows (work area,
//!                            always at the bottom of each screen’s window stack)
//!  settings.stage_layer "wallpaper": instead, the whole screen in the desktop's
//!                            wallpaper layer, under the icons (wallpaper_layer.rs):
//!                            background, clock and lyrics only (?wallpaper=1), no
//!                            clicks, not in the taskbar; re-attached if lost.
//!                            "Move lyrics and clock" lifts it out until Done.
//!  gate thread (only while open: every 1 s, ¼ s while asleep, and at once on
//!  any foreground / minimize / move change anywhere on the desktop):
//!     another window covers ≥ 85 % of that screen? ─► "stage-covered" event
//!         → the page freezes its animations (no frames = ~0 % GPU/CPU)
//!     covered completely (≥ 98 %, e.g. a maximized window or a game)?
//!         → the page is also put to sleep: WebView2 is told it's hidden and
//!           to keep as little memory as it can, which frees its graphics memory
//!     uncovered on the main screen ─► floating desktop lyrics step aside
//! ```

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub const STAGE: &str = "stage";
const RECHECK: Duration = Duration::from_secs(1);
/// While a scene sleeps, look more often: waking late shows a dark screen.
const RECHECK_ASLEEP: Duration = Duration::from_millis(250);
/// Share of the scene one window must cover to freeze it…
const COVERED: f64 = 0.85;
/// …and to put it to sleep (nothing of it is visible).
const BURIED: f64 = 0.98;
/// The scene's own dark, shown for the moment before a waking page draws.
const BACKGROUND: tauri::window::Color = tauri::window::Color(5, 4, 10, 255);

/// Where window-change events wake the gate (set once, by `StageGate::start`).
static WAKE: OnceLock<Sender<Msg>> = OnceLock::new();
/// The open scene windows are in the wallpaper layer (the mode they were made for).
static AS_WALLPAPER: AtomicBool = AtomicBool::new(false);
/// Lifted out of the wallpaper layer to be arranged (until the page's Done).
static ARRANGING: AtomicBool = AtomicBool::new(false);
/// Scene windows with no background of their own (the page says so,
/// `set_clear`): the user's wallpaper shows behind the lyrics and the clock.
static CLEAR: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The scene is the wallpaper on every screen.
static EVERY_SCREEN: AtomicBool = AtomicBool::new(false);
/// Which scene window is being arranged (its label), while `ARRANGING`.
static ARRANGED: Mutex<String> = Mutex::new(String::new());
/// Each screen its own: which window shows which screen's look (label, look id).
static SCREENS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
/// The windows aren't in their usual order: the one being arranged kept its own
/// while screens were switched off or on. Put right when that's done.
static OUT_OF_ORDER: AtomicBool = AtomicBool::new(false);
/// Lost its place in the wallpaper layer (Explorer restarted): try again this often.
const REATTACH_EVERY: Duration = Duration::from_secs(3);

fn is_stage(label: &str) -> bool {
    label == STAGE
        || label
            .strip_prefix("stage-")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Primary first in all-screen mode; missing named screens fall back to primary.
fn selected_screens(names: &[Option<&str>], primary: Option<usize>, selection: &str) -> Vec<usize> {
    if selection == "*" {
        return primary
            .into_iter()
            .chain((0..names.len()).filter(|i| Some(*i) != primary))
            .collect();
    }
    names
        .iter()
        .position(|name| !selection.is_empty() && *name == Some(selection))
        .or(primary)
        .into_iter()
        .collect()
}

/// Which window each screen gets: "stage" for the first, then "stage-1" and so
/// on. `held` (window, look id) is being arranged and keeps its window: with
/// another one, its page would load again and close its editor.
fn labels_for(ids: &[Option<String>], held: Option<&(String, String)>) -> Vec<String> {
    let held = held.filter(|(_, id)| ids.iter().any(|i| i.as_ref() == Some(id)));
    let mut free = (0..)
        .map(|n| match n {
            0 => STAGE.to_string(),
            n => format!("stage-{n}"),
        })
        .filter(|l| held.is_none_or(|(h, _)| h != l));
    ids.iter()
        .filter_map(|id| match held {
            Some((label, h)) if id.as_ref() == Some(h) => Some(label.clone()),
            _ => free.next(),
        })
        .collect()
}

/// The scene page's query: main screen or not, as the wallpaper or not, and
/// (each screen its own) whose look. The one place it's built, so a window
/// switching places keeps its screen.
fn page_query(first: bool, wallpaper: bool, screen: Option<&str>) -> String {
    let mut parts = Vec::new();
    if !first {
        parts.push("primary=0".to_string());
    }
    if wallpaper {
        parts.push("wallpaper=1".to_string());
    }
    if let Some(screen) = screen {
        parts.push(format!("screen={}", encode(screen)));
    }
    parts.join("&")
}

/// Percent-encodes everything but letters, digits and `-_.~` (`\\.\DISPLAY1`).
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn page_url(query: &str) -> String {
    if query.is_empty() {
        "/stage".to_string()
    } else {
        format!("/stage?{query}")
    }
}

/// An open scene window gets the page for `query` if it has another one
/// (moved to another screen's look, or to the other place).
fn ensure_page(w: &tauri::WebviewWindow, query: &str) -> tauri::Result<()> {
    let url = w.url()?;
    // Still loading (about:blank): nothing to reload, it gets the page it was made with.
    if url.scheme() == "about" {
        return Ok(());
    }
    let mut want = url.clone();
    want.set_path("/stage");
    want.set_query((!query.is_empty()).then_some(query));
    // Compared decoded and in any order: the browser may spell the same
    // address another way, and reloading on every settings change would
    // restart the scene (a music video from the start).
    let pairs = |u: &tauri::Url| {
        let mut v: Vec<(String, String)> = u.query_pairs().into_owned().collect();
        v.sort();
        v
    };
    if want.path() == url.path() && pairs(&want) == pairs(&url) {
        return Ok(());
    }
    // Its editor goes with the old page: back into the wallpaper layer.
    if arranging_label().is_some_and(|l| l == w.label()) {
        ARRANGING.store(false, Ordering::Relaxed);
    }
    tracing::info!(
        "desktop scene: {} gets another page ({} -> {})",
        w.label(),
        url.query().unwrap_or(""),
        query
    );
    w.navigate(want)
}

/// Opens one scene per selected monitor (empty = main screen, "*" = all
/// screens; each screen its own: every screen not switched off).
pub fn show(app: &AppHandle, s: &crate::settings::Settings) -> tauri::Result<()> {
    let monitor = s.stage_monitor.as_str();
    // Native scene (beta): no web scene window at all. Uses `s`, not the
    // stored settings: on a settings change they're applied before stored.
    if crate::native_scene::wanted_for(s) && crate::native_scene::send_for(app, s, false) {
        for (label, window) in app.webview_windows() {
            if is_stage(&label) {
                window.destroy()?;
            }
        }
        if let Some(gate) = app.try_state::<StageGate>() {
            let _ = gate.tx.send(Msg::Opened);
        }
        pause_other_wallpapers(false);
        return Ok(());
    }
    native_ui::hide_scene();
    let wallpaper = cfg!(windows) && s.stage_layer == "wallpaper";
    // Switched between the two places: the open windows change in place
    // (closing and making new ones raced: closing finishes later, after the
    // old window had been reused, and took the scene away).
    let switched = AS_WALLPAPER.swap(wallpaper, Ordering::Relaxed) != wallpaper;
    if switched {
        ARRANGING.store(false, Ordering::Relaxed);
    }
    let monitors = app.available_monitors()?;
    let primary = app.primary_monitor()?;
    let primary = primary
        .as_ref()
        .and_then(|p| monitors.iter().position(|m| m.position() == p.position()));
    let names: Vec<_> = monitors
        .iter()
        .map(|m| m.name().map(String::as_str))
        .collect();
    let rects: Vec<_> = monitors.iter().map(rect_of).collect();
    let look =
        |i: usize| names[i].and_then(|n| crate::screens::look_for(s, wallpaper, n, rects[i]));
    let selected = if s.stage_each_screen {
        let mut all = selected_screens(&names, primary, "*");
        all.retain(|&i| !look(i).is_some_and(|l| l.off));
        all
    } else {
        selected_screens(&names, primary, monitor)
    };
    // Each screen its own: the look's id (a screen without one yet uses its name).
    let ids: Vec<Option<String>> = selected
        .iter()
        .map(|&index| {
            if !s.stage_each_screen {
                return None;
            }
            look(index)
                .map(|l| l.screen.clone())
                .or_else(|| names[index].map(str::to_string))
        })
        .collect();
    let held = arranging_label().and_then(|label| {
        let shown = SCREENS.lock().ok()?;
        shown.iter().find(|(l, _)| *l == label).cloned()
    });
    // The one being arranged was switched off: nothing is out in front any more.
    if held
        .as_ref()
        .is_some_and(|(_, id)| !ids.iter().any(|i| i.as_ref() == Some(id)))
    {
        ARRANGING.store(false, Ordering::Relaxed);
    }
    let windows = labels_for(&ids, held.as_ref());
    OUT_OF_ORDER.store(windows != labels_for(&ids, None), Ordering::Relaxed);
    let mut labels = Vec::new();
    let mut screens = Vec::new();
    for ((index, screen), label) in selected.into_iter().zip(ids).zip(windows) {
        let target = &monitors[index];
        let first = label == STAGE;
        if let Some(screen) = &screen {
            screens.push((label.clone(), screen.clone()));
        }
        let query = page_query(first, wallpaper, screen.as_deref());
        let existed = app.get_webview_window(&label);
        let made_now = existed.is_none();
        let window = match existed {
            Some(w) => w,
            None => {
                let url = page_url(&query);
                let w = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url.into()))
                    .title("Glowtune")
                    .decorations(false)
                    .shadow(false)
                    .resizable(false)
                    // A real app: in the taskbar and Alt+Tab. Picking it brings the
                    // scene to the front; switching away sends it back behind
                    // everything as the wallpaper.
                    // (As the wallpaper: neither; it lives in the desktop.)
                    .skip_taskbar(!first || wallpaper)
                    .always_on_bottom(!wallpaper)
                    .focused(false)
                    .visible(false)
                    // Only a window made see-through can be it later (`set_clear`);
                    // until then it has its own dark behind the page.
                    .transparent(true)
                    .build()?;
                w.set_background_color(Some(BACKGROUND))?;
                if let Ok(mut c) = CLEAR.lock() {
                    c.retain(|l| *l != label);
                }
                #[cfg(windows)]
                if first && !wallpaper {
                    crate::thumbbar::install(app, &w);
                }
                let handle = w.clone();
                w.on_window_event(move |e| {
                    if let tauri::WindowEvent::Focused(focused) = e
                        && !handle.is_fullscreen().unwrap_or(false)
                        && !AS_WALLPAPER.load(Ordering::Relaxed)
                    {
                        let _ = handle.set_always_on_bottom(!*focused);
                        if *focused {
                            // Alt+Tab only activates; lift it above the other apps.
                            // Clearing "always on bottom" is applied after this
                            // handler returns, so raise a moment later.
                            let w = handle.clone();
                            std::thread::spawn(move || {
                                std::thread::sleep(Duration::from_millis(60));
                                let target = w.clone();
                                let _ = w.run_on_main_thread(move || {
                                    if target.is_focused().unwrap_or(false) {
                                        raise(&target);
                                    }
                                });
                            });
                        }
                    }
                });
                w
            }
        };
        // (A window made just now already has the right page: reloading it
        // before it had loaded left it blank, at every start as the wallpaper.)
        if !made_now {
            if switched {
                switch_place(&window, first, wallpaper, target)?;
            }
            ensure_page(&window, &query)?;
        }
        // Settings changed while full screen: keep it as it is unless its monitor changed.
        if window.is_fullscreen()? {
            if window
                .current_monitor()?
                .is_some_and(|m| m.position() == target.position())
            {
                labels.push(label);
                continue;
            }
            set_fullscreen(app, &label, false)?;
        }
        // As the wallpaper: the whole screen, like a real one (the taskbar is
        // above it). If there's no desktop to go into, a window behind the others.
        if ARRANGING.load(Ordering::Relaxed)
            && arranging_label().is_some_and(|l| l == label)
            && wallpaper
            && !attached(&window)
        {
            labels.push(label);
            continue;
        }
        let in_desktop = wallpaper && attach(&window, target);
        if !in_desktop {
            if wallpaper {
                window.set_always_on_bottom(true)?;
            }
            let area = target.work_area();
            window.set_position(area.position)?;
            window.set_size(area.size)?;
        }
        window.show()?;
        // Showing resets the window's style: into the desktop again.
        if in_desktop {
            attach(&window, target);
        }
        labels.push(label);
    }
    // Two live wallpapers at once would both use the graphics card: pause the
    // other app while ours covers every screen.
    // (Not while one of ours shows it behind the lyrics.)
    EVERY_SCREEN.store(
        wallpaper && labels.len() == monitors.len(),
        Ordering::Relaxed,
    );
    pause_if_hidden();
    if let Ok(mut m) = SCREENS.lock() {
        *m = screens;
    }
    for (label, window) in app.webview_windows() {
        if is_stage(&label) && !labels.contains(&label) {
            window.destroy()?;
        }
    }
    if let Ok(mut c) = CLEAR.lock() {
        c.retain(|l| labels.contains(l));
    }
    if let Some(gate) = app.try_state::<StageGate>() {
        let _ = gate.tx.send(Msg::Opened);
    }
    Ok(())
}

/// Full screen: the whole monitor, over the taskbar and desktop widgets, under the glow.
/// Off: back to a wallpaper behind every window.
pub fn set_fullscreen(app: &AppHandle, label: &str, on: bool) -> tauri::Result<()> {
    if !is_stage(label) {
        return Ok(());
    }
    let Some(w) = app.get_webview_window(label) else {
        return Ok(());
    };
    let Some(m) = w.current_monitor()?.or(app.primary_monitor()?) else {
        return Ok(());
    };
    // The window system's own borderless full screen: one step instead of a
    // visible move-then-resize. Not "always on top", so the edge glow stays above.
    if on {
        detach(&w, &m);
        w.set_always_on_bottom(false)?;
        w.set_fullscreen(true)?;
        w.set_focus()?;
    } else {
        w.set_fullscreen(false)?;
        if !(AS_WALLPAPER.load(Ordering::Relaxed) && attach(&w, &m)) {
            let area = m.work_area();
            w.set_position(area.position)?;
            w.set_size(area.size)?;
            w.set_always_on_bottom(true)?;
        }
    }
    let _ = app.emit_to(label, "stage-fullscreen", on);
    Ok(())
}

pub fn hide(app: &AppHandle) -> tauri::Result<()> {
    native_ui::hide_scene();
    EVERY_SCREEN.store(false, Ordering::Relaxed);
    pause_other_wallpapers(false);
    for (label, window) in app.webview_windows() {
        if is_stage(&label) {
            window.destroy()?;
        }
    }
    if let Some(gate) = app.try_state::<StageGate>() {
        let _ = gate.tx.send(Msg::Closed);
    }
    Ok(())
}

enum Msg {
    Opened,
    Closed,
    /// Some window came to the front, was minimized or moved: look again.
    Recheck,
}

/// Waits for the next message (or `wait`, when given). Rechecks that piled up
/// meanwhile (a window dragged around) count once. `Err` = the app is closing.
fn next(rx: &Receiver<Msg>, wait: Option<Duration>) -> Result<Vec<Msg>, ()> {
    let first = match wait {
        Some(t) => match rx.recv_timeout(t) {
            Ok(m) => Some(m),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return Err(()),
        },
        None => Some(rx.recv().map_err(|_| ())?),
    };
    let mut all: Vec<Msg> = first.into_iter().collect();
    all.extend(rx.try_iter().filter(|m| !matches!(m, Msg::Recheck)));
    Ok(all)
}

/// Watches whether each scene is actually visible (not buried under windows).
pub struct StageGate {
    tx: Sender<Msg>,
    /// Open, uncovered and on the main screen: the floating lyrics hide.
    on_main_screen: Arc<AtomicBool>,
}

impl StageGate {
    pub fn start(app: AppHandle) -> Self {
        let (tx, rx) = mpsc::channel();
        let _ = WAKE.set(tx.clone());
        let on_main_screen = Arc::new(AtomicBool::new(false));
        let flag = on_main_screen.clone();
        std::thread::Builder::new()
            .name("glowtune-stage-gate".into())
            .spawn(move || {
                let mut open = false;
                let mut covered = HashMap::new();
                let mut asleep: HashMap<String, bool> = HashMap::new();
                let mut topology = String::new();
                let mut last_reattach = Instant::now();
                loop {
                    // Paused or playing, an open scene is watched: one window
                    // list a second costs nothing, and a sleeping scene must
                    // wake when it's uncovered even while the music is paused.
                    let wait = open.then(|| {
                        if asleep.values().any(|a| *a) {
                            RECHECK_ASLEEP
                        } else {
                            RECHECK
                        }
                    });
                    let Ok(msgs) = next(&rx, wait) else { return };
                    let mut opened = false;
                    for msg in msgs {
                        match msg {
                            Msg::Recheck => {}
                            Msg::Opened => {
                                open = true;
                                opened = true;
                                covered.clear();
                                asleep.clear();
                                watch_windows(&app, true);
                            }
                            Msg::Closed => {
                                open = false;
                                covered.clear();
                                asleep.clear();
                                watch_windows(&app, false);
                            }
                        }
                    }
                    // Reconcile hot-plug/resolution changes only while active; sleep while paused.
                    if open && let Ok(monitors) = app.available_monitors() {
                        let next =
                            format!("{:?}:{:?}", monitors, app.primary_monitor().ok().flatten());
                        let changed = next != topology;
                        topology = next;
                        if changed && !opened {
                            let settings = app.state::<crate::AppSettings>();
                            let current = settings.current.lock().ok().map(|s| s.clone());
                            // Window creation stays on this worker, never the Windows UI thread.
                            if let Some(s) = current
                                && s.stage_enabled
                                && let Err(e) = show(&app, &s)
                            {
                                eprintln!("stage monitor refresh: {e}");
                                // Retry a transient monitor/window error on the next active tick.
                                topology.clear();
                            }
                        }
                    }
                    let primary = app.primary_monitor().ok().flatten();
                    let mut main = false;
                    let windows = app.webview_windows();
                    // Arranging a scene that's gone: nothing to wait for.
                    if arranging_label().is_some_and(|l| !windows.contains_key(&l)) {
                        ARRANGING.store(false, Ordering::Relaxed);
                    }
                    // As the wallpaper: an Explorer restart takes the desktop
                    // (and our windows in it) away. Put the scene back.
                    if open
                        && AS_WALLPAPER.load(Ordering::Relaxed)
                        && !ARRANGING.load(Ordering::Relaxed)
                        && last_reattach.elapsed() >= REATTACH_EVERY
                        && !crate::native_scene::wanted(&app)
                    {
                        let stages: Vec<_> = windows.iter().filter(|(l, _)| is_stage(l)).collect();
                        let lost = stages.is_empty()
                            || stages
                                .iter()
                                .any(|(_, w)| !w.is_fullscreen().unwrap_or(false) && !attached(w));
                        let settings = app.state::<crate::AppSettings>();
                        let current = settings.current.lock().ok().map(|s| s.clone());
                        if lost
                            && let Some(s) = current
                            && s.stage_enabled
                        {
                            last_reattach = Instant::now();
                            tracing::info!("desktop scene: back into the wallpaper layer");
                            if let Err(e) = show(&app, &s) {
                                tracing::warn!("desktop scene: {e}");
                            }
                            continue;
                        }
                    }
                    covered.retain(|label, _| windows.contains_key(label));
                    asleep.retain(|label, _| windows.contains_key(label));
                    for (label, window) in windows {
                        if !open || !is_stage(&label) {
                            continue;
                        }
                        let share = coverage(&window);
                        let now_covered = share >= COVERED;
                        let now_asleep = share >= BURIED;
                        let was_asleep = asleep.insert(label.clone(), now_asleep).unwrap_or(false);
                        // Waking: draw again first, then tell the page it's seen.
                        if was_asleep && !now_asleep {
                            set_awake(&window, true);
                        }
                        if covered.insert(label.clone(), now_covered) != Some(now_covered) {
                            let _ = app.emit_to(&label, "stage-covered", now_covered);
                        }
                        // Sleeping: the page has frozen itself, now let it go.
                        if now_asleep && !was_asleep {
                            set_awake(&window, false);
                        }
                        main |= !now_covered
                            && primary.as_ref().is_some_and(|p| {
                                window
                                    .current_monitor()
                                    .ok()
                                    .flatten()
                                    .is_some_and(|m| m.position() == p.position())
                            });
                    }
                    // Native scene: stand still while mostly covered. (It has
                    // no lyrics yet, so the floating lyrics stay up.)
                    #[cfg(windows)]
                    if open
                        && crate::native_scene::wanted(&app)
                        && let Some(hwnd) = native_ui::scene_window()
                    {
                        let share = cover::coverage(hwnd);
                        crate::native_scene::send(&app, share >= COVERED);
                    }
                    if flag.swap(main, Ordering::Relaxed) != main
                        && let Some(g) = app.try_state::<crate::lyrics_gate::LyricsGate>()
                    {
                        g.changed();
                    }
                }
            })
            .expect("spawn stage gate");
        Self { tx, on_main_screen }
    }

    /// Play/pause: an open scene is watched either way; just look again now.
    pub fn playing(&self, _playing: bool) {
        let _ = self.tx.send(Msg::Recheck);
    }

    /// A song or its colours changed: look again now (the native scene).
    pub fn changed(&self) {
        let _ = self.tx.send(Msg::Recheck);
    }

    /// The scene is showing its own lyrics on the main screen right now.
    pub fn on_main_screen(&self) -> bool {
        self.on_main_screen.load(Ordering::Relaxed)
    }
}

pub(crate) fn is_covered(window: &tauri::WebviewWindow) -> bool {
    coverage(window) >= COVERED
}

/// How much of the scene the biggest single window above it hides (0–1).
#[cfg(windows)]
fn coverage(window: &tauri::WebviewWindow) -> f64 {
    let Ok(hwnd) = window.hwnd() else {
        return 0.0;
    };
    // Tauri may link a different `windows` crate version: pass the raw handle.
    cover::coverage(hwnd.0 as isize)
}

#[cfg(not(windows))]
fn coverage(_window: &tauri::WebviewWindow) -> f64 {
    0.0
}

/// Asleep: WebView2 is told the page is hidden (no frames, timers slowed,
/// `document.hidden`) and to keep as little memory as it can, which frees the
/// graphics memory it holds for the scene. Awake: back to normal.
#[cfg(windows)]
fn set_awake(window: &tauri::WebviewWindow, awake: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows::core::Interface;
    let result = window.with_webview(move |webview| {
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
        tracing::warn!("desktop scene sleep: {e}");
    }
}

#[cfg(not(windows))]
fn set_awake(_window: &tauri::WebviewWindow, _awake: bool) {}

/// While a scene is open, any window coming to the front, minimizing,
/// restoring or being dropped somewhere wakes the gate at once, so a sleeping
/// scene is drawing again before the window in front has finished moving away.
#[cfg(windows)]
fn watch_windows(app: &AppHandle, on: bool) {
    let _ = app.run_on_main_thread(move || cover::watch(on));
}

#[cfg(not(windows))]
fn watch_windows(_app: &AppHandle, _on: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_selection_preserves_primary_and_falls_back() {
        let names = [Some("left"), Some("main"), None];
        assert_eq!(selected_screens(&names, Some(1), "*"), [1, 0, 2]);
        assert_eq!(selected_screens(&names, Some(1), ""), [1]);
        assert_eq!(selected_screens(&names, Some(1), "left"), [0]);
        assert_eq!(selected_screens(&names, Some(1), "unplugged"), [1]);
        assert_eq!(selected_screens(&names, None, "*"), [0, 1, 2]);
        assert!(selected_screens(&[], None, "*").is_empty());
    }

    #[test]
    fn page_query_carries_the_screen() {
        assert_eq!(page_query(true, false, None), "");
        assert_eq!(page_query(false, true, None), "primary=0&wallpaper=1");
        let q = page_query(true, false, Some(r"\\.\DISPLAY1"));
        assert_eq!(q, "screen=%5C%5C.%5CDISPLAY1");
        let url = tauri::Url::parse(&format!("http://tauri.localhost/stage?{q}")).unwrap();
        let (_, v) = url.query_pairs().next().unwrap();
        assert_eq!(v, r"\\.\DISPLAY1", "the page reads the id back");
    }

    /// Switching screens off and on in the wallpaper's side panel must never
    /// take the window it's in away from its screen.
    #[test]
    fn the_window_being_arranged_keeps_its_screen() {
        let ids = |l: &[&str]| l.iter().map(|i| Some(i.to_string())).collect::<Vec<_>>();
        let held = |l: &str, id: &str| Some((l.to_string(), id.to_string()));
        let go = |l: &[&str], h: Option<(String, String)>| labels_for(&ids(l), h.as_ref());
        assert_eq!(go(&["main", "two"], None), ["stage", "stage-1"]);
        // On screen 2, the main screen goes off and comes back.
        assert_eq!(go(&["two"], held("stage-1", "two")), ["stage-1"]);
        assert_eq!(
            go(&["main", "two"], held("stage-1", "two")),
            ["stage", "stage-1"]
        );
        // Done with the main screen off (now "stage"), out again, main on.
        assert_eq!(
            go(&["main", "two"], held("stage", "two")),
            ["stage-1", "stage"]
        );
        // On the main screen, a screen in between goes off.
        assert_eq!(
            go(&["main", "three"], held("stage", "main")),
            ["stage", "stage-1"]
        );
        // Its own screen went off: it holds nothing.
        assert_eq!(go(&["two"], held("stage", "main")), ["stage"]);
        // Same on every screen: no ids to hold.
        assert_eq!(labels_for(&[None, None], None), ["stage", "stage-1"]);
        assert!(labels_for(&[], None).is_empty());
    }

    #[test]
    fn stage_labels_exclude_unrelated_windows() {
        for label in ["stage", "stage-1", "stage-23"] {
            assert!(is_stage(label));
        }
        for label in ["service", "settings", "stage-", "stage-video"] {
            assert!(!is_stage(label));
        }
    }
}

#[cfg(windows)]
mod cover {
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Dwm::{
        DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetClassNameW, GetWindowLongPtrW, GetWindowRect,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    };
    use windows::core::BOOL;

    struct Scan {
        stage: HWND,
        area: RECT,
        own_pid: u32,
        /// Largest share of the scene one window above it hides.
        most: f64,
    }

    /// The window-change hook while a scene is open (0 = none).
    static HOOK: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

    /// Starts or stops the window-change hook. Main thread only: the hook's
    /// events arrive through this thread's message loop.
    pub fn watch(on: bool) {
        use std::sync::atomic::Ordering;
        use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
        use windows::Win32::UI::WindowsAndMessaging::{
            EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, WINEVENT_OUTOFCONTEXT,
        };
        let old = HOOK.swap(0, Ordering::Relaxed);
        if old != 0 {
            // SAFETY: a hook this thread set earlier.
            let _ = unsafe { UnhookWinEvent(HWINEVENTHOOK(old as *mut _)) };
        }
        if on {
            // Foreground changes, move/resize ends and minimize start/end: the
            // system events between those two, all rare (not every mouse move).
            // SAFETY: out-of-context hook with a plain function as callback.
            let hook = unsafe {
                SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_MINIMIZEEND,
                    None,
                    Some(changed),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            HOOK.store(hook.0 as isize, Ordering::Relaxed);
        }
    }

    unsafe extern "system" fn changed(
        _hook: windows::Win32::UI::Accessibility::HWINEVENTHOOK,
        _event: u32,
        _hwnd: HWND,
        _object: i32,
        _child: i32,
        _thread: u32,
        _time: u32,
    ) {
        if let Some(tx) = super::WAKE.get() {
            let _ = tx.send(super::Msg::Recheck);
        }
    }

    /// HWND_TOP without moving, resizing or stealing activation.
    pub fn to_top(hwnd: isize) {
        use windows::Win32::UI::WindowsAndMessaging::{
            HWND_TOP, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetWindowPos,
        };
        let hwnd = HWND(hwnd as *mut _);
        // SAFETY: z-order change on our own window handle.
        unsafe {
            let _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
            let _ = SetForegroundWindow(hwnd);
        }
    }

    /// The largest share (0–1) of the scene that one other window above it covers.
    pub fn coverage(stage: isize) -> f64 {
        let stage = HWND(stage as *mut _);
        let mut area = RECT::default();
        // SAFETY: plain Win32 query on a window handle we own.
        if unsafe { GetWindowRect(stage, &mut area) }.is_err() {
            return 0.0;
        }
        // Only the part outside the taskbar counts: the taskbar is always
        // above the scene, so a maximized window hides all that's left of it
        // (unclipped, a full-screen scene under a maximized window read 97 %
        // and never went to sleep).
        {
            use windows::Win32::Graphics::Gdi::{
                GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
            };
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            // SAFETY: plain Win32 queries on our own window handle.
            if unsafe {
                GetMonitorInfoW(
                    MonitorFromWindow(stage, MONITOR_DEFAULTTONEAREST),
                    &mut info,
                )
            }
            .as_bool()
            {
                let work = info.rcWork;
                let clipped = RECT {
                    left: area.left.max(work.left),
                    top: area.top.max(work.top),
                    right: area.right.min(work.right),
                    bottom: area.bottom.min(work.bottom),
                };
                if clipped.right > clipped.left && clipped.bottom > clipped.top {
                    area = clipped;
                }
            }
        }
        let mut scan = Scan {
            stage,
            area,
            own_pid: std::process::id(),
            most: 0.0,
        };
        // SAFETY: the callback only runs during this call; `scan` outlives it.
        let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut scan as *mut Scan as isize)) };
        scan.most
    }

    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the `Scan` passed by `covered`, alive for the whole enumeration.
        let scan = unsafe { &mut *(data.0 as *mut Scan) };
        // EnumWindows goes top to bottom: everything after the scene is below it.
        if hwnd == scan.stage {
            return false.into();
        }
        // SAFETY: read-only Win32 queries on a handle given by EnumWindows.
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return true.into();
            }
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if ex & WS_EX_TRANSPARENT.0 != 0 {
                return true.into(); // click-through overlays (game/Discord overlays)
            }
            // Invisible full-screen overlays and desktop widgets (NVIDIA GeForce
            // Overlay, Rainmeter): layered tool / no-activate windows.
            if ex & WS_EX_LAYERED.0 != 0 && ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
                return true.into();
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == scan.own_pid {
                return true.into();
            }
            // The desktop itself (icons layer, wallpaper hosts) and the taskbar.
            let mut class = [0u16; 64];
            let n = GetClassNameW(hwnd, &mut class).max(0) as usize;
            let class = String::from_utf16_lossy(&class[..n]);
            if matches!(
                class.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return true.into();
            }
            let mut cloaked = 0u32;
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut _,
                std::mem::size_of::<u32>() as u32,
            )
            .is_ok()
                && cloaked != 0
            {
                return true.into(); // hidden UWP / other virtual desktop
            }
            let mut r = RECT::default();
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut r as *mut RECT as *mut _,
                std::mem::size_of::<RECT>() as u32,
            )
            .is_err()
                && GetWindowRect(hwnd, &mut r).is_err()
            {
                return true.into();
            }
            scan.most = scan.most.max(overlap(&r, &scan.area));
            if scan.most >= super::BURIED {
                return false.into(); // can't get more hidden than that
            }
        }
        true.into()
    }

    fn overlap(r: &RECT, area: &RECT) -> f64 {
        let w = (r.right.min(area.right) - r.left.max(area.left)).max(0) as f64;
        let h = (r.bottom.min(area.bottom) - r.top.max(area.top)).max(0) as f64;
        let total = ((area.right - area.left) as f64 * (area.bottom - area.top) as f64).max(1.0);
        w * h / total
    }
}

/// Into the desktop's wallpaper layer over the whole monitor (false = couldn't).
#[cfg(windows)]
fn attach(w: &tauri::WebviewWindow, m: &tauri::Monitor) -> bool {
    let Ok(h) = w.hwnd() else {
        return false;
    };
    let h = h.0 as isize;
    // (Showing a window resets its styles, so this too is set every time.)
    crate::wallpaper_layer::attach(h, rect_of(m)) && {
        crate::wallpaper_layer::see_through(h, is_clear(w.label()));
        true
    }
}

#[cfg(not(windows))]
fn attach(_w: &tauri::WebviewWindow, _m: &tauri::Monitor) -> bool {
    false
}

#[cfg(windows)]
fn attached(w: &tauri::WebviewWindow) -> bool {
    w.hwnd()
        .is_ok_and(|h| crate::wallpaper_layer::is_attached(h.0 as isize))
}

#[cfg(not(windows))]
fn attached(_w: &tauri::WebviewWindow) -> bool {
    true
}

fn rect_of(m: &tauri::Monitor) -> [i32; 4] {
    let (p, s) = (m.position(), m.size());
    [p.x, p.y, s.width as i32, s.height as i32]
}

/// Out of the wallpaper layer, if it's in it, over monitor `m` (to be
/// arranged, or for full screen).
fn detach(w: &tauri::WebviewWindow, m: &tauri::Monitor) {
    #[cfg(windows)]
    if attached(w)
        && let Ok(h) = w.hwnd()
    {
        crate::wallpaper_layer::see_through(h.0 as isize, false);
        crate::wallpaper_layer::detach(h.0 as isize, rect_of(m));
    }
    #[cfg(not(windows))]
    let _ = (w, m);
}

/// An open scene window moves to the other place: out of the desktop (or
/// readied for it; the caller attaches it), taskbar and stacking for that
/// place. (`ensure_page` then reloads its page for it: `?wallpaper=1` has
/// fewer parts and its own layout.)
fn switch_place(
    w: &tauri::WebviewWindow,
    first: bool,
    wallpaper: bool,
    m: &tauri::Monitor,
) -> tauri::Result<()> {
    if !wallpaper {
        detach(w, m);
    }
    w.set_skip_taskbar(!first || wallpaper)?;
    w.set_always_on_bottom(!wallpaper)
}

/// "Move lyrics and clock": the wallpaper scene comes out in front, with its
/// layout editor on, until the page says it's done (`arranged`). `screen`:
/// that screen's scene (each screen its own), else the main one's. Behind
/// your windows, the scene only comes to the front with its editor on.
pub fn arrange(app: &AppHandle, screen: Option<&str>) -> tauri::Result<()> {
    let label = screen
        .and_then(|sc| {
            SCREENS
                .lock()
                .ok()?
                .iter()
                .find(|(_, id)| id == sc)
                .map(|(l, _)| l.clone())
        })
        .unwrap_or_else(|| STAGE.to_string());
    let Some(w) = app.get_webview_window(&label) else {
        return Ok(());
    };
    if !AS_WALLPAPER.load(Ordering::Relaxed) {
        w.show()?;
        raise(&w);
        w.set_focus()?;
        let _ = app.emit_to(&label, "stage-arrange", true);
        return Ok(());
    }
    let Some(m) = w.current_monitor()?.or(app.primary_monitor()?) else {
        return Ok(());
    };
    // Another one still out: back in first.
    if let Some(old) = arranging_label()
        && old != label
    {
        let _ = app.emit_to(&old, "stage-arrange", false);
        arranged(app, None)?;
    }
    if let Ok(mut a) = ARRANGED.lock() {
        a.clone_from(&label);
    }
    ARRANGING.store(true, Ordering::Relaxed);
    tracing::info!("desktop scene: out of the wallpaper layer to be arranged");
    detach(&w, &m);
    w.set_always_on_bottom(false)?;
    w.show()?;
    raise(&w);
    w.set_focus()?;
    let _ = app.emit_to(&label, "stage-arrange", true);
    Ok(())
}

/// The wallpaper scene is out in front being arranged.
pub fn is_arranging() -> bool {
    ARRANGING.load(Ordering::Relaxed)
}

/// The label of the scene window out in front being arranged.
pub fn arranging_label() -> Option<String> {
    if !is_arranging() {
        return None;
    }
    ARRANGED
        .lock()
        .ok()
        .map(|l| l.clone())
        .filter(|l| !l.is_empty())
}

/// The page's Done after `arrange`: back into the wallpaper layer. `from`:
/// the window whose Done it is (another one may be out by now).
pub fn arranged(app: &AppHandle, from: Option<&str>) -> tauri::Result<()> {
    let out = arranging_label();
    if from.is_some_and(|f| out.as_deref().is_some_and(|o| o != f)) {
        return Ok(());
    }
    if !ARRANGING.swap(false, Ordering::Relaxed) {
        return Ok(());
    }
    tracing::info!("desktop scene: arranged, back into the wallpaper layer");
    let label = ARRANGED
        .lock()
        .ok()
        .map(|l| l.clone())
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| STAGE.to_string());
    let Some(w) = app.get_webview_window(&label) else {
        return Ok(());
    };
    if AS_WALLPAPER.load(Ordering::Relaxed)
        && let Some(m) = w.current_monitor()?.or(app.primary_monitor()?)
        && !attach(&w, &m)
    {
        w.set_always_on_bottom(true)?;
    }
    // Done (not only moving on to another screen): every window in its usual
    // order again.
    if from.is_some() && OUT_OF_ORDER.load(Ordering::Relaxed) {
        let s = crate::current_settings(app);
        if s.stage_enabled {
            show(app, &s)?;
        }
    }
    Ok(())
}

fn is_clear(label: &str) -> bool {
    CLEAR.lock().is_ok_and(|c| c.iter().any(|l| l == label))
}

/// The page's background is "None" (or no longer): its window lets the user's
/// own wallpaper through, or has its own dark again.
pub fn set_clear(w: &tauri::WebviewWindow, on: bool) -> tauri::Result<()> {
    if !is_stage(w.label()) {
        return Ok(());
    }
    if let Ok(mut c) = CLEAR.lock() {
        c.retain(|l| l != w.label());
        if on {
            c.push(w.label().to_string());
        }
    }
    #[cfg(windows)]
    if attached(w)
        && let Ok(h) = w.hwnd()
    {
        crate::wallpaper_layer::see_through(h.0 as isize, on);
    }
    w.set_background_color(Some(if on {
        tauri::window::Color(0, 0, 0, 0)
    } else {
        BACKGROUND
    }))?;
    pause_if_hidden();
    Ok(())
}

/// Pauses other live wallpapers while ours cover every screen and none of
/// them shows what's behind it; else they run.
fn pause_if_hidden() {
    let seen = CLEAR.lock().is_ok_and(|c| !c.is_empty());
    pause_other_wallpapers(EVERY_SCREEN.load(Ordering::Relaxed) && !seen);
}

fn pause_other_wallpapers(pause: bool) {
    #[cfg(windows)]
    crate::wallpaper_layer::pause_others(pause);
    #[cfg(not(windows))]
    let _ = pause;
}

/// Puts the scene at the top of the normal (not topmost) window stack.
fn raise(w: &tauri::WebviewWindow) {
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() {
        cover::to_top(h.0 as isize);
    }
    #[cfg(not(windows))]
    let _ = w.set_focus();
}
