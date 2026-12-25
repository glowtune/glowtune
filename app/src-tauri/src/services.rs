//! Service views (PLAN.md section 5): Spotify, Apple Music, YouTube Music and
//! SoundCloud web players in their own window, logged in once inside the app
//! (each service keeps its own saved profile).
//!
//! ```text
//!  tray / player ──open──► one "service" window (the other one is destroyed first)
//!                             │  own WebView2 profile per service → logins survive restarts
//!                             └─ plays audio → Windows media controls → hub (glow, lyrics)
//! ```
//!
//! Security: the service window loads remote sites, so it's in no Tauri
//! capability (see capabilities/default.json): pages can't call app commands.

use std::sync::Mutex;

use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const SERVICE: &str = "service";

/// Tauri's default WebView2 flags, plus autoplay so "play" from Glowtune can
/// start music without a click inside the page, plus no timer throttling for
/// a hidden or covered page: the player's own timers fetch the next bit of
/// the song, and Glowtune plays it faster for a while (fast fill), so a
/// throttled page could run out of sound and stall for up to a minute
/// (seen in Test 111). And a window that is only covered (by the scene, say)
/// stays "visible" to the page: covered and not yet making sound (a new song
/// still loading), the page was frozen outright, for 18 to 39 s, while its
/// player kept playing at the fast-fill speed until it ran dry (Test 114).
/// Minimized or closed-while-playing stays "visible" too (see `set_background`).
pub(crate) const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,IntensiveWakeUpThrottling,CalculateNativeWinOcclusion \n     --autoplay-policy=no-user-gesture-required --disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows";

/// A "press play on the top result" script waiting for its page to finish loading.
static PENDING_PLAY: Mutex<Option<(Service, bool, String)>> = Mutex::new(None);

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Service {
    Spotify,
    AppleMusic,
    YoutubeMusic,
    Soundcloud,
}

impl Service {
    pub fn id(self) -> &'static str {
        match self {
            Service::Spotify => "spotify",
            Service::AppleMusic => "apple-music",
            Service::YoutubeMusic => "youtube-music",
            Service::Soundcloud => "soundcloud",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Service::Spotify => "Spotify",
            Service::AppleMusic => "Apple Music",
            Service::YoutubeMusic => "YouTube Music",
            Service::Soundcloud => "SoundCloud",
        }
    }

    pub(crate) fn url(self) -> &'static str {
        match self {
            Service::Spotify => "https://open.spotify.com/",
            Service::AppleMusic => "https://music.apple.com/",
            Service::YoutubeMusic => "https://music.youtube.com/",
            Service::Soundcloud => "https://soundcloud.com/discover",
        }
    }

    /// The service's own search page for `query`.
    pub fn search_url(self, query: &str) -> String {
        let q = crate::search::encode(query);
        match self {
            Service::Spotify => format!("https://open.spotify.com/search/{q}"),
            Service::AppleMusic => format!("https://music.apple.com/search?term={q}"),
            Service::YoutubeMusic => format!("https://music.youtube.com/search?q={q}"),
            Service::Soundcloud => format!("https://soundcloud.com/search?q={q}"),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "spotify" => Some(Service::Spotify),
            "apple-music" => Some(Service::AppleMusic),
            "youtube-music" => Some(Service::YoutubeMusic),
            "soundcloud" => Some(Service::Soundcloud),
            _ => None,
        }
    }
}

/// Which service the open window shows (window titles change while browsing).
pub(crate) fn open_service(app: &AppHandle) -> Option<Service> {
    let w = app.get_webview_window(SERVICE)?;
    let url = w.url().ok()?;
    let host = url.host_str()?;
    if host.ends_with("spotify.com") {
        Some(Service::Spotify)
    } else if host.ends_with("apple.com") {
        Some(Service::AppleMusic)
    } else if host.ends_with("youtube.com") || host.ends_with("google.com") {
        Some(Service::YoutubeMusic)
    } else if host.ends_with("soundcloud.com") {
        Some(Service::Soundcloud)
    } else {
        None
    }
}

/// Opens (or focuses) a service. Only one service webview lives at a time:
/// each costs ~100+ MB, so switching destroys the previous one.
pub fn show(app: &AppHandle, service: Service) -> tauri::Result<()> {
    show_at(app, service, None)
}

/// Like [`show`], but lands on `url` (a page of that service, e.g. its search).
/// Set for the next play that must not take the screen (a full-screen game
/// is in front): the service window loads and plays hidden, the game keeps
/// focus. Open it from the tray to see it. Taken (reset) by the next show.
pub static QUIET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn show_at(app: &AppHandle, service: Service, url: Option<String>) -> tauri::Result<()> {
    let quiet = QUIET.swap(false, std::sync::atomic::Ordering::SeqCst);
    if let Some(w) = app.get_webview_window(SERVICE) {
        if open_service(app) == Some(service) {
            if let Some(url) = url.as_deref().and_then(|u| u.parse().ok()) {
                w.navigate(url)?;
            }
            if quiet {
                return Ok(());
            }
            w.unminimize()?;
            w.show()?;
            set_background(&w, false);
            return w.set_focus();
        }
        w.destroy()?;
    }
    match build(app, service, url.as_deref(), quiet) {
        Err(e) if is_profile_busy(&e) => {
            // The previous webview's helper processes still hold the profile
            // for a moment after closing. Retry off the main thread.
            let app = app.clone();
            let url = url.clone();
            std::thread::spawn(move || {
                for attempt in 1..=6 {
                    std::thread::sleep(std::time::Duration::from_millis(250 * attempt));
                    match build(&app, service, url.as_deref(), quiet) {
                        Ok(()) => return,
                        Err(e) if is_profile_busy(&e) => continue,
                        Err(e) => {
                            tracing::error!("could not open {}: {e}", service.title());
                            return;
                        }
                    }
                }
                tracing::error!(
                    "could not open {}: its profile stayed busy",
                    service.title()
                );
            });
            Ok(())
        }
        other => other,
    }
}

/// Errors that go away a moment after the previous service window closed:
/// WebView2 error 0x800700AA ("The requested resource is in use"), and the
/// old window still holding the `service` label while it is being destroyed.
fn is_profile_busy(e: &tauri::Error) -> bool {
    let text = e.to_string();
    text.contains("800700AA")
        || text.contains("resource is in use")
        || text.contains("already exists")
}

fn build(app: &AppHandle, service: Service, start: Option<&str>, quiet: bool) -> tauri::Result<()> {
    let url = start
        .and_then(|u| u.parse().ok())
        .unwrap_or_else(|| service.url().parse().expect("static service URL is valid"));
    let profile = app
        .path()
        .app_local_data_dir()?
        .join("services")
        .join(service.id());
    let block_ads = app
        .state::<crate::AppSettings>()
        .current
        .lock()
        .map(|s| s.block_ads)
        .unwrap_or(true);
    let adblock = app.state::<crate::adblock::AdBlock>().inner().clone();
    let mut builder = WebviewWindowBuilder::new(app, SERVICE, WebviewUrl::External(url));
    if block_ads {
        // Before the first page loads, or they would miss it.
        for script in crate::adblock::page_scripts(&adblock, service.url()) {
            builder = builder.initialization_script(script);
        }
    }
    let window = builder
        .title(format!("{} · Glowtune", service.title()))
        .inner_size(1120.0, 760.0)
        .min_inner_size(640.0, 480.0)
        .center()
        .visible(!quiet)
        .focused(!quiet)
        // Separate WebView2 profile per service: cookies/logins persist and
        // never mix between services.
        .data_directory(profile)
        .disable_drag_drop_handler()
        .additional_browser_args(BROWSER_ARGS)
        .initialization_script(INPUT_TRACKER)
        // Fast fill for the blend's delay (see media_rate.js and sound.rs).
        .initialization_script(MEDIA_RATE)
        // Spotify's own lyrics for songs LRCLIB lacks (see spotify_lyrics).
        .initialization_script(
            if crate::spotify_lyrics::ENABLED && crate::lyrics_service::more_enabled(app) {
                crate::spotify_lyrics::AUTH_SCRIPT
            } else {
                ""
            },
        )
        .on_new_window(move |url, _| popup(service, &url))
        .on_page_load(move |w, payload| {
            if payload.event() != PageLoadEvent::Finished {
                return;
            }
            let due = PENDING_PLAY.lock().ok().and_then(|mut p| {
                p.take_if(|(s, _, url)| *s == service && payload.url().as_str() == url)
            });
            if let Some((_, direct, _)) = due
                && let Err(e) = w.eval(if direct {
                    direct_play_script(service)
                } else {
                    autoplay_script(service)
                })
            {
                tracing::warn!("autoplay on {}: {e}", service.title());
            }
        })
        .build()?;
    if block_ads {
        crate::adblock::install(&window, adblock)?;
    }
    // Sound effects follow the window: on while it lives, off when it closes.
    let sound_app = app.clone();
    let handle = window.clone();
    window.on_window_event(move |event| match event {
        tauri::WindowEvent::Destroyed => {
            if let Some(sound) = sound_app.try_state::<crate::sound::Sound>() {
                sound.window_closed();
            }
        }
        // Closing it while it plays keeps the music: the window goes away
        // (out of the taskbar, drawing nothing, memory trimmed), the page
        // keeps playing. Paused, it closes for real.
        tauri::WindowEvent::CloseRequested { api, .. } if web_playing(&sound_app) => {
            api.prevent_close();
            let _ = handle.hide();
            set_background(&handle, true);
            keep_playing_note(&sound_app, service);
            watch_hidden(&sound_app);
        }
        // Minimized: nothing of it is on screen, so draw nothing and keep
        // as little memory as possible; restored: back to normal.
        tauri::WindowEvent::Resized(_) => {
            let low =
                handle.is_minimized().unwrap_or(false) || !handle.is_visible().unwrap_or(true);
            set_background(&handle, low);
        }
        _ => {}
    });
    report_browser_process(app, &window);
    tracing::info!("opened {}", service.title());
    Ok(())
}

/// The service window is what's playing right now.
fn web_playing(app: &AppHandle) -> bool {
    app.try_state::<std::sync::Arc<crate::hub::Shared>>()
        .and_then(|s| {
            s.snapshot.lock().ok().map(|s| {
                s.playback.status == "playing"
                    && s.track.as_ref().is_some_and(|t| t.source == "Web player")
            })
        })
        .unwrap_or(false)
}

/// Out of sight (minimized or closed-while-playing) the page stays "visible"
/// and keeps its normal memory: a hidden page that isn't making sound for a
/// moment (the next song still loading) was frozen for 18 to 39 s, playing
/// on fast and then going silent (Test 114, only when minimized or closed).
/// Never suspended: a suspended page would stop the music.
#[cfg(windows)]
fn set_background(window: &tauri::WebviewWindow, _background: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19,
    };
    use windows::core::Interface;
    let result = window.with_webview(move |webview| {
        let controller = webview.controller();
        // SAFETY: COM calls on the webview's own (main) thread, inside with_webview.
        unsafe {
            // Always visible to the page (wry leaves this alone on minimize;
            // set it in case an older run left it hidden).
            let _ = controller.SetIsVisible(true);
            if let Ok(core) = controller.CoreWebView2()
                && let Ok(core) = core.cast::<ICoreWebView2_19>()
            {
                // Normal memory (older runs set it low when out of sight).
                let _ =
                    core.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
            }
        }
    });
    if let Err(e) = result {
        tracing::warn!("service window background: {e}");
    }
}

#[cfg(not(windows))]
fn set_background(_window: &tauri::WebviewWindow, _background: bool) {}

/// The first time each session: say where the music went.
fn keep_playing_note(app: &AppHandle, service: Service) {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
        crate::osd::show(
            app,
            crate::osd::Toast::new(
                "player",
                format!("{} keeps playing in the background", service.title()),
            ),
        );
    }
}

/// Hidden and not playing for this long: close it for real (frees all of it).
const HIDDEN_IDLE: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// While the window is hidden, closes it once the music has been stopped or
/// paused for `HIDDEN_IDLE`. Showing it again ends the watch.
fn watch_hidden(app: &AppHandle) {
    static WATCHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if WATCHING.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("glowtune-service-hidden".into())
        .spawn(move || {
            let mut idle = std::time::Duration::ZERO;
            let step = std::time::Duration::from_secs(30);
            loop {
                std::thread::sleep(step);
                let Some(w) = app.get_webview_window(SERVICE) else {
                    break;
                };
                if w.is_visible().unwrap_or(true) {
                    break;
                }
                idle = if web_playing(&app) {
                    std::time::Duration::ZERO
                } else {
                    idle + step
                };
                if idle >= HIDDEN_IDLE {
                    tracing::info!("closing the hidden service window: idle");
                    let _ = w.destroy();
                    break;
                }
            }
            WATCHING.store(false, std::sync::atomic::Ordering::Relaxed);
        });
}

/// Remembers when the user last clicked or typed in the service page, so a
/// song change right after it counts as "the user skipped" (see `hub`).
const MEDIA_RATE: &str = include_str!("media_rate.js");

const INPUT_TRACKER: &str = r#"(() => {
  if (window.top !== window) return;
  const mark = (e) => { if (e.isTrusted) window.__glowtuneInput = performance.now(); };
  addEventListener('pointerdown', mark, true);
  addEventListener('keydown', mark, true);
})();"#;

/// Milliseconds since the user last clicked or typed in the service page
/// (`None`: no window, or never).
pub(crate) fn since_page_input(app: &AppHandle) -> Option<f64> {
    let window = app.get_webview_window(SERVICE)?;
    let (tx, rx) = std::sync::mpsc::channel();
    run_script(
        &window,
        "window.__glowtuneInput ? performance.now() - window.__glowtuneInput : null".into(),
        tx,
    )
    .ok()?;
    rx.recv_timeout(std::time::Duration::from_millis(400))
        .ok()?
        .parse()
        .ok()
}

/// Tells the sound engine which process tree plays this window's audio, and
/// has Windows call its music "Glowtune".
#[cfg(windows)]
fn report_browser_process(app: &AppHandle, window: &tauri::WebviewWindow) {
    let app = app.clone();
    let result = window.with_webview(move |webview| {
        let mut pid = 0u32;
        // SAFETY: COM call on the webview's own thread, inside with_webview.
        let ok = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.BrowserProcessId(&mut pid))
        };
        match ok {
            Ok(()) if pid != 0 => {
                crate::media_name::follow(pid);
                if let Some(sound) = app.try_state::<crate::sound::Sound>() {
                    sound.window_opened(pid);
                }
            }
            _ => tracing::warn!("sound effects: the service window's process is unknown"),
        }
    });
    if let Err(e) = result {
        tracing::warn!("sound effects: {e}");
    }
}

#[cfg(not(windows))]
fn report_browser_process(_app: &AppHandle, _window: &tauri::WebviewWindow) {}

/// A page asked for a new window (`window.open`, `target="_blank"` links).
///
/// ```text
///  sign-in popup (Google / Apple / Facebook / the service itself)
///      └─► real popup, same profile → it can hand the login back to the page
///  any other web link ─► the default browser
/// ```
fn popup(service: Service, url: &tauri::Url) -> NewWindowResponse<tauri::Wry> {
    if url.as_str() == "about:blank" || is_sign_in(service, url) {
        return NewWindowResponse::Allow;
    }
    if matches!(url.scheme(), "http" | "https") {
        open_in_browser(url.as_str());
    }
    NewWindowResponse::Deny
}

/// Sites that sign-in popups come from.
fn is_sign_in(service: Service, url: &tauri::Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let site = |d: &str| host == d || host.ends_with(&format!(".{d}"));
    const PROVIDERS: [&str; 6] = [
        "accounts.google.com",
        "appleid.apple.com",
        "idmsa.apple.com",
        "facebook.com",
        "login.live.com",
        "login.microsoftonline.com",
    ];
    PROVIDERS.iter().any(|d| site(d))
        || match service {
            Service::Spotify => site("spotify.com"),
            Service::AppleMusic => site("apple.com"),
            Service::YoutubeMusic => site("youtube.com") || site("google.com"),
            Service::Soundcloud => site("soundcloud.com"),
        }
}

/// Opens a web link in the user's browser (at most one a second, so a page
/// can't flood it with tabs).
fn open_in_browser(url: &str) {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if let Ok(mut last) = LAST.lock() {
        if last.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(1)) {
            return;
        }
        *last = Some(std::time::Instant::now());
    }
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{HSTRING, PCWSTR, w};
        // SAFETY: shell call with strings that outlive it; `url` is http(s) only.
        unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &HSTRING::from(url),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

/// Finds `query` in `service` and starts the best match: opens the service's
/// search page, then presses play on the top result once the page is ready.
/// Logged in once, it simply plays; logged out, the service asks to sign in.
pub fn play(app: &AppHandle, service: Service, query: &str) -> tauri::Result<()> {
    if let Ok(mut p) = PENDING_PLAY.lock() {
        *p = Some((service, false, service.play_url(query)));
    }
    show_at(app, service, Some(service.play_url(query)))
}

pub fn play_link(app: &AppHandle, service: Service, url: String) -> tauri::Result<()> {
    if let Ok(mut pending) = PENDING_PLAY.lock() {
        *pending = Some((service, true, url.clone()));
    }
    show_at(app, service, Some(url))
}

fn direct_play_script(service: Service) -> String {
    let selector = match service {
        Service::Spotify => "main [data-testid=play-button]",
        Service::YoutubeMusic => "ytmusic-player-bar [aria-label=Play]",
        Service::AppleMusic => "main button[data-testid=play-button], main button.play-button",
        Service::Soundcloud => ".listenEngagement__playButton .playButton:not(.playing)",
    };
    format!(
        r#"(() => {{ let tries=0; const timer=setInterval(() => {{ const button=document.querySelector('{selector}'); if(button){{if(!/pause/i.test(button.getAttribute('aria-label')||''))button.click();clearInterval(timer);}} else if(document.querySelector('ytmusic-player-bar [aria-label=Pause]')||++tries>=40)clearInterval(timer); }},500); }})()"#
    )
}

impl Service {
    /// Search page that lists playable *songs* first.
    fn play_url(self, query: &str) -> String {
        let q = crate::search::encode(query);
        match self {
            Service::Spotify => format!("https://open.spotify.com/search/{q}/tracks"),
            Service::Soundcloud => format!("https://soundcloud.com/search/sounds?q={q}"),
            _ => self.search_url(query),
        }
    }
}

/// Page script: waits (up to 20 s) for the first result, then plays it.
/// Selectors follow each site's current markup; if a site changes, the user
/// still lands on the right search page and can click play themselves.
fn autoplay_script(service: Service) -> String {
    let body = match service {
        Service::Spotify => {
            r#"const row = document.querySelector('[data-testid="tracklist-row"]');
               if (!row) return false;
               const btn = row.querySelector('button[data-testid="play-button"], button[aria-label^="Play"]');
               if (btn) btn.click();
               else row.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
               return true;"#
        }
        Service::YoutubeMusic => {
            r#"const btn = document.querySelector(
                 'ytmusic-card-shelf-renderer ytmusic-play-button-renderer,' +
                 'ytmusic-shelf-renderer ytmusic-responsive-list-item-renderer ytmusic-play-button-renderer');
               if (!btn) return false;
               btn.click();
               return true;"#
        }
        Service::Soundcloud => {
            r#"const btn = document.querySelector('.searchList__item .sc-button-play, .searchList__item .playButton');
               if (!btn) return false;
               btn.click();
               return true;"#
        }
        Service::AppleMusic => {
            r#"const btn = document.querySelector(
                 '.top-search-lockup [data-testid="play-button"], [data-testid="play-button"], button.play-button');
               if (!btn) return false;
               btn.click();
               return true;"#
        }
    };
    format!(
        r#"(() => {{
  if (window.__glowtunePlay) return;
  window.__glowtunePlay = true;
  const started = Date.now();
  const attempt = () => {{ {body} }};
  const timer = setInterval(() => {{
    let done = false;
    try {{ done = attempt(); }} catch (e) {{}}
    if (done || Date.now() - started > 20000) {{
      clearInterval(timer);
      window.__glowtunePlay = false;
    }}
  }}, 400);
}})();"#
    )
}

/// Shuffle / repeat / like / volume as the service's own web player shows them.
/// Browsers don't pass these to Windows media controls, so for music playing in
/// a service window Glowtune reads and presses the page's own buttons.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebPlayerState {
    pub shuffle: Option<bool>,
    /// "off" | "list" | "track"
    pub repeat: Option<String>,
    pub liked: Option<bool>,
    /// 0..=1
    pub volume: Option<f64>,
}

/// `action`: "state" (just read), "shuffle", "repeat", "like", "volume" (with `value` 0..1).
/// Returns the state after the action, or `None` if no service window is open
/// or the page doesn't have that player.
pub async fn web_player(
    app: &AppHandle,
    action: &str,
    value: Option<f64>,
) -> Option<WebPlayerState> {
    let window = app.get_webview_window(SERVICE)?;
    let service = open_service(app)?;
    let action = match action {
        "state" | "shuffle" | "repeat" | "like" | "volume" => action,
        _ => return None,
    };
    let value = value
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    let js = web_player_script(service, action, value)?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    run_script(&window, js, tx).ok()?;
    let out = tauri::async_runtime::spawn_blocking(move || {
        rx.recv_timeout(std::time::Duration::from_millis(1500)).ok()
    })
    .await
    .ok()
    .flatten()?;
    serde_json::from_str::<Option<WebPlayerState>>(&out)
        .ok()
        .flatten()
}

#[cfg(windows)]
pub(crate) fn run_script(
    window: &tauri::WebviewWindow,
    js: String,
    tx: std::sync::mpsc::Sender<String>,
) -> tauri::Result<()> {
    use webview2_com::ExecuteScriptCompletedHandler;
    use windows::core::HSTRING;
    window.with_webview(move |webview| {
        // SAFETY: COM calls on the webview's own (main) thread, inside with_webview.
        let result = unsafe {
            webview.controller().CoreWebView2().and_then(|core| {
                core.ExecuteScript(
                    &HSTRING::from(js.as_str()),
                    &ExecuteScriptCompletedHandler::create(Box::new(move |error, result| {
                        // A failed script (the page navigating) sends nothing readable,
                        // not "null": callers must not take it for "the page said no".
                        let _ = tx.send(if error.is_ok() { result } else { String::new() });
                        Ok(())
                    })),
                )
            })
        };
        if let Err(e) = result {
            tracing::warn!("web player script: {e}");
        }
    })
}

#[cfg(not(windows))]
pub(crate) fn run_script(
    _window: &tauri::WebviewWindow,
    _js: String,
    _tx: std::sync::mpsc::Sender<String>,
) -> tauri::Result<()> {
    Ok(())
}

/// Page script for one service: optionally press a control, then report state.
/// Selectors follow each site's current markup and fail soft (null fields).
fn web_player_script(service: Service, action: &str, value: f64) -> Option<String> {
    let body = match service {
        Service::Spotify => {
            r##"const $ = (s) => document.querySelector(s);
  const sh = $('[data-testid="control-button-shuffle"]');
  const rp = $('[data-testid="control-button-repeat"]');
  const lk = $('[data-testid="now-playing-widget"] [data-testid="add-button"], [data-testid="now-playing-widget"] button[aria-checked]');
  const vol = $('[data-testid="volume-bar"] input[type="range"]');
  if (act === "shuffle" && sh) sh.click();
  if (act === "repeat" && rp) rp.click();
  if (act === "like" && lk) lk.click();
  if (act === "volume" && vol) setRange(vol, Number(vol.min || 0) + val * (Number(vol.max || 1) - Number(vol.min || 0)));
  const checked = (b) => (b ? b.getAttribute("aria-checked") === "true" : null);
  let repeat = null;
  if (rp) {
    const label = (rp.getAttribute("aria-label") || "").toLowerCase();
    repeat = label.includes("disable") ? "track" : checked(rp) ? "list" : "off";
  }
  const v = vol ? (Number(vol.value) - Number(vol.min || 0)) / ((Number(vol.max || 1) - Number(vol.min || 0)) || 1) : null;
  return { shuffle: checked(sh), repeat, liked: checked(lk), volume: v };"##
        }
        Service::YoutubeMusic => {
            r##"const bar = document.querySelector("ytmusic-player-bar");
  if (!bar) return null;
  const sh = bar.querySelector(".shuffle");
  const rp = bar.querySelector(".repeat");
  const lk = bar.querySelector("ytmusic-like-button-renderer #button-shape-like button, ytmusic-like-button-renderer .like");
  const video = document.querySelector("video");
  if (act === "shuffle" && sh) sh.click();
  if (act === "repeat" && rp) rp.click();
  if (act === "like" && lk) lk.click();
  if (act === "volume" && video) { video.volume = val; const s = bar.querySelector("#volume-slider"); if (s) s.value = Math.round(val * 100); }
  const label = rp ? (rp.getAttribute("title") || rp.getAttribute("aria-label") || "").toLowerCase() : "";
  const repeat = rp ? (label.includes("one") ? "track" : label.includes("all") ? "list" : "off") : null;
  const liked = lk ? (lk.getAttribute("aria-pressed") === "true") : null;
  return { shuffle: sh ? false : null, repeat, liked, volume: video ? video.volume : null };"##
        }
        Service::Soundcloud => {
            r##"const $ = (s) => document.querySelector(s);
  const sh = $(".playControls .shuffleControl");
  const rp = $(".playControls .repeatControl");
  const lk = $(".playControls .playbackSoundBadge .sc-button-like");
  if (act === "shuffle" && sh) sh.click();
  if (act === "repeat" && rp) rp.click();
  if (act === "like" && lk) lk.click();
  // The audio element isn't in the page: drive SoundCloud's own (vertical)
  // volume slider with a click at the right height, so its UI stays in step.
  const vs = $(".playControls .volume__sliderWrapper");
  const bg = $(".playControls .volume__sliderBackground");
  if (act === "volume" && vs && bg) {
    const r = bg.getBoundingClientRect();
    const press = (y) => {
      const o = { bubbles: true, cancelable: true, view: window, button: 0, buttons: 1,
        clientX: r.left + r.width / 2, clientY: y };
      vs.dispatchEvent(new MouseEvent("mousedown", o));
      document.dispatchEvent(new MouseEvent("mousemove", o));
      document.dispatchEvent(new MouseEvent("mouseup", o));
    };
    if (r.height > 0) {
      // The ends are pressed past the bar so they land exactly on 0 and 1.
      let y = val <= 0.01 ? r.bottom + 20 : val >= 0.99 ? r.top - 20 : r.bottom - val * r.height;
      press(y);
      // The handle's size shifts the scale a little: correct once from the result.
      const got = parseFloat(vs.getAttribute("aria-valuenow"));
      if (val > 0.01 && val < 0.99 && Number.isFinite(got) && Math.abs(got - val) > 0.01) {
        press(y + (got - val) * r.height);
      }
    }
  }
  const repeat = rp ? (rp.classList.contains("m-one") ? "track" : rp.classList.contains("m-all") ? "list" : "off") : null;
  const level = vs ? parseFloat(vs.getAttribute("aria-valuenow")) : NaN;
  return {
    shuffle: sh ? sh.classList.contains("m-shuffling") : null,
    repeat,
    liked: lk ? lk.classList.contains("sc-button-selected") : null,
    volume: Number.isFinite(level) ? Math.min(1, Math.max(0, level)) : null,
  };"##
        }
        Service::AppleMusic => return None,
    };
    Some(format!(
        r#"(() => {{
  const act = "{action}";
  const val = {value};
  const setRange = (el, v) => {{
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
    set.call(el, String(v));
    el.dispatchEvent(new Event("input", {{ bubbles: true }}));
    el.dispatchEvent(new Event("change", {{ bubbles: true }}));
  }};
  try {{
    {body}
  }} catch (e) {{
    return null;
  }}
}})()"#
    ))
}

/// Play/pause, next and previous pressed on the service page's own buttons.
/// Windows media controls don't reliably reach a web player inside a WebView,
/// so for music playing in a service window this is the dependable path.
/// Returns true if the page had the button.
/// The song the service window's player shows (playing or paused), from the
/// page's media info or its player bar. None if it can't be read.
pub async fn page_title(app: &AppHandle) -> Option<String> {
    let window = app.get_webview_window(SERVICE)?;
    let js = r#"(() => {
  const m = navigator.mediaSession?.metadata?.title;
  if (m) return m;
  const el = document.querySelector('[data-testid^="now-playing-widget"] [data-testid="context-item-link"], [data-testid^="now-playing-widget"] [data-testid="context-item-info-title"], ytmusic-player-bar .title, .playbackSoundBadge__titleLink');
  return (el?.getAttribute('title') || el?.textContent || '').trim();
})()"#;
    let (tx, rx) = std::sync::mpsc::channel();
    run_script(&window, js.into(), tx).ok()?;
    let out = tauri::async_runtime::spawn_blocking(move || {
        rx.recv_timeout(std::time::Duration::from_millis(1500)).ok()
    })
    .await
    .ok()
    .flatten()?;
    serde_json::from_str::<String>(&out)
        .ok()
        .filter(|t| !t.is_empty())
}

pub async fn web_transport(app: &AppHandle, action: &str) -> bool {
    let (Some(window), Some(service)) = (app.get_webview_window(SERVICE), open_service(app)) else {
        return false;
    };
    let selector = match (service, action) {
        (Service::Spotify, "playPause") => r#"[data-testid="control-button-playpause"]"#,
        (Service::Spotify, "next") => r#"[data-testid="control-button-skip-forward"]"#,
        (Service::Spotify, "previous") => r#"[data-testid="control-button-skip-back"]"#,
        (Service::YoutubeMusic, "playPause") => "ytmusic-player-bar #play-pause-button",
        (Service::YoutubeMusic, "next") => "ytmusic-player-bar .next-button",
        (Service::YoutubeMusic, "previous") => "ytmusic-player-bar .previous-button",
        (Service::Soundcloud, "playPause") => ".playControls__play",
        (Service::Soundcloud, "next") => ".playControls__next",
        (Service::Soundcloud, "previous") => ".playControls__prev",
        _ => return false,
    };
    let js = format!(
        "(() => {{ const b = document.querySelector({}); if (!b) return false; b.click(); return true; }})()",
        serde_json::to_string(selector).unwrap_or_default()
    );
    let (tx, rx) = std::sync::mpsc::channel();
    if run_script(&window, js, tx).is_err() {
        return false;
    }
    tauri::async_runtime::spawn_blocking(move || {
        rx.recv_timeout(std::time::Duration::from_millis(1500)).ok()
    })
    .await
    .ok()
    .flatten()
    .is_some_and(|r| r == "true")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign_in(service: Service, url: &str) -> bool {
        is_sign_in(service, &url.parse().unwrap())
    }

    #[test]
    fn sign_in_popups_stay_in_app() {
        assert!(sign_in(
            Service::Soundcloud,
            "https://accounts.google.com/o/oauth2/auth?x=1"
        ));
        assert!(sign_in(
            Service::Soundcloud,
            "https://www.facebook.com/v12.0/dialog/oauth"
        ));
        assert!(sign_in(
            Service::Soundcloud,
            "https://appleid.apple.com/auth/authorize"
        ));
        assert!(sign_in(
            Service::Soundcloud,
            "https://secure.soundcloud.com/connect"
        ));
        assert!(sign_in(
            Service::Spotify,
            "https://accounts.spotify.com/login"
        ));
    }

    #[test]
    fn other_links_go_to_the_browser() {
        assert!(!sign_in(
            Service::Soundcloud,
            "https://apps.apple.com/app/soundcloud"
        ));
        assert!(!sign_in(
            Service::Soundcloud,
            "https://play.google.com/store/apps"
        ));
        assert!(!sign_in(Service::Spotify, "https://notspotify.com/login"));
        assert!(!sign_in(
            Service::Spotify,
            "https://example.com/?accounts.google.com"
        ));
    }
}
