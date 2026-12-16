//! Typing pace for Glow on the desktop: how many keys were pressed lately.
//!
//! Off unless switched on in Settings. Windows tells us "a key went down"
//! through Raw Input (no keyboard hook, nothing injected anywhere). We keep
//! only *when* a key went down, never which key: the times of the last few
//! seconds' presses, in memory. Which keys are held is looked at only to skip
//! a held key's auto-repeat, and is forgotten at once.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};

/// Presses older than this are dropped.
const KEEP: Duration = Duration::from_secs(10);

static PRESSES: Mutex<VecDeque<Instant>> = Mutex::new(VecDeque::new());
static RUNNING: AtomicBool = AtomicBool::new(false);
/// Listening is wanted (checked once the window is up, in case it was switched off meanwhile).
static WANT: AtomicBool = AtomicBool::new(false);
/// The listening window, to close it again.
static WINDOW: AtomicIsize = AtomicIsize::new(0);

/// Key presses in the last `secs` seconds.
pub fn presses(secs: u64) -> usize {
    let now = Instant::now();
    PRESSES
        .lock()
        .map(|p| {
            p.iter()
                .filter(|t| now.duration_since(**t) < Duration::from_secs(secs))
                .count()
        })
        .unwrap_or(0)
}

fn pressed() {
    let now = Instant::now();
    if let Ok(mut p) = PRESSES.lock() {
        p.push_back(now);
        while p.front().is_some_and(|t| now.duration_since(*t) > KEEP) {
            p.pop_front();
        }
        if p.len() > 400 {
            p.pop_front();
        }
    }
}

/// Starts or stops listening.
pub fn set(on: bool) {
    WANT.store(on, Ordering::SeqCst);
    if on {
        if !RUNNING.swap(true, Ordering::SeqCst) {
            let _ = std::thread::Builder::new()
                .name("glowtune-typing".into())
                .spawn(|| {
                    // Switched off and on again quickly: listen again.
                    #[cfg(windows)]
                    while WANT.load(Ordering::SeqCst) {
                        win::listen();
                        std::thread::sleep(Duration::from_millis(300));
                    }
                    RUNNING.store(false, Ordering::SeqCst);
                });
        }
    } else {
        #[cfg(windows)]
        win::stop();
        if let Ok(mut p) = PRESSES.lock() {
            p.clear();
        }
    }
}

#[cfg(windows)]
mod win {
    use super::{WINDOW, pressed};
    use std::sync::atomic::Ordering;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::{
        GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
        RIDEV_INPUTSINK, RIDEV_REMOVE, RIM_TYPEKEYBOARD, RegisterRawInputDevices,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        HWND_MESSAGE, MSG, PostMessageW, PostQuitMessage, RI_KEY_BREAK, RegisterClassW,
        WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_DESTROY, WM_INPUT, WNDCLASSW,
    };
    use windows::core::w;

    /// Keys held down right now (by virtual-key code), to skip auto-repeat.
    static HELD: std::sync::Mutex<[bool; 256]> = std::sync::Mutex::new([false; 256]);

    fn device(flags: windows::Win32::UI::Input::RAWINPUTDEVICE_FLAGS, h: HWND) -> RAWINPUTDEVICE {
        RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x06, // keyboard
            dwFlags: flags,
            hwndTarget: h,
        }
    }

    unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_INPUT => {
                let mut raw = RAWINPUT::default();
                let mut size = size_of::<RAWINPUT>() as u32;
                // SAFETY: reads this message's input into a buffer of the size we pass.
                let got = unsafe {
                    GetRawInputData(
                        HRAWINPUT(lp.0 as *mut _),
                        RID_INPUT,
                        Some((&raw mut raw).cast()),
                        &mut size,
                        size_of::<RAWINPUTHEADER>() as u32,
                    )
                };
                if got != u32::MAX && raw.header.dwType == RIM_TYPEKEYBOARD.0 {
                    // SAFETY: a keyboard input, so the keyboard member is the one filled.
                    let k = unsafe { raw.data.keyboard };
                    let up = u32::from(k.Flags) & RI_KEY_BREAK != 0;
                    let v = usize::from(k.VKey) & 0xff;
                    if let Ok(mut held) = HELD.lock() {
                        if up {
                            held[v] = false;
                        } else if !held[v] {
                            held[v] = true;
                            pressed();
                        }
                    }
                }
                // SAFETY: default handling of the message, as Windows asks.
                unsafe { DefWindowProcW(h, msg, wp, lp) }
            }
            WM_CLOSE => {
                // SAFETY: our own window.
                unsafe {
                    let _ = RegisterRawInputDevices(
                        &[device(RIDEV_REMOVE, HWND::default())],
                        size_of::<RAWINPUTDEVICE>() as u32,
                    );
                    let _ = DestroyWindow(h);
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                // SAFETY: ends this thread's message loop.
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            // SAFETY: default handling.
            _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
        }
    }

    /// Runs until stop(): a hidden message-only window that hears key presses.
    pub fn listen() {
        // SAFETY: a window of our own on this thread, and its message loop.
        unsafe {
            let Ok(inst) = GetModuleHandleW(None) else {
                return;
            };
            let class = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: inst.into(),
                lpszClassName: w!("GlowtuneTypingPace"),
                ..Default::default()
            };
            RegisterClassW(&class);
            let Ok(h) = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("GlowtuneTypingPace"),
                w!(""),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(inst.into()),
                None,
            ) else {
                return;
            };
            if RegisterRawInputDevices(
                &[device(RIDEV_INPUTSINK, h)],
                size_of::<RAWINPUTDEVICE>() as u32,
            )
            .is_err()
            {
                let _ = DestroyWindow(h);
                return;
            }
            WINDOW.store(h.0 as isize, Ordering::SeqCst);
            // Switched off while starting: close again.
            if !super::WANT.load(Ordering::SeqCst) {
                stop();
            }
            tracing::info!("typing pace: on");
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
            WINDOW.store(0, Ordering::SeqCst);
            if let Ok(mut held) = HELD.lock() {
                *held = [false; 256];
            }
            tracing::info!("typing pace: off");
        }
    }

    pub fn stop() {
        let h = WINDOW.swap(0, Ordering::SeqCst);
        if h != 0 {
            // SAFETY: asks our own listening window to close.
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
}
