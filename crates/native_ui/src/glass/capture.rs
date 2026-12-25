//! The picture of one screen without our own window in it.
//!
//! Windows can leave a window out of just this one capture (screenshots,
//! recordings and calls still show it). Where it can't, there is no liquid
//! glass: the window would see itself.
//!
//! The way in was learned from Lyricod
//! (https://github.com/Indarkdust/Lyricod-App), by duuuck, Apache License 2.0;
//! written new in Rust, changed.

use std::time::{Duration, Instant};

use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::UI::WindowId;
use windows::Win32::Foundation::{E_NOINTERFACE, HANDLE, HWND};
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::Threading::SetEvent;
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{GUID, HRESULT, IUnknown, Interface, Result, factory};
use windows_collections::IIterable;

/// Windows.Graphics.Capture.IDisplayGraphicsCaptureSession (not in the bindings yet).
const DISPLAY_SESSION: GUID = GUID::from_u128(0xBB91F61B_218A_587D_8580_2701A74C0525);
/// Windows.Graphics.Capture.IDirect3D11CaptureFrame3.
const FRAME_3: GUID = GUID::from_u128(0x71616DC8_FEA5_5741_A3D8_591ACC39A9EE);
/// Where a frame doesn't say which setup made it: skip this long after leaving
/// our window out.
const SETTLE: Duration = Duration::from_millis(300);

/// The object behind another interface that the bindings don't know.
fn query(object: &IUnknown, iid: &GUID) -> Option<IUnknown> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: QueryInterface with an out pointer we own; released by IUnknown.
    unsafe {
        object.query(iid, &mut raw).ok().ok()?;
        (!raw.is_null()).then(|| IUnknown::from_raw(raw))
    }
}

/// Method `slot` of a COM object's table.
///
/// # Safety
/// `F` must be that method's real signature.
unsafe fn method<F: Copy>(object: &IUnknown, slot: usize) -> F {
    unsafe {
        let table = *(object.as_raw() as *const *const *const std::ffi::c_void);
        std::mem::transmute_copy(&*table.add(slot))
    }
}

/// Leaves `hwnd` out of the session; returns the setup number frames made
/// that way carry.
fn leave_out(session: &GraphicsCaptureSession, hwnd: HWND) -> Result<u64> {
    let display = query(&session.cast()?, &DISPLAY_SESSION).ok_or(E_NOINTERFACE)?;
    let windows: IIterable<WindowId> = vec![WindowId {
        Value: hwnd.0 as usize as u64,
    }]
    .into();
    let mut setup = 0u64;
    type Set = unsafe extern "system" fn(
        *mut std::ffi::c_void,
        *mut std::ffi::c_void,
        *mut u64,
    ) -> HRESULT;
    // SAFETY: IInspectable has 6 methods, SetWindowExclusionList is the first after.
    unsafe {
        let set: Set = method(&display, 6);
        set(display.as_raw(), windows.as_raw(), &mut setup).ok()?;
    }
    Ok(setup)
}

fn setup_of(frame: &Direct3D11CaptureFrame) -> Option<u64> {
    let f3 = query(&frame.cast().ok()?, &FRAME_3)?;
    let mut setup = 0u64;
    type Get = unsafe extern "system" fn(*mut std::ffi::c_void, *mut u64) -> HRESULT;
    // SAFETY: get_ConfigurationIteration is the first method after IInspectable's.
    unsafe {
        let get: Get = method(&f3, 6);
        get(f3.as_raw(), &mut setup).ok().ok()?;
    }
    Some(setup)
}

/// The screen as last captured. Dropping it gives the buffer back to Windows.
pub(super) struct Shot {
    frame: Direct3D11CaptureFrame,
    pub tex: ID3D11Texture2D,
}

impl Drop for Shot {
    fn drop(&mut self) {
        let _ = self.frame.Close();
    }
}

pub(super) struct Capture {
    device: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    size: SizeInt32,
    /// Frames from this setup on don't show our window.
    clean_from: u64,
    started: Instant,
    pub shot: Option<Shot>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.shot = None;
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

/// What changed on the screen since the last look: x, y, w, h.
pub(super) type Changes = Vec<[i32; 4]>;

impl Capture {
    /// Starts on `monitor`, leaving `hwnd` (already on screen) out. `ready` is
    /// signalled for every new frame, `fps` times a second at most.
    pub fn start(
        d3d: &ID3D11Device,
        monitor: HMONITOR,
        hwnd: HWND,
        ready: HANDLE,
        fps: u32,
    ) -> Result<Self> {
        let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        // SAFETY: a monitor handle and D3D device that are alive for the calls.
        let (item, device) = unsafe {
            let item: GraphicsCaptureItem = interop.CreateForMonitor(monitor)?;
            let device: IDirect3DDevice =
                CreateDirect3D11DeviceFromDXGIDevice(&d3d.cast::<IDXGIDevice>()?)?.cast()?;
            (item, device)
        };
        let size = item.Size()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &device,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            size,
        )?;
        let signal = ready.0 as usize;
        pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
            // SAFETY: the event outlives the pool (the glass thread closes the
            // pool first); a late signal on a closed handle only fails.
            unsafe { SetEvent(HANDLE(signal as *mut _)) }
        }))?;
        let session = pool.CreateCaptureSession(&item)?;
        // From here on, dropping `me` closes both.
        let mut me = Self {
            device,
            pool,
            session,
            size,
            clean_from: 0,
            started: Instant::now(),
            shot: None,
        };
        // Can our window be left out at all? Asked before anything is captured.
        if query(&me.session.cast()?, &DISPLAY_SESSION).is_none() {
            return Err(E_NOINTERFACE.into());
        }
        // A yellow frame around the screen would be worse than no glass.
        me.session.SetIsBorderRequired(false)?;
        me.session.SetIsCursorCaptureEnabled(false)?;
        me.session.SetMinUpdateInterval(TimeSpan {
            Duration: 10_000_000 / fps.max(1) as i64,
        })?;
        me.session
            .SetDirtyRegionMode(GraphicsCaptureDirtyRegionMode::ReportOnly)?;
        me.session.StartCapture()?;
        me.clean_from = leave_out(&me.session, hwnd)?;
        me.started = Instant::now();
        Ok(me)
    }

    pub fn set_fps(&self, fps: u32) {
        let _ = self.session.SetMinUpdateInterval(TimeSpan {
            Duration: 10_000_000 / fps.max(1) as i64,
        });
    }

    /// Takes the newest frame. `None`: nothing new to draw from.
    pub fn take(&mut self) -> Result<Option<Changes>> {
        let mut changes = Changes::new();
        let mut fresh = false;
        while let Ok(frame) = self.pool.TryGetNextFrame() {
            let size = frame.ContentSize()?;
            if size != self.size {
                // The screen's resolution changed.
                let _ = frame.Close();
                self.shot = None;
                self.size = size;
                self.pool.Recreate(
                    &self.device,
                    DirectXPixelFormat::B8G8R8A8UIntNormalized,
                    2,
                    size,
                )?;
                return Ok(None);
            }
            let clean = match setup_of(&frame) {
                Some(setup) => setup >= self.clean_from,
                None => self.started.elapsed() > SETTLE,
            };
            if !clean {
                let _ = frame.Close();
                continue;
            }
            if self.shot.is_none() {
                changes.push([0, 0, size.Width, size.Height]);
            } else {
                for r in frame.DirtyRegions()? {
                    changes.push([r.X, r.Y, r.Width, r.Height]);
                }
            }
            // SAFETY: the surface's own texture, alive as long as the frame.
            let tex = unsafe {
                frame
                    .Surface()?
                    .cast::<IDirect3DDxgiInterfaceAccess>()?
                    .GetInterface()?
            };
            self.shot = None; // give the old one back first
            self.shot = Some(Shot { frame, tex });
            fresh = true;
        }
        Ok(fresh.then_some(changes))
    }
}
