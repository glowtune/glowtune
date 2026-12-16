//! "Open terminal": brings the window an AI session runs in to the front.
//!
//! Adapted from Coucou (c) 2026 Louis Raillé, MIT License.
//!
//! The relay (`glowtune --agent-hook`) is a grandchild of the AI tool, which
//! runs in a shell, which runs in the terminal or editor whose window we want.
//! While the relay is connected its process is alive, so walking up from it
//! finds that window's process. It is kept per session, in memory only, and
//! looked up when the button is clicked. Where nothing is found (a classic
//! console window belongs to conhost, which is no ancestor) the button says so.

use std::collections::HashMap;
use std::sync::Mutex;

/// One process as a snapshot lists it.
#[derive(Debug, Clone)]
pub struct Proc {
    pub parent: u32,
    /// The executable's file name (`Code.exe`).
    pub exe: String,
}

/// Never the window of a session: the desktop shell and the services at the top
/// of every process tree. Reaching one means the terminal window was not an
/// ancestor.
const TREE_TOPS: &[&str] = &[
    "explorer.exe",
    "services.exe",
    "wininit.exe",
    "winlogon.exe",
    "svchost.exe",
    "smss.exe",
    "csrss.exe",
    "system",
    "sihost.exe",
    "userinit.exe",
];

/// How far up we look.
const MAX_DEPTH: usize = 16;
/// Sessions kept; an old one is dropped past this.
const MAX_SESSIONS: usize = 64;

/// The ancestors of `start`, nearest first, stopping before the top of the
/// tree. `start` itself is not included. A loop in the parent links ends it.
pub fn ancestors(procs: &HashMap<u32, Proc>, start: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut seen = vec![start];
    let mut current = start;
    while out.len() < MAX_DEPTH {
        let Some(proc) = procs.get(&current) else {
            break;
        };
        let parent = proc.parent;
        if parent == 0 || seen.contains(&parent) {
            break;
        }
        let Some(up) = procs.get(&parent) else { break };
        if TREE_TOPS.contains(&up.exe.to_ascii_lowercase().as_str()) {
            break;
        }
        out.push(parent);
        seen.push(parent);
        current = parent;
    }
    out
}

/// Which of a process's windows to bring forward: the one whose title names
/// the session's folder (an editor with several projects open), else the first.
pub fn pick_window<'a, W>(windows: &'a [(W, String)], folder: &str) -> Option<&'a W> {
    let folder = folder.to_lowercase();
    let named = (!folder.is_empty())
        .then(|| {
            windows
                .iter()
                .find(|(_, title)| title.to_lowercase().contains(&folder))
        })
        .flatten();
    named.or_else(|| windows.first()).map(|(w, _)| w)
}

/// A session id comes in a hook payload: only plain ids are kept.
fn valid_session(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 160
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':'))
}

static SESSIONS: Mutex<Vec<(String, Option<u32>)>> = Mutex::new(Vec::new());

/// True once the session has been looked at, window found or not.
pub fn known(session: &str) -> bool {
    let list = SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    list.iter().any(|(s, _)| s == session)
}

fn remember(session: &str, owner: Option<u32>) {
    if !valid_session(session) {
        return;
    }
    let mut list = SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    list.retain(|(s, _)| s != session);
    list.push((session.to_string(), owner));
    let excess = list.len().saturating_sub(MAX_SESSIONS);
    list.drain(..excess);
}

fn lookup(session: &str) -> Option<u32> {
    let list = SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    list.iter()
        .find(|(s, _)| s == session)
        .and_then(|(_, o)| *o)
}

/// A relay (process `pid`) just connected for `session`: remember which
/// process owns its window. Looked at once per session.
pub fn note(session: &str, pid: u32) {
    if known(session) || !valid_session(session) {
        return;
    }
    #[cfg(windows)]
    remember(session, win::owner_of(pid));
    #[cfg(not(windows))]
    {
        let _ = pid;
        remember(session, None);
    }
}

/// Brings the session's window forward. False when it can't be found.
pub fn open(session: &str, folder: &str) -> bool {
    let Some(owner) = lookup(session) else {
        return false;
    };
    #[cfg(windows)]
    {
        win::focus(owner, folder)
    }
    #[cfg(not(windows))]
    {
        let _ = (owner, folder);
        false
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, EnumWindows, GW_OWNER, GetForegroundWindow, GetWindow, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SW_RESTORE, SW_SHOW,
        SetForegroundWindow, ShowWindow,
    };
    use windows::core::BOOL;

    fn process_table() -> HashMap<u32, Proc> {
        let mut out = HashMap::new();
        // SAFETY: a plain snapshot, closed below.
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return out;
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
            while more {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|c| *c == 0)
                    .unwrap_or(entry.szExeFile.len());
                out.insert(
                    entry.th32ProcessID,
                    Proc {
                        parent: entry.th32ParentProcessID,
                        exe: String::from_utf16_lossy(&entry.szExeFile[..len]),
                    },
                );
                more = Process32NextW(snapshot, &mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
        }
        out
    }

    /// Visible top-level windows that are nobody's dialog and have a title:
    /// (handle, process ID, title).
    fn top_windows() -> Vec<(isize, u32, String)> {
        unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
            // SAFETY: lparam is the list passed to EnumWindows below.
            let list = unsafe { &mut *(lparam.0 as *mut Vec<(isize, u32, String)>) };
            // SAFETY: plain window queries.
            unsafe {
                if !IsWindowVisible(hwnd).as_bool() || GetWindow(hwnd, GW_OWNER).is_ok() {
                    return true.into();
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid as *mut u32));
                let mut text = [0u16; 512];
                let len = GetWindowTextW(hwnd, &mut text);
                if len > 0 {
                    list.push((
                        hwnd.0 as isize,
                        pid,
                        String::from_utf16_lossy(&text[..len as usize]),
                    ));
                }
            }
            true.into()
        }
        let mut list: Vec<(isize, u32, String)> = Vec::new();
        // SAFETY: `list` outlives the call.
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM(&mut list as *mut _ as isize));
        }
        list
    }

    /// The nearest ancestor of `pid` that owns a window: the terminal or editor.
    pub fn owner_of(pid: u32) -> Option<u32> {
        let chain = ancestors(&process_table(), pid);
        let windows = top_windows();
        chain
            .into_iter()
            .find(|p| windows.iter().any(|(_, owner, _)| owner == p))
    }

    pub fn focus(pid: u32, folder: &str) -> bool {
        let candidates: Vec<(isize, String)> = top_windows()
            .into_iter()
            .filter(|(_, owner, _)| *owner == pid)
            .map(|(hwnd, _, title)| (hwnd, title))
            .collect();
        pick_window(&candidates, folder).is_some_and(|hwnd| bring_forward(*hwnd))
    }

    fn bring_forward(raw: isize) -> bool {
        use windows::Win32::System::Threading::AttachThreadInput;
        let hwnd = HWND(raw as *mut _);
        // SAFETY: plain window calls on a handle checked with IsWindow.
        unsafe {
            if !IsWindow(Some(hwnd)).as_bool() {
                return false;
            }
            let _ = ShowWindow(
                hwnd,
                if IsIconic(hwnd).as_bool() {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            // The notch never takes focus, so Windows refuses a plain
            // SetForegroundWindow: borrow the foreground thread's rights.
            let fg = GetForegroundWindow();
            if fg == hwnd {
                return true;
            }
            let me = GetCurrentThreadId();
            let fg_thread = if fg.0.is_null() {
                0
            } else {
                GetWindowThreadProcessId(fg, None)
            };
            let target = GetWindowThreadProcessId(hwnd, None);
            let a = fg_thread != 0
                && fg_thread != me
                && AttachThreadInput(me, fg_thread, true).as_bool();
            let b = target != 0
                && target != me
                && target != fg_thread
                && AttachThreadInput(me, target, true).as_bool();
            let _ = BringWindowToTop(hwnd);
            let ok = SetForegroundWindow(hwnd).as_bool();
            let _ = SetFocus(Some(hwnd));
            if b {
                let _ = AttachThreadInput(me, target, false);
            }
            if a {
                let _ = AttachThreadInput(me, fg_thread, false);
            }
            ok || GetForegroundWindow() == hwnd
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: &[(u32, u32, &str)]) -> HashMap<u32, Proc> {
        rows.iter()
            .map(|(p, parent, exe)| {
                (
                    *p,
                    Proc {
                        parent: *parent,
                        exe: exe.to_string(),
                    },
                )
            })
            .collect()
    }

    #[test]
    fn the_walk_stops_below_the_shell() {
        let t = table(&[
            (10, 9, "glowtune.exe"),
            (9, 8, "claude.exe"),
            (8, 7, "pwsh.exe"),
            (7, 6, "WindowsTerminal.exe"),
            (6, 5, "explorer.exe"),
            (5, 0, "System"),
        ]);
        assert_eq!(ancestors(&t, 10), vec![9, 8, 7]);
    }

    #[test]
    fn a_loop_in_the_parents_ends_the_walk() {
        let t = table(&[(2, 3, "a.exe"), (3, 2, "b.exe")]);
        assert_eq!(ancestors(&t, 2), vec![3]);
    }

    #[test]
    fn the_window_named_after_the_folder_wins() {
        let w = [
            (1, "Other - Code".to_string()),
            (2, "glowtune - Code".to_string()),
        ];
        assert_eq!(pick_window(&w, "Glowtune"), Some(&2));
        assert_eq!(pick_window(&w, ""), Some(&1));
    }
}
