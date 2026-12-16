//! Global hotkeys: control the music from any app, even in a game.
//!
//! ```text
//!  Ctrl+Alt+Space  play / pause       Ctrl+Alt+L  desktop lyrics on/off
//!  Ctrl+Alt+→ / ←  next / previous    Ctrl+Alt+P  mini player
//!  Ctrl+Alt+↑ / ↓  volume up / down   Ctrl+Alt+D  desktop scene on/off
//!  Ctrl+Alt+1..9   your presets       Ctrl+Alt+N  next preset
//!  Ctrl+Alt+S      sleep timer (15 → 30 → 45 → 60 min → end of song → off)
//!  Ctrl+Alt+C      lyric card of the line being sung (Pictures\Glowtune)
//!  Ctrl+Alt+O      Settings ("options"; again closes it)
//!  Ctrl+Alt+G      game mode on / off
//!  Ctrl+Alt+I      the notch: on, then hide / show it
//!  Ctrl+Alt+W      desktop scene: as your wallpaper ↔ behind your windows
//!  Ctrl+Alt+E      move (edit) the wallpaper scene's lyrics and clock (again = done)
//!  Ctrl+Alt+, / .  lyrics later / earlier (0.25 s; hold to repeat)
//!  Ctrl+Alt+T      lyrics timing back to 0 s ("sync")
//! ```
//! Ctrl+Alt on purpose: Ctrl+arrows alone move the cursor word by word in
//! every text box, so a global Ctrl+→ would break typing everywhere.
//! On many keyboards (German, French, Polish...) Ctrl+Alt is also AltGr,
//! which types characters like @ { [ ł: a key that types something with
//! Ctrl+Alt on the current layout is left alone, so typing keeps working.
//!
//! One thread owns the keys (Windows ties a hotkey to the thread that made
//! it): it registers them, waits in `GetMessage` (no CPU while idle) and turns
//! a press into an action. Settings switch them on/off by posting it a message.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::osd::{self, Toast};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    PlayPause,
    Next,
    Previous,
    VolumeUp,
    VolumeDown,
    Lyrics,
    Player,
    Scene,
    SceneLayer,
    SceneArrange,
    Sleep,
    Card,
    Settings,
    GameMode,
    Notch,
    LyricsLater,
    LyricsEarlier,
    LyricsSync,
    NextPreset,
    Preset(usize),
}

struct Key {
    /// Stable name for settings ("playPause", "preset1"...).
    id: &'static str,
    vk: u32,
    name: &'static str,
    /// Holding the key repeats it (volume).
    repeat: bool,
    action: Action,
    label: &'static str,
}

const VK_SPACE: u32 = 0x20;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;
const VK_OEM_COMMA: u32 = 0xBC;
const VK_OEM_PERIOD: u32 = 0xBE;

const fn key(
    id: &'static str,
    vk: u32,
    name: &'static str,
    action: Action,
    label: &'static str,
) -> Key {
    Key {
        id,
        vk,
        name,
        repeat: false,
        action,
        label,
    }
}

const KEYS: [Key; 28] = [
    key(
        "playPause",
        VK_SPACE,
        "Space",
        Action::PlayPause,
        "Play / pause",
    ),
    key("next", VK_RIGHT, "→", Action::Next, "Next song"),
    key("previous", VK_LEFT, "←", Action::Previous, "Previous song"),
    Key {
        repeat: true,
        ..key("volumeUp", VK_UP, "↑", Action::VolumeUp, "Volume up")
    },
    Key {
        repeat: true,
        ..key(
            "volumeDown",
            VK_DOWN,
            "↓",
            Action::VolumeDown,
            "Volume down",
        )
    },
    key(
        "lyrics",
        b'L' as u32,
        "L",
        Action::Lyrics,
        "Desktop lyrics on / off",
    ),
    key(
        "player",
        b'P' as u32,
        "P",
        Action::Player,
        "Show / hide the mini player",
    ),
    key(
        "scene",
        b'D' as u32,
        "D",
        Action::Scene,
        "Desktop scene on / off",
    ),
    key(
        "sceneLayer",
        b'W' as u32,
        "W",
        Action::SceneLayer,
        "Desktop scene: as your wallpaper / behind your windows",
    ),
    key(
        "sceneArrange",
        b'E' as u32,
        "E",
        Action::SceneArrange,
        "Edit the wallpaper: move and style its lyrics and clock",
    ),
    key("sleep", b'S' as u32, "S", Action::Sleep, "Sleep timer"),
    key(
        "card",
        b'C' as u32,
        "C",
        Action::Card,
        "Lyric card of this line",
    ),
    key(
        "settings",
        b'O' as u32,
        "O",
        Action::Settings,
        "Open / close Settings",
    ),
    key(
        "gameMode",
        b'G' as u32,
        "G",
        Action::GameMode,
        "Game mode on / off",
    ),
    key(
        "notch",
        b'I' as u32,
        "I",
        Action::Notch,
        "Notch on / hide / show",
    ),
    Key {
        repeat: true,
        ..key(
            "lyricsLater",
            VK_OEM_COMMA,
            ",",
            Action::LyricsLater,
            "Lyrics later",
        )
    },
    Key {
        repeat: true,
        ..key(
            "lyricsEarlier",
            VK_OEM_PERIOD,
            ".",
            Action::LyricsEarlier,
            "Lyrics earlier",
        )
    },
    key(
        "lyricsSync",
        b'T' as u32,
        "T",
        Action::LyricsSync,
        "Sync lyrics (timing back to 0 s)",
    ),
    key(
        "nextPreset",
        b'N' as u32,
        "N",
        Action::NextPreset,
        "Next preset",
    ),
    key("preset1", b'1' as u32, "1", Action::Preset(0), "Preset 1"),
    key("preset2", b'2' as u32, "2", Action::Preset(1), "Preset 2"),
    key("preset3", b'3' as u32, "3", Action::Preset(2), "Preset 3"),
    key("preset4", b'4' as u32, "4", Action::Preset(3), "Preset 4"),
    key("preset5", b'5' as u32, "5", Action::Preset(4), "Preset 5"),
    key("preset6", b'6' as u32, "6", Action::Preset(5), "Preset 6"),
    key("preset7", b'7' as u32, "7", Action::Preset(6), "Preset 7"),
    key("preset8", b'8' as u32, "8", Action::Preset(7), "Preset 8"),
    key("preset9", b'9' as u32, "9", Action::Preset(8), "Preset 9"),
];

/// Volume step per press (5 %).
const VOLUME_STEP: f32 = 0.05;
/// Lyrics timing step per press (Settings' buttons move 0.5 s; the number
/// box is for anything finer).
const LYRICS_STEP_MS: i64 = 250;
/// Posted to the hotkey thread. wParam: 0 = keys off, 1 = keys on (and
/// pick up changed custom keys), 2 = hold (Settings is recording a key),
/// 3 = hold over, 4 = the hold's safety timeout (lParam = which hold).
const WM_SET: u32 = 0x8000 + 1; // WM_APP + 1
/// Hotkey ids: the built-in key `i` is `i + 1`, its custom key `EXTRA_ID + i`.
const EXTRA_ID: usize = 1001;
/// A forgotten recording (window closed mid-way) can't leave the keys off.
const HOLD_LIMIT: std::time::Duration = std::time::Duration::from_secs(30);

/// A key the user picked as a second key for an action ("Ctrl+Shift+K").
/// The built-in Ctrl+Alt key always stays; this one works as well.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KeyCombo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Windows virtual-key code (the browser's `keyCode`).
    pub vk: u32,
}

/// The user's custom keys, by action id ("playPause" → Ctrl+Shift+K).
pub type Extras = BTreeMap<String, KeyCombo>;

impl KeyCombo {
    fn builtin(k: &Key) -> Self {
        Self {
            ctrl: true,
            alt: true,
            shift: false,
            vk: k.vk,
        }
    }

    fn mods(&self) -> usize {
        self.ctrl as usize + self.alt as usize + self.shift as usize
    }

    /// The key caps to show: ["Ctrl", "Shift", "K"].
    pub fn parts(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (on, name) in [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
        ] {
            if on {
                out.push(name.to_string());
            }
        }
        out.push(key_name(self.vk).unwrap_or_else(|| format!("Key {}", self.vk)));
        out
    }

    fn text(&self) -> String {
        self.parts().join("+")
    }

    /// Can this be a global key at all? Keeps typing, copy/paste and
    /// Windows' own keys working everywhere.
    pub fn check(&self) -> Result<(), String> {
        let vk = self.vk;
        if key_name(vk).is_none() {
            return Err("That key can't be a hotkey. Try a letter, number or F-key.".into());
        }
        let f13_up = (0x7C..=0x87).contains(&vk);
        let f_key = (0x70..=0x7B).contains(&vk);
        if f13_up {
            return Ok(());
        }
        if f_key {
            if self.mods() == 0 {
                return Err("Add Ctrl, Alt or Shift: F1–F12 alone are used by most apps.".into());
            }
            if self.alt && !self.ctrl && !self.shift && vk == 0x73 {
                return Err("Alt+F4 closes windows; pick another key.".into());
            }
            return Ok(());
        }
        if self.mods() < 2 {
            return Err(
                "Hold two of Ctrl, Alt and Shift with the key, so typing and copy/paste keep working."
                    .into(),
            );
        }
        if self.ctrl && self.alt && vk == 0x2E {
            return Err("Ctrl+Alt+Delete belongs to Windows.".into());
        }
        Ok(())
    }
}

/// The name on the key cap, or None when the key can't be a hotkey.
fn key_name(vk: u32) -> Option<String> {
    let named = match vk {
        0x20 => "Space",
        0x21 => "Page Up",
        0x22 => "Page Down",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "←",
        0x26 => "↑",
        0x27 => "→",
        0x28 => "↓",
        0x2D => "Insert",
        0x2E => "Delete",
        0x6A => "Num *",
        0x6B => "Num +",
        0x6D => "Num −",
        0x6E => "Num .",
        0x6F => "Num /",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.into());
    }
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).map(|c| c.to_string()),
        0x60..=0x69 => Some(format!("Num {}", vk - 0x60)),
        0x70..=0x87 => Some(format!("F{}", vk - 0x6F)),
        0xBA..=0xC0 | 0xDB..=0xDE | 0xE2 => Some(oem_char(vk)),
        _ => None,
    }
}

/// Punctuation keys differ per keyboard layout: ask Windows what this one
/// types, with the US keyboard as the fallback.
fn oem_char(vk: u32) -> String {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_CHAR, MapVirtualKeyW};
        // SAFETY: a read-only keyboard-layout query.
        let c = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR) } & 0xFFFF;
        if let Some(c) = char::from_u32(c).filter(|c| !c.is_control() && *c != ' ') {
            return c.to_uppercase().to_string();
        }
    }
    match vk {
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC | 0xE2 => "\\",
        0xDD => "]",
        _ => "'",
    }
    .into()
}

/// Why `combo` can't be `action`'s custom key: it's a built-in key or
/// another action's custom key.
fn clash(extras: &Extras, action: &str, combo: &KeyCombo) -> Option<String> {
    if let Some(k) = KEYS.iter().find(|k| KeyCombo::builtin(k) == *combo) {
        return Some(if k.id == action {
            format!("{} is already this one's key.", combo.text())
        } else {
            format!("{} is already “{}”.", combo.text(), k.label)
        });
    }
    let (id, _) = extras.iter().find(|(id, c)| *c == combo && *id != action)?;
    let label = KEYS
        .iter()
        .find(|k| k.id == id)
        .map_or("another action", |k| k.label);
    Some(format!(
        "{} is already your key for “{label}”.",
        combo.text()
    ))
}

/// Drops custom keys a hand-edited or old settings file got wrong: unknown
/// actions, keys that can't be hotkeys, and clashes (the first one stays).
pub fn sanitize_extras(extras: &mut Extras) {
    let mut kept = Extras::new();
    for (id, combo) in std::mem::take(extras) {
        if KEYS.iter().any(|k| k.id == id)
            && combo.check().is_ok()
            && clash(&kept, &id, &combo).is_none()
        {
            kept.insert(id, combo);
        }
    }
    *extras = kept;
}

#[derive(Default)]
pub struct Hotkeys {
    thread: AtomicU32,
    /// Why a key isn't working, by (action id, custom key?): another app
    /// has it, or the keyboard types with it (AltGr).
    notes: Mutex<HashMap<(&'static str, bool), &'static str>>,
    /// The custom keys the settings ask for (the thread registers them).
    wanted: Mutex<Extras>,
    /// The preset the last Ctrl+Alt+number / P brought back.
    last_preset: AtomicUsize,
}

const TAKEN: &str = "Used by another app";
const TYPES: &str = "Your keyboard types with this";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyView {
    id: &'static str,
    keys: Vec<String>,
    label: &'static str,
    /// False when the key isn't active.
    ok: bool,
    /// Why not: another app has it, or the keyboard types with it.
    note: Option<&'static str>,
    /// The user's own second key, if any.
    extra: Option<Vec<String>>,
    extra_note: Option<&'static str>,
}

#[tauri::command]
pub fn hotkey_list(app: AppHandle, hotkeys: tauri::State<'_, Hotkeys>) -> Vec<HotkeyView> {
    let notes = hotkeys.notes.lock().map(|n| n.clone()).unwrap_or_default();
    let extras = crate::current_settings(&app).hotkey_extras;
    KEYS.iter()
        .map(|k| {
            let note = notes.get(&(k.id, false)).copied();
            HotkeyView {
                id: k.id,
                keys: vec!["Ctrl".into(), "Alt".into(), k.name.into()],
                label: k.label,
                ok: note.is_none(),
                note,
                extra: extras.get(k.id).map(KeyCombo::parts),
                extra_note: notes.get(&(k.id, true)).copied(),
            }
        })
        .collect()
}

/// Settings: sets (or with None, removes) `action`'s own second key.
/// The answer says why a key can't be used.
#[tauri::command]
pub fn hotkey_set(app: AppHandle, action: String, combo: Option<KeyCombo>) -> Result<(), String> {
    if !KEYS.iter().any(|k| k.id == action) {
        return Err("Unknown action".into());
    }
    if let Some(combo) = &combo {
        combo.check()?;
        if let Some(why) = clash(&crate::current_settings(&app).hotkey_extras, &action, combo) {
            return Err(why);
        }
        #[cfg(windows)]
        if combo.ctrl && combo.alt && !combo.shift && win::types_with_altgr(combo.vk) {
            return Err(format!("{}: {}.", combo.text(), TYPES.to_lowercase()));
        }
    }
    // Saving applies the settings, which hands the keys to the hotkey thread.
    crate::update_settings(&app, |s| match combo {
        Some(c) => {
            s.hotkey_extras.insert(action, c);
        }
        None => {
            s.hotkey_extras.remove(&action);
        }
    });
    Ok(())
}

/// Settings is recording a new key: every hotkey is off meanwhile, so the
/// keys pressed reach the window (and nothing plays or pauses).
#[tauri::command]
pub fn hotkey_hold(app: AppHandle, on: bool) {
    #[cfg(windows)]
    if let Some(h) = app.try_state::<Hotkeys>() {
        let thread = h.thread.load(Ordering::SeqCst);
        if thread != 0 {
            win::post(thread, if on { 2 } else { 3 }, 0);
        }
    }
    #[cfg(not(windows))]
    let _ = (app, on);
}

/// Starts the hotkey thread (keys on when `on`).
pub fn start(app: &AppHandle, on: bool, extras: &Extras) {
    app.manage(Hotkeys {
        wanted: Mutex::new(extras.clone()),
        ..Default::default()
    });
    #[cfg(windows)]
    {
        let app = app.clone();
        let _ = std::thread::Builder::new()
            .name("glowtune-hotkeys".into())
            .spawn(move || win::run(app, on));
    }
    #[cfg(not(windows))]
    let _ = on;
}

/// Turns the keys on or off (from settings); also picks up changed custom keys.
pub fn set_enabled(app: &AppHandle, on: bool, extras: &Extras) {
    if let Some(h) = app.try_state::<Hotkeys>()
        && let Ok(mut w) = h.wanted.lock()
    {
        w.clone_from(extras);
    }
    #[cfg(windows)]
    if let Some(h) = app.try_state::<Hotkeys>() {
        let thread = h.thread.load(Ordering::SeqCst);
        if thread != 0 {
            win::post(thread, on as usize, 0);
        }
    }
    #[cfg(not(windows))]
    let _ = on;
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayout, HOT_KEY_MODIFIERS, MAPVK_VK_TO_VSC, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
        MOD_SHIFT, MapVirtualKeyExW, RegisterHotKey, ToUnicodeEx, UnregisterHotKey,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, MSG, PM_NOREMOVE, PeekMessageW,
        PostThreadMessageW, WM_HOTKEY, WM_USER,
    };

    /// True when Ctrl+Alt+`vk` types a character on the keyboard layout in
    /// use (AltGr layouts): such a key must stay free for typing.
    pub fn types_with_altgr(vk: u32) -> bool {
        // SAFETY: read-only keyboard queries; the buffers outlive the calls.
        unsafe {
            let fg = GetForegroundWindow();
            let thread = if fg.0.is_null() {
                0
            } else {
                GetWindowThreadProcessId(fg, None)
            };
            let layout = GetKeyboardLayout(thread);
            let mut keys = [0u8; 256];
            keys[0x11] = 0x80; // VK_CONTROL
            keys[0x12] = 0x80; // VK_MENU (Alt)
            keys[0xA2] = 0x80; // VK_LCONTROL
            keys[0xA5] = 0x80; // VK_RMENU (AltGr)
            let scan = MapVirtualKeyExW(vk, MAPVK_VK_TO_VSC, Some(layout));
            let mut out = [0u16; 8];
            // Flag 4: don't change the keyboard's dead-key state.
            let n = ToUnicodeEx(vk, scan, &keys, &mut out, 4, Some(layout));
            // Control characters (Ctrl+letter) and a plain space aren't typing.
            n != 0 && out[..n.unsigned_abs() as usize].iter().any(|c| *c > 0x20)
        }
    }

    pub fn post(thread: u32, what: usize, arg: isize) {
        // SAFETY: posting a plain message to our own thread.
        unsafe {
            let _ = PostThreadMessageW(thread, WM_SET, WPARAM(what), LPARAM(arg));
        }
    }

    /// Registers the built-in keys and the user's own; notes the ones that
    /// can't be had.
    fn register(state: &Hotkeys, extras: &Extras) {
        let mut notes = HashMap::new();
        for (i, k) in KEYS.iter().enumerate() {
            let mut keys = vec![(KeyCombo::builtin(k), i + 1, false)];
            if let Some(c) = extras.get(k.id) {
                keys.push((*c, EXTRA_ID + i, true));
            }
            for (combo, id, extra) in keys {
                if combo.ctrl && combo.alt && !combo.shift && types_with_altgr(combo.vk) {
                    notes.insert((k.id, extra), TYPES);
                    continue;
                }
                let mut mods = if k.repeat {
                    HOT_KEY_MODIFIERS(0)
                } else {
                    MOD_NOREPEAT
                };
                if combo.ctrl {
                    mods |= MOD_CONTROL;
                }
                if combo.alt {
                    mods |= MOD_ALT;
                }
                if combo.shift {
                    mods |= MOD_SHIFT;
                }
                // SAFETY: thread-owned hotkey, no window.
                if unsafe { RegisterHotKey(None, id as i32, mods, combo.vk) }.is_err() {
                    notes.insert((k.id, extra), TAKEN);
                }
            }
        }
        if !notes.is_empty() {
            let list: Vec<_> = notes
                .iter()
                .map(|((id, extra), why)| (id, extra, why))
                .collect();
            tracing::info!("hotkeys not available: {list:?}");
        }
        if let Ok(mut n) = state.notes.lock() {
            *n = notes;
        }
    }

    fn unregister(state: &Hotkeys) {
        for i in 0..KEYS.len() {
            // SAFETY: undoes our own registrations (unknown ids just fail).
            unsafe {
                let _ = UnregisterHotKey(None, (i + 1) as i32);
                let _ = UnregisterHotKey(None, (EXTRA_ID + i) as i32);
            }
        }
        if let Ok(mut n) = state.notes.lock() {
            n.clear();
        }
    }

    pub fn run(app: AppHandle, on: bool) {
        let state = app.state::<Hotkeys>();
        let mut msg = MSG::default();
        // SAFETY: creates this thread's message queue before anyone posts to it.
        let thread = unsafe {
            let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
            GetCurrentThreadId()
        };
        state.thread.store(thread, Ordering::SeqCst);
        let mut enabled = on;
        let mut held = false;
        let mut hold_count = 0isize;
        // The custom keys registered now; None = no keys registered.
        let mut active: Option<Extras> = None;
        let sync = |enabled: bool, held: bool, active: &mut Option<Extras>| {
            if enabled && !held {
                let extras = state.wanted.lock().map(|w| w.clone()).unwrap_or_default();
                if active.as_ref() != Some(&extras) {
                    if active.is_some() {
                        unregister(&state);
                    }
                    register(&state, &extras);
                    *active = Some(extras);
                }
            } else if active.take().is_some() {
                unregister(&state);
            }
        };
        sync(enabled, held, &mut active);
        // SAFETY: standard message loop on this thread.
        while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
            match msg.message {
                WM_HOTKEY => {
                    let id = msg.wParam.0;
                    let i = if id >= EXTRA_ID {
                        Some(id - EXTRA_ID)
                    } else {
                        id.checked_sub(1)
                    };
                    if let Some(k) = i.and_then(|i| KEYS.get(i)) {
                        run_action(&app, k.action);
                    }
                }
                WM_SET => {
                    match msg.wParam.0 {
                        0 => enabled = false,
                        1 => enabled = true,
                        2 => {
                            held = true;
                            hold_count += 1;
                            let which = hold_count;
                            let _ = std::thread::Builder::new()
                                .name("glowtune-hotkey-hold".into())
                                .spawn(move || {
                                    std::thread::sleep(HOLD_LIMIT);
                                    post(thread, 4, which);
                                });
                        }
                        3 => held = false,
                        4 if msg.lParam.0 == hold_count => held = false,
                        _ => {}
                    }
                    sync(enabled, held, &mut active);
                }
                _ => {}
            }
        }
    }
}

fn is_playing(app: &AppHandle) -> (bool, String) {
    app.state::<std::sync::Arc<crate::hub::Shared>>()
        .snapshot
        .lock()
        .map(|s| {
            (
                s.playback.status == "playing",
                s.track
                    .as_ref()
                    .map(|t| t.title.clone())
                    .unwrap_or_default(),
            )
        })
        .unwrap_or_default()
}

fn run_action(app: &AppHandle, action: Action) {
    tracing::debug!("hotkey: {action:?}");
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        match action {
            Action::PlayPause => {
                let (playing, title) = is_playing(&app);
                crate::transport(app.clone(), "playPause");
                let toast = if playing {
                    Toast::new("pause", "Paused")
                } else if title.is_empty() {
                    Toast::new("play", "Play")
                } else {
                    Toast::new("play", title)
                };
                osd::show(&app, toast);
            }
            Action::Next => {
                crate::transport(app.clone(), "next");
                osd::show(&app, Toast::new("next", "Next song"));
            }
            Action::Previous => {
                crate::transport(app.clone(), "previous");
                osd::show(&app, Toast::new("previous", "Previous song"));
            }
            Action::VolumeUp | Action::VolumeDown => {
                let delta = if action == Action::VolumeUp {
                    VOLUME_STEP
                } else {
                    -VOLUME_STEP
                };
                match step_volume(&app, delta).await {
                    Some(level) => osd::show(
                        &app,
                        Toast {
                            level: Some(level),
                            ..Toast::new("volume", format!("Volume {}%", (level * 100.0).round()))
                        },
                    ),
                    None => osd::show(
                        &app,
                        Toast::new("volume", "This app's volume can't be changed"),
                    ),
                }
            }
            Action::Lyrics => {
                let on = !crate::current_settings(&app).lyrics_on_desktop;
                crate::update_settings(&app, |s| s.lyrics_on_desktop = on);
                let text = if on {
                    "Desktop lyrics on"
                } else {
                    "Desktop lyrics off"
                };
                osd::show(&app, Toast::new("lyrics", text));
            }
            Action::Player => {
                let shown = crate::toggle_player(&app);
                let text = if shown {
                    "Mini player"
                } else {
                    "Mini player hidden"
                };
                osd::show(&app, Toast::new("player", text));
            }
            Action::Scene => {
                let on = !crate::current_settings(&app).stage_enabled;
                crate::update_settings(&app, |s| s.stage_enabled = on);
                let text = if on {
                    "Desktop scene on"
                } else {
                    "Desktop scene off"
                };
                osd::show(&app, Toast::new("scene", text));
            }
            // Switches where the scene sits (and turns it on if it was off).
            Action::SceneLayer => {
                let wallpaper = crate::current_settings(&app).stage_layer != "wallpaper";
                crate::update_settings(&app, |s| {
                    s.stage_enabled = true;
                    s.stage_layer = if wallpaper { "wallpaper" } else { "window" }.to_string();
                });
                let text = if wallpaper {
                    "Desktop scene: as your wallpaper"
                } else {
                    "Desktop scene: behind your windows"
                };
                osd::show(&app, Toast::new("scene", text));
            }
            // Again while moving = Done.
            Action::SceneArrange => {
                let s = crate::current_settings(&app);
                if crate::stage::is_arranging() {
                    let label = crate::stage::arranging_label()
                        .unwrap_or_else(|| crate::stage::STAGE.to_string());
                    let _ = tauri::Emitter::emit_to(&app, label, "stage-arrange", false);
                } else if s.stage_enabled && s.stage_layer == "wallpaper" {
                    if let Err(e) = crate::stage::arrange(&app, None) {
                        tracing::warn!("desktop scene: {e}");
                    }
                } else {
                    osd::show(
                        &app,
                        Toast::new(
                            "scene",
                            "Moving works when the scene is your wallpaper (Ctrl+Alt+W)",
                        ),
                    );
                }
            }
            Action::Sleep => {
                let next = app
                    .try_state::<crate::sleep::SleepTimer>()
                    .and_then(|t| t.next_step());
                let view = crate::sleep::set(&app, next);
                osd::show(&app, Toast::new("sleep", crate::sleep::describe(&view)));
            }
            Action::Card => crate::card::request(&app),
            // No toast: the Settings window itself is the answer.
            Action::Settings => {
                crate::toggle_settings(&app);
            }
            // The note comes from game mode itself, once it has switched.
            Action::GameMode => crate::game_mode::toggle(&app),
            Action::Notch => crate::notch::toggle(&app),
            Action::LyricsLater | Action::LyricsEarlier => {
                let delta = if action == Action::LyricsEarlier {
                    LYRICS_STEP_MS
                } else {
                    -LYRICS_STEP_MS
                };
                osd::show(&app, Toast::new("timing", nudge_lyrics(&app, delta)));
            }
            Action::LyricsSync => osd::show(&app, Toast::new("timing", sync_lyrics(&app))),
            Action::NextPreset => {
                let count = crate::current_settings(&app).scene_presets.len();
                if count == 0 {
                    osd::show(&app, no_presets());
                    return;
                }
                let state = app.state::<Hotkeys>();
                let i = (state.last_preset.load(Ordering::SeqCst) + 1) % count;
                apply_preset(&app, i);
            }
            Action::Preset(i) => apply_preset(&app, i),
        }
    });
}

/// The lyrics service, when there are synced lyrics to move.
fn synced_lyrics(
    app: &AppHandle,
) -> Result<std::sync::Arc<crate::lyrics_service::LyricsService>, &'static str> {
    let lyrics = app
        .try_state::<std::sync::Arc<crate::lyrics_service::LyricsService>>()
        .ok_or("Lyrics aren't ready")?
        .inner()
        .clone();
    if lyrics.view().status != "synced" {
        return Err("No synced lyrics for this song");
    }
    Ok(lyrics)
}

/// The scene menu's timing buttons ("later", "earlier", "sync"): the same
/// as the hotkeys, answered with the same sentence the toast shows.
#[tauri::command]
pub fn lyrics_timing(app: AppHandle, action: String) -> String {
    match action.as_str() {
        "later" => nudge_lyrics(&app, -LYRICS_STEP_MS),
        "earlier" => nudge_lyrics(&app, LYRICS_STEP_MS),
        _ => sync_lyrics(&app),
    }
}

/// Ctrl+Alt+, / . : the toast's text.
fn nudge_lyrics(app: &AppHandle, delta_ms: i64) -> String {
    let lyrics = match synced_lyrics(app) {
        Ok(l) => l,
        Err(e) => return e.into(),
    };
    match lyrics.nudge(app, delta_ms) {
        Ok(offset) => format!(
            "Lyrics {} · {}",
            if delta_ms > 0 { "earlier" } else { "later" },
            timing(offset)
        ),
        Err(e) => e,
    }
}

/// Ctrl+Alt+T: the toast's text.
fn sync_lyrics(app: &AppHandle) -> String {
    let lyrics = match synced_lyrics(app) {
        Ok(l) => l,
        Err(e) => return e.into(),
    };
    match lyrics.set_offset(app, 0) {
        Ok(_) => "Lyrics synced · 0 s".into(),
        Err(e) => e,
    }
}

/// The timing in use, as Settings shows it: "in sync", "+0.75 s".
fn timing(offset_ms: i64) -> String {
    if offset_ms == 0 {
        return "in sync".into();
    }
    let s = format!("{:.2}", offset_ms.abs() as f64 / 1000.0);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    format!("{}{s} s", if offset_ms > 0 { "+" } else { "−" })
}

fn no_presets() -> Toast {
    Toast::new("preset", "Save a preset in the scene menu first")
}

fn apply_preset(app: &AppHandle, i: usize) {
    let list = crate::current_settings(app).scene_presets;
    let Some(p) = list.get(i) else {
        let toast = if list.is_empty() {
            no_presets()
        } else {
            Toast::new("preset", format!("No preset {} yet", i + 1))
        };
        osd::show(app, toast);
        return;
    };
    let name = p.name.clone();
    match crate::presets::apply(app, i) {
        Ok(()) => {
            app.state::<Hotkeys>()
                .last_preset
                .store(i, Ordering::SeqCst);
            osd::show(app, Toast::new("preset", name));
        }
        Err(e) => osd::show(app, Toast::new("preset", e)),
    }
}

/// Moves the playing app's volume by `delta`; returns the new level.
async fn step_volume(app: &AppHandle, delta: f32) -> Option<f32> {
    let shared = app
        .state::<std::sync::Arc<crate::hub::Shared>>()
        .inner()
        .clone();
    let web = shared
        .snapshot
        .lock()
        .ok()
        .and_then(|s| s.track.as_ref().map(|t| t.source == "Web player"))
        .unwrap_or(false);
    let level = if web {
        let now = crate::web_player_at(app, "state", None).await?.volume? as f32;
        let level = (now + delta).clamp(0.0, 1.0);
        crate::web_player_at(app, "volume", Some(level as f64)).await;
        level
    } else {
        let now = shared.media.volume()?;
        let level = (now + delta).clamp(0.0, 1.0);
        shared
            .media
            .control(media_source::Control::SetVolume(level));
        level
    };
    // The mini player's and dock's sliders follow.
    let _ = tauri::Emitter::emit(app, "volume-changed", level);
    Some(level)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timing_toast_reads_like_settings() {
        assert_eq!(super::timing(0), "in sync");
        assert_eq!(super::timing(750), "+0.75 s");
        assert_eq!(super::timing(-1500), "−1.5 s");
        assert_eq!(super::timing(2000), "+2 s");
    }

    fn combo(ctrl: bool, alt: bool, shift: bool, vk: u32) -> KeyCombo {
        KeyCombo {
            ctrl,
            alt,
            shift,
            vk,
        }
    }

    #[test]
    fn action_ids_are_unique() {
        for (i, a) in KEYS.iter().enumerate() {
            assert!(KEYS[i + 1..].iter().all(|b| b.id != a.id), "{}", a.id);
        }
    }

    #[test]
    fn custom_keys_keep_typing_and_windows_keys_working() {
        let k = b'K' as u32;
        assert!(combo(true, false, true, k).check().is_ok());
        assert!(combo(false, true, true, k).check().is_ok());
        // One modifier would break typing or copy/paste.
        assert!(combo(true, false, false, k).check().is_err());
        assert!(combo(false, false, true, k).check().is_err());
        assert!(combo(false, false, false, k).check().is_err());
        // F-keys: F13+ alone is fine, F1–F12 need a modifier, not Alt+F4.
        assert!(combo(false, false, false, 0x7C).check().is_ok());
        assert!(combo(false, false, false, 0x74).check().is_err());
        assert!(combo(false, false, true, 0x74).check().is_ok());
        assert!(combo(false, true, false, 0x73).check().is_err());
        assert!(combo(true, true, false, 0x2E).check().is_err());
        // Escape, Tab, Enter and modifier keys can't be hotkeys.
        for vk in [0x1B, 0x09, 0x0D, 0x10, 0x5B] {
            assert!(combo(true, true, false, vk).check().is_err(), "{vk}");
        }
    }

    #[test]
    fn a_custom_key_cannot_take_a_built_in_or_another_custom_key() {
        let mut extras = Extras::new();
        let space = combo(true, true, false, VK_SPACE);
        assert!(
            clash(&extras, "next", &space)
                .unwrap()
                .contains("Play / pause")
        );
        let k = combo(true, false, true, b'K' as u32);
        assert!(clash(&extras, "next", &k).is_none());
        extras.insert("next".into(), k);
        assert!(clash(&extras, "next", &k).is_none());
        assert!(
            clash(&extras, "previous", &k)
                .unwrap()
                .contains("Next song")
        );
    }

    #[test]
    fn bad_custom_keys_are_dropped_from_settings() {
        let k = combo(true, false, true, b'K' as u32);
        let mut extras = Extras::from([
            ("next".to_string(), k),
            ("previous".to_string(), k),
            ("nope".to_string(), combo(true, false, true, b'J' as u32)),
            ("lyrics".to_string(), combo(true, false, false, b'J' as u32)),
            ("card".to_string(), combo(true, true, false, VK_SPACE)),
            ("sleep".to_string(), combo(false, true, true, 0x77)),
        ]);
        sanitize_extras(&mut extras);
        let kept: Vec<_> = extras.keys().map(String::as_str).collect();
        assert_eq!(kept, ["next", "sleep"]);
        assert_eq!(k.parts(), ["Ctrl", "Shift", "K"]);
    }

    #[test]
    fn custom_keys_survive_a_settings_round_trip() {
        let json = r#"{"hotkeyExtras": {"playPause": {"ctrl": true, "shift": true, "vk": 80}}}"#;
        let s: crate::settings::Settings = serde_json::from_str(json).unwrap();
        let s = s.sanitized();
        assert_eq!(s.hotkey_extras["playPause"], combo(true, false, true, 80));
    }

    #[test]
    fn every_key_is_unique_and_only_volume_and_lyrics_timing_repeat() {
        for (i, a) in KEYS.iter().enumerate() {
            for b in &KEYS[i + 1..] {
                assert_ne!(a.vk, b.vk, "{} and {} share a key", a.label, b.label);
            }
            assert_eq!(
                a.repeat,
                matches!(
                    a.action,
                    Action::VolumeUp
                        | Action::VolumeDown
                        | Action::LyricsLater
                        | Action::LyricsEarlier
                )
            );
        }
    }
}
