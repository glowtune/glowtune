//! Where the glow's windows sit among the always-on-top ones: above
//! everything, but behind the app's own front windows (the notch and its
//! light, the taskbar player) wherever they overlap. The glows made
//! of pictures (Roses, Christmas, Halloween) also stay behind the taskbar: they
//! would cover its icons.

use std::sync::atomic::{AtomicIsize, Ordering};

use winit::window::Window;

use super::hwnd_of;
use crate::Front;

/// The front windows, by `Front`; 0 = none.
static FRONT: [AtomicIsize; 2] = [AtomicIsize::new(0), AtomicIsize::new(0)];

pub(crate) fn set(front: Front, hwnd: Option<isize>) {
    FRONT[front as usize].store(hwnd.unwrap_or(0), Ordering::Relaxed);
}

/// Left, top, right, bottom (physical px).
type Rect = [i32; 4];

fn meet(a: Rect, b: Rect) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// One window in the stack, from the top down.
struct Layer {
    window: isize,
    topmost: bool,
    visible: bool,
}

/// The lowest of `fronts` that is still among the always-on-top windows. One
/// that sank under the ordinary windows must not pull the glow down with it.
fn lowest(layers: impl Iterator<Item = Layer>, fronts: &[isize]) -> Option<isize> {
    let mut found = None;
    let mut left = fronts.len();
    for l in layers.filter(|l| l.visible) {
        if left == 0 || !l.topmost {
            break;
        }
        if fronts.contains(&l.window) {
            found = Some(l.window);
            left -= 1;
        }
    }
    found
}

/// All windows from the top down (a few hundred at most; capped, in case the
/// order changes while we walk).
fn layers() -> impl Iterator<Item = Layer> {
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_HWNDNEXT, GWL_EXSTYLE, GetTopWindow, GetWindow, GetWindowLongPtrW, IsWindowVisible,
        WS_EX_TOPMOST,
    };
    // SAFETY: read-only queries; a window that just closed ends the walk.
    let first = unsafe { GetTopWindow(None) }.ok();
    std::iter::successors(first, |w| unsafe { GetWindow(*w, GW_HWNDNEXT) }.ok())
        .take(2000)
        .map(|w| unsafe {
            Layer {
                window: w.0 as isize,
                topmost: GetWindowLongPtrW(w, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as isize != 0,
                visible: IsWindowVisible(w).as_bool() && !cloaked(w),
            }
        })
}

/// Windows keeps some of its own windows (Start, the text input host) in the
/// stack as visible while they aren't on the screen.
fn cloaked(w: windows::Win32::Foundation::HWND) -> bool {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    let mut on = 0u32;
    // SAFETY: reads one u32 into a local of that size.
    let _ = unsafe {
        DwmGetWindowAttribute(
            w,
            DWMWA_CLOAKED,
            (&raw mut on).cast(),
            size_of::<u32>() as u32,
        )
    };
    on != 0
}

/// A taskbar and how it stands. Windows takes it off the top while it thinks
/// something fills the screen; an app's see-through overlay is enough for that,
/// and then the taskbar is still what you see on the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Taskbar {
    window: isize,
    topmost: bool,
    /// Nothing but click-through windows over it.
    seen: bool,
}

/// The taskbars, one per screen that has one (looked up each time: Explorer
/// makes new ones when it restarts).
pub(super) fn taskbars() -> Vec<Taskbar> {
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::UI::WindowsAndMessaging::{
        GA_ROOT, GWL_EXSTYLE, GetAncestor, GetWindowLongPtrW, WS_EX_TOPMOST, WindowFromPoint,
    };
    taskbar_windows()
        .into_iter()
        .map(|window| {
            // SAFETY: read-only queries; a window that's gone just answers "no".
            let topmost = unsafe { GetWindowLongPtrW(HWND(window as *mut _), GWL_EXSTYLE) }
                & WS_EX_TOPMOST.0 as isize
                != 0;
            let seen = rect_of(window).is_some_and(|r| {
                points(r).into_iter().any(|[x, y]| {
                    let at = unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) };
                    at.0 as isize == window
                })
            });
            Taskbar {
                window,
                topmost,
                seen,
            }
        })
        .collect()
}

/// Three places along the middle of a taskbar, lying or standing.
fn points([l, t, r, b]: Rect) -> [[i32; 2]; 3] {
    [1, 5, 9].map(|k| {
        let (x, y) = ((l + r) / 2, (t + b) / 2);
        if r - l >= b - t {
            [l + (r - l) / 10 * k, y]
        } else {
            [x, t + (b - t) / 10 * k]
        }
    })
}

/// The taskbar a strip must go right behind although it isn't on top: one you
/// can see. (Covered by a full-screen app, it must not take the strip along.)
fn sunk(bars: impl Iterator<Item = Taskbar>) -> Option<isize> {
    let mut bars = bars.filter(|b| !b.topmost && b.seen);
    bars.next().map(|b| b.window)
}

/// How much of a screen's lower edge the taskbar takes (px); 0 when it hides
/// itself or stands at another edge. `at` = the screen's top left corner.
pub(super) fn bar_below(at: (i32, i32)) -> u32 {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromPoint,
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: read-only queries; a screen that's gone just answers "no".
    let known = unsafe {
        let screen = MonitorFromPoint(POINT { x: at.0, y: at.1 }, MONITOR_DEFAULTTONULL);
        !screen.is_invalid() && GetMonitorInfoW(screen, &mut info).as_bool()
    };
    if known {
        (info.rcMonitor.bottom - info.rcWork.bottom).max(0) as u32
    } else {
        0
    }
}

fn taskbar_windows() -> Vec<isize> {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
    use windows::core::w;
    let mut bars = Vec::new();
    for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut last = None;
        // SAFETY: read-only queries; a window that just closed ends the walk.
        while let Ok(w) = unsafe { FindWindowExW(None, last, class, None) } {
            bars.push(w.0 as isize);
            last = Some(w);
            if bars.len() >= 16 {
                break;
            }
        }
    }
    bars
}

fn rect_of(window: isize) -> Option<Rect> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsWindowVisible};
    let hwnd = HWND(window as *mut _);
    let mut r = RECT::default();
    // SAFETY: read-only queries; a window that's gone just answers "no".
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || GetWindowRect(hwnd, &mut r).is_err() {
            return None;
        }
    }
    Some([r.left, r.top, r.right, r.bottom])
}

/// Puts a strip (at `rect`) back on top without activating it: right behind
/// the front windows, `lights` and `bars` it meets, else above everything.
pub(super) fn raise(strip: &Window, rect: Rect, lights: &[isize], bars: &[Taskbar]) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowPos,
    };
    let Some(hwnd) = hwnd_of(strip) else { return };
    let here = |w: isize| rect_of(w).is_some_and(|r| meet(r, rect));
    let fronts: Vec<isize> = FRONT
        .iter()
        .map(|f| f.load(Ordering::Relaxed))
        .filter(|w| *w != 0)
        .chain(lights.iter().copied())
        .chain(bars.iter().filter(|b| b.topmost).map(|b| b.window))
        .filter(|w| here(*w))
        .collect();
    let after = if let Some(bar) = sunk(bars.iter().copied().filter(|b| here(b.window))) {
        Some(bar)
    } else if fronts.is_empty() {
        None
    } else {
        lowest(layers(), &fronts)
    };
    // SAFETY: z-order change on our own strip window.
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(after.map_or(HWND_TOPMOST, |w| HWND(w as *mut _))),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTCH: isize = 7;
    const LIGHT: isize = 8;
    const PLAYER: isize = 9;

    /// (window, topmost, visible), from the top down.
    fn stack(list: &[(isize, bool, bool)]) -> impl Iterator<Item = Layer> {
        list.iter().map(|&(window, topmost, visible)| Layer {
            window,
            topmost,
            visible,
        })
    }

    #[test]
    fn the_glow_goes_under_the_lowest_front_window() {
        let s = [(1, true, true), (NOTCH, true, true), (LIGHT, true, true)];
        assert_eq!(lowest(stack(&s), &[NOTCH, LIGHT]), Some(LIGHT));
        assert_eq!(lowest(stack(&s), &[NOTCH]), Some(NOTCH));
        assert_eq!(lowest(stack(&s), &[PLAYER]), None);
    }

    #[test]
    fn a_front_window_that_sank_does_not_pull_the_glow_down() {
        let s = [(1, true, true), (2, false, true), (NOTCH, true, true)];
        assert_eq!(lowest(stack(&s), &[NOTCH]), None);
        // Hidden ordinary windows in between don't end the walk.
        let s = [(1, true, true), (2, false, false), (NOTCH, true, true)];
        assert_eq!(lowest(stack(&s), &[NOTCH]), Some(NOTCH));
    }

    /// With the app running: the walk down the real stack finds its notch.
    #[test]
    #[ignore = "needs the app running"]
    fn finds_the_real_notch() {
        use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetClassNameW};
        let title = windows::core::w!("Glowtune notch");
        // SAFETY: read-only queries.
        let notch = unsafe { FindWindowW(None, title) }.expect("the notch");
        let notch = notch.0 as isize;
        println!("notch shown: {:?}", rect_of(notch));
        for l in layers().take_while(|l| l.window != notch) {
            let hwnd = windows::Win32::Foundation::HWND(l.window as *mut _);
            let mut class = [0u16; 64];
            let n = unsafe { GetClassNameW(hwnd, &mut class) }.max(0) as usize;
            let class = String::from_utf16_lossy(&class[..n]);
            if l.visible || cloaked(hwnd) {
                let (top, hidden) = (l.topmost, cloaked(hwnd));
                println!("above it: {class} topmost {top} cloaked {hidden}");
            }
        }
        // It may be asleep (hidden): then as if it were shown right there.
        let shown = layers().map(|l| Layer {
            visible: l.visible || l.window == notch,
            ..l
        });
        assert_eq!(lowest(shown, &[notch]), Some(notch));
    }

    /// Every taskbar is found in the stack, so a strip can go right behind it.
    #[test]
    #[ignore = "needs a desktop with a taskbar"]
    fn finds_the_real_taskbars() {
        let bars = taskbars();
        assert!(!bars.is_empty());
        for bar in bars {
            println!("{bar:?} at {:?}", rect_of(bar.window));
            let found = lowest(layers(), &[bar.window]);
            assert_eq!(found, bar.topmost.then_some(bar.window));
            // Lying at the bottom, it's as high as the screen says.
            let [left, top, right, bottom] = rect_of(bar.window).expect("shown");
            let below = bar_below((left, top));
            println!("takes {below} px");
            if right - left > bottom - top && below > 0 {
                assert_eq!(below as i32, bottom - top);
            }
        }
    }

    #[test]
    fn only_a_sunk_taskbar_you_can_see_takes_the_strip_along() {
        let bar = |topmost, seen| Taskbar {
            window: 5,
            topmost,
            seen,
        };
        assert_eq!(sunk([bar(false, true)].into_iter()), Some(5));
        // On top: the usual way. Behind a full-screen app: not at all.
        assert_eq!(sunk([bar(true, true)].into_iter()), None);
        assert_eq!(sunk([bar(false, false)].into_iter()), None);
    }

    #[test]
    fn the_points_lie_on_the_taskbar() {
        for r in [
            [0, 1392, 2560, 1440],
            [-1920, 1032, 0, 1080],
            [0, 0, 62, 1080],
        ] {
            for [x, y] in points(r) {
                assert!(meet([x, y, x + 1, y + 1], r), "{r:?}: {x} {y}");
            }
        }
    }

    #[test]
    fn only_windows_that_meet_count() {
        let top = [0, 0, 1920, 90];
        assert!(meet(top, [700, 0, 1200, 400]));
        assert!(!meet(top, [0, 1040, 400, 1080]));
        assert!(!meet(top, [0, 90, 1920, 200])); // edge to edge
        assert!(!meet(top, [-1920, 0, 0, 90])); // the next screen
    }
}
