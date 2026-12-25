//! Liquid glass behind one of our (transparent) windows: a live, bent and
//! softened picture of what is under it.
//!
//! ```text
//!  Glass::attach(window) ─► its own thread
//!     ├─ capture   the window's screen, without the window itself, 30 a second
//!     │            at most and only when something on it changed
//!     ├─ compare   a small copy of what's behind the glass with the last one:
//!     │            Windows also reports our own window's drawing as a change,
//!     │            and each draw would bring the next
//!     ├─ draw      only if it differs, or after a move
//!     └─ shown by DirectComposition inside the same window, under its page:
//!        moves, minimizes and closes with it by itself
//! ```
//! It covers the whole window, or only a part that comes and goes (the notch:
//! its window is much larger than what's drawn in it).
//!
//! Nothing runs while the window is hidden or minimized, or while the app says
//! so (a full-screen game): the last picture stays. What is captured never
//! leaves memory: nothing is saved, logged or sent anywhere.

mod capture;
mod draw;

use std::cell::Cell;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::{ID3D11Multithread, ID3D11Texture2D};
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::{DXGI_PRESENT, IDXGIDevice, IDXGIDevice3, IDXGISwapChain1};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::{CreateEventW, SetEvent};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, Result};

use crate::gpu::{Gpu, swapchain};

/// How the glass looks, in the page's px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassLook {
    /// The window's corners.
    pub radius: f32,
    /// How far the rim bends what's behind it, and how wide the rim is.
    pub bend: f32,
    pub band: f32,
    pub blur: f32,
    pub saturation: f32,
}

/// Glass in only a part of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// x, y, w, h from the window's top left, physical px.
    pub rect: [i32; 4],
    /// Its corners, page px (instead of the look's).
    pub radius: f32,
    /// Joined to the screen's top edge: no rim and no corners up there.
    pub flat_top: bool,
    /// Physical px per page px.
    pub scale: f32,
    /// Which showing this is: `shown` says it back once the glass is there.
    pub turn: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cover {
    Window,
    Part(Part),
    Nothing,
}

type Shown = Box<dyn Fn(u32) + Send>;

/// Whether the glass should rest now (asked about once a second). It still
/// draws once after a move, a resize or its first showing.
pub type Paused = Arc<dyn Fn() -> bool + Send + Sync>;

/// How often to look whether the window is still seen.
const LOOK: Duration = Duration::from_secs(1);
/// A window must have been on screen this long before it can be left out of the
/// capture.
const SHOWN_FOR: Duration = Duration::from_millis(120);
/// It broke after running this long: worth another try.
const STEADY: Duration = Duration::from_secs(10);
const FPS: u32 = 30;
/// While nothing behind it changes (only our own page moves, say).
const FPS_STILL: u32 = 8;
/// So many frames without a change mean it's still.
const STILL: u32 = 15;

enum Msg {
    Look(GlassLook),
    Cover(Cover),
    Stop,
}

/// Glass under a window, until dropped.
pub struct Glass {
    tx: Sender<Msg>,
    wake: Wake,
}

/// A Windows event handle, closed with the last user.
#[derive(Clone)]
struct Wake(Arc<OwnedHandle>);
struct OwnedHandle(HANDLE);
// SAFETY: event handles may be used from any thread.
unsafe impl Send for OwnedHandle {}
unsafe impl Sync for OwnedHandle {}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: our own handle, closed once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

impl Wake {
    fn new() -> Result<Self> {
        // SAFETY: an unnamed auto-reset event.
        Ok(Self(Arc::new(OwnedHandle(unsafe {
            CreateEventW(None, false, false, None)?
        }))))
    }

    fn set(&self) {
        // SAFETY: a live event handle.
        unsafe {
            let _ = SetEvent(self.0.0);
        }
    }
}

impl Glass {
    /// Puts glass under `hwnd`, a transparent window of this process. `failed`
    /// is called (once, from the glass thread) if this Windows can't do it or
    /// it stops working: the window needs another background then.
    pub fn attach(
        hwnd: isize,
        look: GlassLook,
        paused: Paused,
        failed: impl FnOnce(String) + Send + 'static,
    ) -> Option<Self> {
        Self::start(hwnd, look, Cover::Window, paused, Box::new(|_| {}), failed)
    }

    /// The same for glass that covers a part of the window: none at first, see
    /// [`Glass::cover`]. `shown` is called (from the glass thread) each time
    /// it's really on screen.
    pub fn attach_part(
        hwnd: isize,
        look: GlassLook,
        paused: Paused,
        shown: impl Fn(u32) + Send + 'static,
        failed: impl FnOnce(String) + Send + 'static,
    ) -> Option<Self> {
        Self::start(hwnd, look, Cover::Nothing, paused, Box::new(shown), failed)
    }

    fn start(
        hwnd: isize,
        look: GlassLook,
        cover: Cover,
        paused: Paused,
        shown: Shown,
        failed: impl FnOnce(String) + Send + 'static,
    ) -> Option<Self> {
        let wake = Wake::new().ok()?;
        let (tx, rx) = channel();
        let theirs = wake.clone();
        std::thread::Builder::new()
            .name("glowtune-glass".into())
            .spawn(move || {
                // SAFETY: COM and DPI setup for this thread, undone at its end.
                unsafe {
                    let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                    let (mut look, mut cover) = (look, cover);
                    let end = loop {
                        let started = Instant::now();
                        let end = run(
                            HWND(hwnd as *mut _),
                            (&mut look, &mut cover),
                            &paused,
                            &shown,
                            &rx,
                            &theirs,
                        );
                        match end {
                            // It worked until now: the driver restarted, the PC
                            // slept or a screen went. Once more, from scratch.
                            Err(e) if started.elapsed() > STEADY => {
                                tracing::info!("glass: starting again ({e})");
                                std::thread::sleep(LOOK);
                            }
                            end => break end,
                        }
                    };
                    if com {
                        CoUninitialize();
                    }
                    if let Err(e) = end {
                        failed(e.to_string());
                    }
                }
            })
            .ok()?;
        Some(Self { tx, wake })
    }

    pub fn set_look(&self, look: GlassLook) {
        let _ = self.tx.send(Msg::Look(look));
        self.wake.set();
    }

    /// Where the glass is now (`None`: nowhere, and the screen isn't read).
    /// Cheap to call on every frame of a motion.
    pub fn cover(&self, part: Option<Part>) {
        let cover = part.map_or(Cover::Nothing, Cover::Part);
        let _ = self.tx.send(Msg::Cover(cover));
        self.wake.set();
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Stop);
        self.wake.set();
    }
}

thread_local! {
    /// The window this thread's glass is for, and whether it moved, resized,
    /// showed or hid since the last look.
    static TARGET: Cell<isize> = const { Cell::new(0) };
    static STIRRED: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if object == OBJID_WINDOW.0 && hwnd.0 as isize == TARGET.get() {
        STIRRED.set(true);
    }
}

struct Hook(HWINEVENTHOOK);

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: our own hook, removed on the thread that set it.
        unsafe {
            let _ = UnhookWinEvent(self.0);
        }
    }
}

/// What DirectComposition shows inside the window, under its child windows
/// (the page is one).
struct Pane {
    dcomp: IDCompositionDevice,
    _target: IDCompositionTarget,
    visual: IDCompositionVisual,
    chain: Option<(IDXGISwapChain1, (u32, u32))>,
    /// Where the visual sits in the window; `None`: nothing is shown.
    at: Option<(i32, i32)>,
}

impl Pane {
    fn new(gpu: &Gpu, hwnd: HWND) -> Result<Self> {
        // SAFETY: a window of our own process.
        unsafe {
            let dcomp: IDCompositionDevice =
                DCompositionCreateDevice(&gpu.d3d.cast::<IDXGIDevice>()?)?;
            let target = dcomp.CreateTargetForHwnd(hwnd, false)?;
            let visual = dcomp.CreateVisual()?;
            target.SetRoot(&visual)?;
            dcomp.Commit()?;
            Ok(Self {
                dcomp,
                _target: target,
                visual,
                chain: None,
                at: None,
            })
        }
    }

    /// Takes the glass off the screen.
    fn clear(&mut self) -> Result<()> {
        if self.at.take().is_some() {
            // SAFETY: our own visual.
            unsafe {
                self.visual.SetContent(None)?;
                self.dcomp.Commit()?;
            }
        }
        Ok(())
    }
}

/// The glass on its monitor: its box (screen px), the monitor's top left.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    glass: RECT,
    /// From the window's top left, and that window's size.
    offset: (i32, i32),
    room: (u32, u32),
    monitor: (isize, i32, i32),
    scale: f32,
    /// Its own corners, for a part of a window.
    radius: Option<f32>,
    flat_top: bool,
}

impl Place {
    fn size(&self) -> (u32, u32) {
        let g = &self.glass;
        ((g.right - g.left) as u32, (g.bottom - g.top) as u32)
    }
}

/// `None`: no glass anywhere.
fn place(hwnd: HWND, cover: &Cover) -> Option<Place> {
    // SAFETY: read-only queries.
    unsafe {
        let mut client = RECT::default();
        GetClientRect(hwnd, &mut client).ok()?;
        let mut origin = POINT::default();
        if !windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut origin).as_bool() {
            return None;
        }
        let m = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if client.right <= 0 || client.bottom <= 0 || !GetMonitorInfoW(m, &mut info).as_bool() {
            return None;
        }
        let [x, y, w, h] = match cover {
            Cover::Window => [0, 0, client.right, client.bottom],
            Cover::Part(p) => inside(p.rect, client.right, client.bottom)?,
            Cover::Nothing => return None,
        };
        let part = match cover {
            Cover::Part(p) => Some(p),
            _ => None,
        };
        Some(Place {
            glass: RECT {
                left: origin.x + x,
                top: origin.y + y,
                right: origin.x + x + w,
                bottom: origin.y + y + h,
            },
            offset: (x, y),
            room: (client.right as u32, client.bottom as u32),
            monitor: (m.0 as isize, info.rcMonitor.left, info.rcMonitor.top),
            scale: part.map_or_else(
                || GetDpiForWindow(hwnd).max(96) as f32 / 96.0,
                |p| p.scale.max(0.2),
            ),
            radius: part.map(|p| p.radius),
            flat_top: part.is_some_and(|p| p.flat_top),
        })
    }
}

/// The part of a rect (x, y, w, h) that lies in a window of that size.
fn inside([x, y, w, h]: [i32; 4], width: i32, height: i32) -> Option<[i32; 4]> {
    let (l, t) = (x.max(0), y.max(0));
    let (r, b) = ((x + w).min(width), (y + h).min(height));
    (r > l && b > t).then_some([l, t, r - l, b - t])
}

/// Whether any change touches the window's glass (`reach`: how far around it
/// the blur looks).
fn touches(changes: &[[i32; 4]], at: (i32, i32), size: (u32, u32), reach: i32) -> bool {
    changes.iter().any(|[x, y, w, h]| {
        *x < at.0 + size.0 as i32 + reach
            && x + w > at.0 - reach
            && *y < at.1 + size.1 as i32 + reach
            && y + h > at.1 - reach
    })
}

fn run(
    hwnd: HWND,
    (look, cover): (&mut GlassLook, &mut Cover),
    paused: &Paused,
    shown: &Shown,
    rx: &Receiver<Msg>,
    wake: &Wake,
) -> Result<()> {
    let gpu = Gpu::new()?;
    // Windows' capture uses the device from its own threads.
    // SAFETY: a plain switch on our device.
    unsafe {
        let _ = gpu
            .d3d
            .cast::<ID3D11Multithread>()?
            .SetMultithreadProtected(true);
    }
    let mut painter = draw::Painter::new(&gpu.d3d)?;
    let mut pane = Pane::new(&gpu, hwnd)?;
    let ready = Wake::new()?;
    TARGET.set(hwnd.0 as isize);
    let _hook = {
        let mut pid = 0;
        // SAFETY: an out-of-context hook limited to that window's own thread.
        unsafe {
            let tid = GetWindowThreadProcessId(hwnd, Some(&mut pid));
            Hook(SetWinEventHook(
                EVENT_OBJECT_SHOW,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(on_event),
                pid,
                tid,
                WINEVENT_OUTOFCONTEXT,
            ))
        }
    };
    let mut capture: Option<(capture::Capture, isize)> = None;
    let mut visible_since: Option<Instant> = None;
    let mut looked: Option<Instant> = None;
    let mut drawn: Option<(Place, GlassLook)> = None;
    let mut resting = false;
    // The showing that began, and the last one that is on screen.
    let mut asked: Option<(u32, Instant)> = None;
    let mut told: Option<u32> = None;
    // Frames in a row that showed nothing new behind the glass.
    let mut still = 0u32;
    // For the log: frames that came, and how many were worth drawing.
    let (mut frames, mut draws, mut counted) = (0u32, 0u32, Instant::now());
    loop {
        if counted.elapsed() > Duration::from_secs(5) {
            tracing::debug!("glass: {frames} frames, {draws} drawn in 5 s");
            (frames, draws, counted) = (0, 0, Instant::now());
        }
        loop {
            match rx.try_recv() {
                Ok(Msg::Look(l)) => *look = l,
                Ok(Msg::Cover(c)) => {
                    if let Cover::Part(p) = c
                        && asked.is_none_or(|(turn, _)| turn != p.turn)
                    {
                        asked = Some((p.turn, Instant::now()));
                        resting = false;
                    }
                    *cover = c;
                }
                Ok(Msg::Stop) | Err(TryRecvError::Disconnected) => return Ok(()),
                Err(TryRecvError::Empty) => break,
            }
        }
        if *cover == Cover::Nothing && drawn.take().is_some() {
            pane.clear()?;
        }
        // SAFETY: read-only window queries.
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            return Ok(());
        }
        let stirred = STIRRED.replace(false);
        let now = Instant::now();
        if stirred
            || visible_since.is_none() && *cover != Cover::Nothing && drawn.is_none()
            || looked.is_none_or(|t| now - t >= LOOK)
        {
            looked = Some(now);
            // SAFETY: read-only window queries.
            let seen = unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() };
            // At rest only once it shows the right place.
            let settled = drawn.is_some() && drawn == place(hwnd, cover).map(|p| (p, *look));
            resting = settled && paused();
            if seen {
                visible_since.get_or_insert(now);
            } else {
                visible_since = None;
            }
        }
        let at = place(hwnd, cover).filter(|_| visible_since.is_some() && !resting);
        if at.is_none() && capture.take().is_some() {
            trim(&gpu);
        }
        if let (Some(since), Some(p)) = (visible_since, at) {
            if capture.as_ref().is_some_and(|(_, m)| *m != p.monitor.0) {
                capture = None; // moved to another screen
            }
            if capture.is_none() && now - since >= SHOWN_FOR {
                let c = capture::Capture::start(
                    &gpu.d3d,
                    HMONITOR(p.monitor.0 as *mut _),
                    hwnd,
                    ready.0.0,
                    FPS,
                )?;
                still = 0;
                capture = Some((c, p.monitor.0));
            }
        }
        if let (Some((c, _)), Some(p)) = (&mut capture, at) {
            let origin = (p.glass.left - p.monitor.1, p.glass.top - p.monitor.2);
            let size = p.size();
            let mine = GlassLook {
                radius: p.radius.unwrap_or(look.radius),
                ..*look
            };
            let reach = draw::plan(look.blur * p.scale).1 as i32;
            let changes = c.take()?;
            let came = changes.is_some();
            frames += u32::from(came);
            let near = changes.is_some_and(|ch| touches(&ch, origin, size, reach));
            let moved = drawn != Some((p, *look));
            let mut draw = false;
            if let Some(shot) = &c.shot
                && (near || moved)
            {
                let job = draw::Job {
                    screen: &shot.tex,
                    at: origin,
                    size,
                    look: &mine,
                    scale: p.scale,
                    flat_top: p.flat_top,
                };
                draw = painter.changed(&job)? || moved;
                if draw {
                    show(&gpu, &mut painter, &mut pane, &job, &p)?;
                    draws += 1;
                    drawn = Some((p, *look));
                    if let Some((turn, since)) = asked
                        && told != Some(turn)
                    {
                        told = Some(turn);
                        tracing::debug!("glass: there after {} ms", since.elapsed().as_millis());
                        shown(turn);
                    }
                }
            }
            if draw {
                if still >= STILL {
                    c.set_fps(FPS);
                }
                still = 0;
            } else if came {
                still = still.saturating_add(1);
                if still == STILL {
                    c.set_fps(FPS_STILL);
                }
            }
        }
        // Until the next frame, message or move; now and then to look around.
        let wait = if at.is_some() && capture.is_none() {
            SHOWN_FOR
        } else {
            LOOK
        };
        // SAFETY: waits on two live events and pumps this thread's messages
        // (the hook's calls arrive that way).
        unsafe {
            MsgWaitForMultipleObjects(
                Some(&[wake.0.0, ready.0.0]),
                false,
                wait.as_millis() as u32,
                QS_ALLINPUT,
            );
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }
}

/// Gives back graphics memory while there's nothing to capture.
fn trim(gpu: &Gpu) {
    // SAFETY: a hint to the driver.
    unsafe {
        if let Ok(d) = gpu.d3d.cast::<IDXGIDevice3>() {
            d.Trim();
        }
    }
}

fn show(
    gpu: &Gpu,
    painter: &mut draw::Painter,
    pane: &mut Pane,
    job: &draw::Job,
    place: &Place,
) -> Result<()> {
    // As large as the window: a part that grows and shrinks keeps it.
    let size = place.room;
    let fresh = pane.chain.as_ref().is_none_or(|(_, s)| *s != size);
    if fresh {
        pane.chain = Some((swapchain(&gpu.d3d, size.0, size.1)?, size));
    }
    let Some((chain, _)) = &pane.chain else {
        return Ok(());
    };
    // SAFETY: the swap chain's own back buffer; the visual keeps the chain.
    unsafe {
        let back: ID3D11Texture2D = chain.GetBuffer(0)?;
        painter.draw(job, &back)?;
        chain.Present(0, DXGI_PRESENT(0)).ok()?;
        if fresh || pane.at != Some(place.offset) {
            pane.visual.SetOffsetX2(place.offset.0 as f32)?;
            pane.visual.SetOffsetY2(place.offset.1 as f32)?;
            pane.visual.SetContent(chain)?;
            pane.dcomp.Commit()?;
            pane.at = Some(place.offset);
        }
    }
    Ok(())
}

/// Draws the glass over a given picture, without any window or capture: for
/// looking at it and for tests. RGBA in, premultiplied RGBA out.
pub fn render(
    picture: &[u8],
    picture_size: (u32, u32),
    at: (i32, i32),
    size: (u32, u32),
    look: GlassLook,
    flat_top: bool,
    scale: f32,
) -> std::result::Result<Vec<u8>, String> {
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    let go = || -> Result<Vec<u8>> {
        let gpu = Gpu::new()?;
        let mut painter = draw::Painter::new(&gpu.d3d)?;
        let bgra: Vec<u8> = picture
            .chunks_exact(4)
            .flat_map(|p| [p[2], p[1], p[0], p[3]])
            .collect();
        let make = |(w, h): (u32, u32), data: Option<&[u8]>, usage, bind, cpu| {
            let init = data.map(|d| D3D11_SUBRESOURCE_DATA {
                pSysMem: d.as_ptr().cast(),
                SysMemPitch: w * 4,
                SysMemSlicePitch: 0,
            });
            let mut tex = None;
            // SAFETY: the data covers w * h pixels (checked by the caller).
            unsafe {
                gpu.d3d.CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: w,
                        Height: h,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: usage,
                        BindFlags: bind,
                        CPUAccessFlags: cpu,
                        MiscFlags: 0,
                    },
                    init.as_ref().map(|i| i as *const _),
                    Some(&mut tex),
                )?;
            }
            Ok::<_, windows::core::Error>(tex.expect("texture"))
        };
        let both = (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32;
        let screen = make(picture_size, Some(&bgra), D3D11_USAGE_DEFAULT, both, 0)?;
        let out = make(size, None, D3D11_USAGE_DEFAULT, both, 0)?;
        let read = make(
            size,
            None,
            D3D11_USAGE_STAGING,
            0,
            D3D11_CPU_ACCESS_READ.0 as u32,
        )?;
        painter.draw(
            &draw::Job {
                screen: &screen,
                at,
                size,
                look: &look,
                scale,
                flat_top,
            },
            &out,
        )?;
        let mut rgba = Vec::with_capacity((size.0 * size.1 * 4) as usize);
        // SAFETY: maps our own staging texture and reads its rows.
        unsafe {
            let cx = gpu.d3d.GetImmediateContext()?;
            cx.CopyResource(&read, &out);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            cx.Map(&read, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            for y in 0..size.1 {
                let row = std::slice::from_raw_parts(
                    (m.pData as *const u8).add((y * m.RowPitch) as usize),
                    (size.0 * 4) as usize,
                );
                rgba.extend(row.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]));
            }
            cx.Unmap(&read, 0);
        }
        Ok(rgba)
    };
    if picture.len() != (picture_size.0 * picture_size.1 * 4) as usize || size.0 * size.1 == 0 {
        return Err("sizes don't match".into());
    }
    go().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: GlassLook = GlassLook {
        radius: 28.0,
        bend: 40.0,
        band: 28.0,
        blur: 4.0,
        saturation: 1.0,
    };

    #[test]
    fn only_changes_near_the_glass_count() {
        let (at, size) = ((100, 100), (400, 200));
        assert!(touches(&[[450, 250, 10, 10]], at, size, 20));
        // The edge glow at the screen's rim, far from the window.
        assert!(!touches(
            &[[0, 0, 2560, 60], [0, 0, 60, 1440]],
            at,
            size,
            20
        ));
        // Within the blur's reach.
        assert!(touches(&[[0, 0, 85, 1440]], at, size, 20));
        assert!(!touches(&[], at, size, 20));
    }

    #[test]
    fn a_part_stays_inside_its_window() {
        assert_eq!(inside([55, 0, 610, 186], 720, 480), Some([55, 0, 610, 186]));
        assert_eq!(
            inside([-10, 400, 50, 200], 720, 480),
            Some([0, 400, 40, 80])
        );
        assert_eq!(inside([10, 10, 0, 5], 720, 480), None);
        assert_eq!(inside([800, 0, 50, 50], 720, 480), None);
    }

    #[test]
    fn joined_to_the_top_edge_it_has_no_rim_up_there() {
        // Top half dark, bottom half bright.
        let (w, h) = (300u32, 300u32);
        let picture: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                let v = if i / w < 20 { 20 } else { 220 };
                [v, v, v, 255]
            })
            .collect();
        let draw = |flat| render(&picture, (w, h), (50, 0), (200, 120), LOOK, flat, 1.0);
        let (Ok(flat), Ok(round)) = (draw(true), draw(false)) else {
            eprintln!("no graphics here");
            return;
        };
        let px = |out: &[u8], x: u32, y: u32| out[((y * 200 + x) * 4) as usize..][..4].to_vec();
        // Its top corners are filled and show what's right behind them...
        assert_eq!(px(&flat, 1, 1)[3], 255);
        assert!(px(&flat, 100, 2)[0] < 60, "{:?}", px(&flat, 100, 2));
        // ...where a floating one is cut round and bends light in.
        assert_eq!(px(&round, 1, 1)[3], 0);
        assert!(px(&round, 100, 2)[0] > 150);
        // The bottom corners are round in both.
        assert_eq!(px(&flat, 0, 119)[3], 0);
    }

    #[test]
    fn the_rim_bends_and_the_middle_doesnt() {
        // Left half dark, right half bright, the border at x = 200.
        let (w, h) = (400u32, 300u32);
        let picture: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                let v = if i % w < 200 { 20 } else { 220 };
                [v, v, v, 255]
            })
            .collect();
        // The glass begins 10 px left of the border: its rim (28 px) covers it.
        let Ok(out) = render(&picture, (w, h), (190, 50), (200, 200), LOOK, false, 1.0) else {
            eprintln!("no graphics here");
            return;
        };
        let px = |x: u32, y: u32| &out[((y * 200 + x) * 4) as usize..][..4];
        // Outside the round corner: nothing. In the middle: as it is.
        assert_eq!(px(0, 0), [0, 0, 0, 0]);
        assert!(px(100, 100)[0].abs_diff(220) <= 2 && px(100, 100)[3] == 255);
        // At the rim, light from further inside shows, not the dark behind it.
        assert!(px(2, 100)[1] > 150, "{:?}", px(2, 100));
    }
}
