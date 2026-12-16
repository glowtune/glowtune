//! Windows' own focus session while a quiet focus stretch runs: Windows turns
//! on Do not disturb, so other apps' notifications wait too.
//!
//! ```text
//!  planner (quiet focus on / off) ─► start(end) / stop() ─► one worker thread
//!      └─ Windows.UI.Shell.FocusSessionManager: TryStartFocusSession2 / DeactivateFocus
//! ```
//! Only a session we started is ended by us; one the user started in the
//! Clock app is left alone. The session is given an end time, so it still
//! ends if Glowtune closes.
//!
//! Test 128 (2026-12-13): Windows refuses it to us ("Feature
//! com.microsoft.windows.focussessionmanager.1 is not available",
//! 0x80070005). It is a Limited Access Feature that needs an unlock token
//! from Microsoft, so after the first refusal we stop asking. The notch copy
//! promises only that reminders wait.

use std::sync::{Mutex, OnceLock, mpsc};

enum Cmd {
    /// Unix ms when the focus stretch ends.
    Start(u64),
    Stop,
}

static TX: OnceLock<Mutex<mpsc::Sender<Cmd>>> = OnceLock::new();

pub fn start(end_ms: u64) {
    send(Cmd::Start(end_ms));
}

pub fn stop() {
    send(Cmd::Stop);
}

fn send(cmd: Cmd) {
    let tx = TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("glowtune-focus".into())
            .spawn(move || worker(rx));
        Mutex::new(tx)
    });
    if let Ok(tx) = tx.lock() {
        let _ = tx.send(cmd);
    }
}

/// Unix ms → WinRT DateTime ticks (100 ns since 1601).
#[cfg_attr(not(windows), allow(dead_code))]
fn ticks(unix_ms: u64) -> i64 {
    (unix_ms as i64 + 11_644_473_600_000) * 10_000
}

#[cfg(windows)]
fn worker(rx: mpsc::Receiver<Cmd>) {
    use windows::Foundation::DateTime;
    use windows::UI::Shell::FocusSessionManager;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    // SAFETY: this thread's own COM apartment, for the WinRT calls below.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut ours = false;
    // Windows said no for good (locked feature): don't ask again.
    let mut locked = false;
    for cmd in rx {
        if locked {
            continue;
        }
        let manager = match FocusSessionManager::GetDefault() {
            Ok(m) => m,
            Err(e) => {
                tracing::info!("focus: no Windows focus sessions here: {e}");
                continue;
            }
        };
        match cmd {
            Cmd::Start(end) => {
                // The user's own focus session (Clock app): leave it be.
                if !ours && manager.IsFocusActive().unwrap_or(false) {
                    continue;
                }
                if ours {
                    let _ = manager.DeactivateFocus();
                }
                // A minute past our end, so we end it first (quietly) at the break.
                let until = DateTime {
                    UniversalTime: ticks(end + 60_000),
                };
                match manager.TryStartFocusSession2(until) {
                    Ok(_) => {
                        ours = true;
                        tracing::info!("focus: Windows Do not disturb on");
                    }
                    Err(e) => {
                        ours = false;
                        locked = e.code().0 as u32 == 0x8007_0005;
                        tracing::info!("focus: Windows would not start a focus session: {e}");
                    }
                }
            }
            Cmd::Stop => {
                if ours {
                    let _ = manager.DeactivateFocus();
                    ours = false;
                    tracing::info!("focus: Windows Do not disturb off");
                }
            }
        }
    }
}

#[cfg(not(windows))]
fn worker(rx: mpsc::Receiver<Cmd>) {
    for _ in rx {}
}

#[cfg(test)]
mod tests {
    #[test]
    fn unix_epoch_in_windows_ticks() {
        assert_eq!(super::ticks(0), 116_444_736_000_000_000);
    }
}
