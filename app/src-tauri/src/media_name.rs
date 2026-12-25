//! The name Windows shows for our music.
//!
//! Windows' own media pop-up (volume keys, lock screen, quick settings) names
//! the player after the app id of the window that owns the media session. For
//! the service window that is a hidden window of the web engine's process, and
//! its id belongs to no app: "Unknown app". Putting our id on that window
//! before the first song starts makes it say "Glowtune", with our icon.
//!
//! ```text
//!  service window opens ─► its browser process ─► hidden window appears
//!       ─► our app id on it ─► first song ─► "Glowtune" in the pop-up
//! ```
//!
//! The session itself (buttons, cover, position) stays the web engine's.
//! Without a Start menu entry for our id (a copy that was never installed)
//! Windows knows no name for it and still says "Unknown app".

/// The id our installer puts on the Start menu entry.
const INSTALLED: &str = "dev.preet.glowtune";

/// A media session that carries our own id: the service window's.
pub(crate) fn is_ours(app_id: &str) -> bool {
    app_id.eq_ignore_ascii_case(own_id())
}

/// Our id: the package's in the Store copy, else the installer's.
fn own_id() -> &'static str {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| packaged_id().unwrap_or_else(|| INSTALLED.into()))
}

#[cfg(windows)]
fn packaged_id() -> Option<String> {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::Storage::Packaging::Appx::GetCurrentApplicationUserModelId;
    // Longest id Windows allows, with its end mark.
    let mut buf = [0u16; 131];
    let mut len = buf.len() as u32;
    // SAFETY: `len` is the buffer's size; Windows writes no more than that.
    let rc = unsafe {
        GetCurrentApplicationUserModelId(&mut len, Some(windows::core::PWSTR(buf.as_mut_ptr())))
    };
    (rc == ERROR_SUCCESS)
        .then(|| String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1)]))
}

#[cfg(not(windows))]
fn packaged_id() -> Option<String> {
    None
}

/// Waits for the web engine's media window and puts our id on it. Ends when
/// that is done or the process is gone.
#[cfg(windows)]
pub(crate) fn follow(pid: u32) {
    let spawned = std::thread::Builder::new()
        .name("media-name".into())
        .spawn(move || imp::follow(pid));
    if let Err(e) = spawned {
        tracing::warn!("media name: {e}");
    }
}

#[cfg(windows)]
mod imp {
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WAIT_TIMEOUT};
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::System::Com::StructuredStorage::{
        PROPVAR_CHANGE_FLAGS, PROPVARIANT, PropVariantChangeType,
    };
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    use windows::Win32::System::Variant::VT_LPWSTR;
    use windows::Win32::UI::Shell::PropertiesSystem::{
        IPropertyStore, SHGetPropertyStoreForWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowThreadProcessId,
    };
    use windows::core::{BOOL, Result};

    /// Class of the hidden window the web engine hangs its media session on.
    /// The page's own windows have another one.
    const CLASS: &str = "Chrome_WidgetWin_0";

    pub fn follow(pid: u32) {
        // SAFETY: plain Win32 calls; the handle is closed and COM is balanced
        // on this thread, after every COM object is gone.
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else {
                tracing::warn!("media name: the web engine's process can't be watched");
                return;
            };
            let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let start = Instant::now();
            loop {
                let found = windows_of(pid, CLASS);
                if !found.is_empty() {
                    match found.iter().try_for_each(|w| name(*w, super::own_id())) {
                        Ok(()) => tracing::info!(
                            "media name: set after {} ms on {} window(s)",
                            start.elapsed().as_millis(),
                            found.len()
                        ),
                        Err(e) => tracing::warn!("media name: {e}"),
                    }
                    break;
                }
                // Often at first (a song may start right away), then rarely.
                let wait = if start.elapsed() < Duration::from_secs(20) {
                    200
                } else {
                    1000
                };
                if WaitForSingleObject(process, wait) != WAIT_TIMEOUT {
                    break;
                }
            }
            if com {
                CoUninitialize();
            }
            let _ = CloseHandle(process);
        }
    }

    /// Top-level windows of a process with this class.
    pub fn windows_of(pid: u32, class: &str) -> Vec<HWND> {
        struct Scan<'a> {
            pid: u32,
            class: &'a str,
            found: Vec<HWND>,
        }
        unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
            // SAFETY: lparam is the scan passed to EnumWindows below.
            unsafe {
                let scan = &mut *(lparam.0 as *mut Scan);
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid == scan.pid {
                    let mut buf = [0u16; 64];
                    let n = GetClassNameW(hwnd, &mut buf).max(0) as usize;
                    if String::from_utf16_lossy(&buf[..n]) == scan.class {
                        scan.found.push(hwnd);
                    }
                }
            }
            true.into()
        }
        let mut scan = Scan {
            pid,
            class,
            found: Vec::new(),
        };
        // SAFETY: the callback runs only during this call, while `scan` lives.
        let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut scan as *mut Scan as isize)) };
        scan.found
    }

    /// Puts an app id on a window, also one of another process.
    pub fn name(hwnd: HWND, id: &str) -> Result<()> {
        // SAFETY: COM calls on a window handle; a window that has gone by now
        // only makes them fail. COM is set up by the caller.
        unsafe {
            let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd)?;
            // The id has to be a plain wide string, not the BSTR `from` makes.
            let mut value = PROPVARIANT::default();
            PropVariantChangeType(
                &mut value,
                &PROPVARIANT::from(id),
                PROPVAR_CHANGE_FLAGS(0),
                VT_LPWSTR,
            )?;
            store.SetValue(&PKEY_AppUserModel_ID, &value)?;
            store.Commit()
        }
    }

    #[cfg(test)]
    pub fn name_of(hwnd: HWND) -> Result<(u16, String)> {
        // SAFETY: as in `name`.
        unsafe {
            let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd)?;
            let value = store.GetValue(&PKEY_AppUserModel_ID)?;
            Ok((value.vt().0, value.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_id_is_the_installers() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["identifier"], INSTALLED);
        assert!(is_ours("dev.preet.glowtune"));
        assert!(!is_ours("msedgewebview2.exe"));
    }

    #[cfg(windows)]
    #[test]
    fn a_window_takes_the_id() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        use windows::Win32::System::Variant::VT_LPWSTR;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
        };
        use windows::core::w;
        // SAFETY: a hidden window made and closed on this thread.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Static"),
                w!(""),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            assert!(imp::windows_of(std::process::id(), "Static").contains(&hwnd));
            imp::name(hwnd, INSTALLED).unwrap();
            let (kind, id) = imp::name_of(hwnd).unwrap();
            assert_eq!((kind, id.as_str()), (VT_LPWSTR.0, INSTALLED));
            DestroyWindow(hwnd).unwrap();
        }
    }
}
