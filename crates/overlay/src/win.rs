//! Windows backend: winit event loop on its own thread + wgpu (DX12 / DirectComposition).

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::platform::windows::{EventLoopBuilderExtWindows, WindowAttributesExtWindows};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowId, WindowLevel};

use crate::{Error, MonitorInfo, MonitorSelection, OverlayConfig, Result};

mod light;
mod season;
pub(crate) mod stack;
mod vine;

pub(crate) enum Cmd {
    Palette(Vec<[u8; 3]>),
    ScreenPalettes(Vec<(String, Vec<[u8; 3]>)>),
    Playing(bool),
    Energy(f32),
    Config(Box<OverlayConfig>),
    LightShape(crate::LightShape),
    Light(Option<crate::LightCue>),
    VolumeLight(f32, [[u8; 3]; 2]),
    Shutdown,
}

pub(crate) struct Handle {
    proxy: EventLoopProxy<Cmd>,
    monitors: Arc<Mutex<Vec<MonitorInfo>>>,
    thread: Option<JoinHandle<()>>,
}

impl Handle {
    pub(crate) fn spawn(config: OverlayConfig) -> Result<Self> {
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let monitors = Arc::new(Mutex::new(Vec::new()));
        let shared = monitors.clone();
        let thread = std::thread::Builder::new()
            .name("glowtune-overlay".into())
            .spawn(move || {
                let event_loop = match EventLoop::<Cmd>::with_user_event()
                    .with_any_thread(true)
                    .build()
                {
                    Ok(el) => el,
                    Err(e) => {
                        let _ = ready_tx.send(Err(Error::Window(e.to_string())));
                        return;
                    }
                };
                let gfx = match Gfx::new() {
                    Ok(g) => g,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                let _ = ready_tx.send(Ok(event_loop.create_proxy()));
                event_loop.set_control_flow(ControlFlow::Wait);
                let mut app = App::new(gfx, config, shared);
                if let Err(e) = event_loop.run_app(&mut app) {
                    tracing::error!("overlay event loop failed: {e}");
                }
            })
            .map_err(|e| Error::Thread(e.to_string()))?;

        match ready_rx.recv() {
            Ok(Ok(proxy)) => Ok(Self {
                proxy,
                monitors,
                thread: Some(thread),
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => Err(Error::Thread("overlay thread exited during startup".into())),
        }
    }

    pub(crate) fn send(&self, cmd: Cmd) {
        let _ = self.proxy.send_event(cmd);
    }

    pub(crate) fn monitors(&self) -> Vec<MonitorInfo> {
        self.monitors.lock().map(|m| m.clone()).unwrap_or_default()
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if self.proxy.send_event(Cmd::Shutdown).is_ok()
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
    }
}

// ───────────────────────────── GPU ─────────────────────────────

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    rect: [f32; 4],
    screen: [f32; 4],
    anim: [f32; 4],
    mixing: [f32; 4],
    effects: [f32; 4],
    particles: [f32; 4],
    from_colors: [[f32; 4]; 5],
    to_colors: [[f32; 4]; 5],
}

struct Gfx {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    shader: wgpu::ShaderModule,
    /// Built lazily once the first surface tells us its format.
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    /// The Roses glow's pictures; only there while it's on.
    vine: Option<vine::Kit>,
    /// The Christmas or Halloween glow's; only there while it's on.
    season: Option<season::Kit>,
}

impl Gfx {
    fn new() -> Result<Self> {
        // DX12 + DirectComposition is the only path with per-pixel transparency
        // here (Vulkan swapchains on Windows only offer Opaque).
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::DX12;
        desc.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        let instance = wgpu::Instance::new(desc);

        // Render on the GPU that drives the displays (avoids cross-GPU copies).
        // GLOWTUNE_GPU=low forces the integrated GPU, for measuring.
        let power_preference = match std::env::var("GLOWTUNE_GPU").as_deref() {
            Ok("low") => wgpu::PowerPreference::LowPower,
            _ => wgpu::PowerPreference::HighPerformance,
        };
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| Error::Gpu(e.to_string()))?;
        let info = adapter.get_info();
        tracing::info!("overlay GPU: {} ({:?})", info.name, info.backend);

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("glowtune-overlay"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|e| Error::Gpu(e.to_string()))?;

        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glow-uniforms"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glow.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("glow.wgsl").into()),
        });
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            layout,
            shader,
            pipeline: None,
            vine: None,
            season: None,
        })
    }

    fn pipeline(&mut self, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
        if self.pipeline.as_ref().is_none_or(|(f, _)| *f != format) {
            self.pipeline = Some((format, self.make_pipeline("glow", &self.shader, format)));
        }
        &self.pipeline.as_ref().expect("pipeline just built").1
    }

    /// A screen's rose vine, for its `strips` windows.
    fn plant(
        &mut self,
        plan: &vine::Plan,
        format: wgpu::TextureFormat,
        strips: usize,
    ) -> Option<vine::Vine> {
        if self.vine.is_none() {
            match vine::Kit::new(self, format) {
                Ok(kit) => self.vine = Some(kit),
                Err(e) => tracing::error!("rose vine: {e}"),
            }
        }
        let kit = self.vine.as_ref()?;
        Some(vine::Vine::new(self, kit, plan, strips))
    }

    /// A screen's Christmas garland or Halloween branches.
    fn decorate(
        &mut self,
        plan: season::Plan,
        format: wgpu::TextureFormat,
        strips: usize,
    ) -> Option<season::Garland> {
        if self.season.is_none() {
            match season::Kit::new(self, plan.season, format) {
                Ok(kit) => self.season = Some(kit),
                Err(e) => tracing::error!("{:?} glow: {e}", plan.season),
            }
        }
        let kit = self.season.as_ref()?;
        Some(season::Garland::new(self, kit, plan, strips))
    }

    /// A shader that fills a strip window (`vs` + `fs`, one uniform buffer).
    fn make_pipeline(
        &self,
        label: &str,
        shader: &wgpu::ShaderModule,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(&self.layout)],
                immediate_size: 0,
            });
        self.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("fs"),
                    // No blending: the shader writes final premultiplied pixels.
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
    }
}

/// Draws one frame into a strip window. False if its surface had to be set up
/// again (a display change): nothing was drawn.
fn draw_strip(gfx: &Gfx, s: &Strip, pipeline: &wgpu::RenderPipeline, uniforms: &[u8]) -> bool {
    draw_strip_with(gfx, s, pipeline, uniforms, |_| {})
}

/// The same, with something more drawn `over` it.
fn draw_strip_with(
    gfx: &Gfx,
    s: &Strip,
    pipeline: &wgpu::RenderPipeline,
    uniforms: &[u8],
    over: impl FnOnce(&mut wgpu::RenderPass<'_>),
) -> bool {
    gfx.queue.write_buffer(&s.uniforms, 0, uniforms);
    let frame = match s.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
        wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
            s.surface.configure(&gfx.device, &s.config);
            return false;
        }
        other => {
            tracing::debug!("skipping frame: {other:?}");
            return true;
        }
    };
    let view = frame.texture.create_view(&Default::default());
    let mut enc = gfx.device.create_command_encoder(&Default::default());
    paint(&mut enc, &view, pipeline, &s.bind_group, over);
    gfx.queue.submit([enc.finish()]);
    gfx.queue.present(frame);
    true
}

/// The glow on a clear background, then what goes `over` it.
fn paint(
    enc: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    uniforms: &wgpu::BindGroup,
    over: impl FnOnce(&mut wgpu::RenderPass<'_>),
) {
    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("strip"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, uniforms, &[]);
    pass.draw(0..3, 0..1);
    over(&mut pass);
}

// ───────────────────────────── Strips ─────────────────────────────

#[derive(Clone, Copy, Debug)]
enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

struct Strip {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// Strip rectangle in monitor space (physical px).
    rect: [f32; 4],
}

struct MonitorGlow {
    info: MonitorInfo,
    strips: Vec<Strip>,
    look: Look,
    vine: Option<vine::Vine>,
    garland: Option<season::Garland>,
    /// A fullscreen app or game is in front on this screen: don't draw.
    covered: bool,
}

/// What the strips are built for; another look needs new ones.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    thickness_px: f32,
    radius_px: f32,
    /// What grows round the screen over the light.
    grows: Option<Grows>,
}

/// A glow made of pictures. It would cover the taskbar's icons, so it stays
/// behind the taskbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grows {
    Roses,
    /// With the taskbar's share of the lower edge (px): things stand on it.
    Season(season::Season, u32),
}

impl Grows {
    fn of(effect: crate::GlowEffect, info: &MonitorInfo) -> Option<Self> {
        let season = match effect {
            crate::GlowEffect::Roses => return Some(Self::Roses),
            crate::GlowEffect::Christmas => season::Season::Christmas,
            crate::GlowEffect::Halloween => season::Season::Halloween,
            _ => return None,
        };
        Some(Self::Season(season, stack::bar_below(info.position)))
    }
}

impl Look {
    fn of(config: &OverlayConfig, info: &MonitorInfo) -> Self {
        let grows = Grows::of(config.effect, info);
        Self {
            thickness_px: if grows.is_some() {
                vine::light_depth(info.size, config.thickness)
            } else {
                config.thickness * info.scale as f32
            },
            radius_px: config.corner_radius * info.scale as f32,
            grows,
        }
    }
}

fn monitor_info(
    m: &winit::monitor::MonitorHandle,
    primary: Option<&winit::monitor::MonitorHandle>,
) -> MonitorInfo {
    let pos = m.position();
    let size = m.size();
    MonitorInfo {
        name: m.name().unwrap_or_default(),
        primary: primary.is_some_and(|p| p == m),
        position: (pos.x, pos.y),
        size: (size.width, size.height),
        scale: m.scale_factor(),
    }
}

/// Strip depth must hold every formation (the shader caps depth at × 1.51).
fn strip_depth(thickness_px: f32) -> u32 {
    (thickness_px * 1.52).ceil() as u32 + 2
}

fn strip_rects(size: (u32, u32), depth: u32) -> Vec<(Edge, [u32; 4])> {
    let (w, h) = size;
    let d = depth.min(h / 2).min(w / 2);
    vec![
        (Edge::Top, [0, 0, w, d]),
        (Edge::Bottom, [0, h - d, w, d]),
        (Edge::Left, [0, d, d, h - 2 * d]),
        (Edge::Right, [w - d, d, d, h - 2 * d]),
    ]
}

fn create_strip(
    event_loop: &ActiveEventLoop,
    gfx: &mut Gfx,
    monitor: &MonitorInfo,
    edge: Edge,
    [x, y, w, h]: [u32; 4],
) -> Result<Strip> {
    let attrs = Window::default_attributes()
        .with_title("Glowtune glow")
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_visible(false)
        .with_active(false)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_position(PhysicalPosition::new(
            monitor.position.0 + x as i32,
            monitor.position.1 + y as i32,
        ))
        .with_inner_size(PhysicalSize::new(w, h))
        .with_skip_taskbar(true)
        .with_no_redirection_bitmap(true)
        .with_undecorated_shadow(false)
        .with_drag_and_drop(false)
        .with_class_name("GlowtuneGlowStrip");
    let window = Arc::new(
        event_loop
            .create_window(attrs)
            .map_err(|e| Error::Window(e.to_string()))?,
    );
    window
        .set_cursor_hittest(false)
        .map_err(|e| Error::Window(e.to_string()))?;
    hide_from_switchers(&window);

    let surface = gfx
        .instance
        .create_surface(window.clone())
        .map_err(|e| Error::Gpu(e.to_string()))?;
    let caps = surface.get_capabilities(&gfx.adapter);
    // Non-sRGB 8-bit format: the shader writes gamma-space premultiplied
    // values itself. (sRGB formats would encode color but not alpha.)
    let format = [
        wgpu::TextureFormat::Bgra8Unorm,
        wgpu::TextureFormat::Rgba8Unorm,
    ]
    .into_iter()
    .find(|f| caps.formats.contains(f))
    .ok_or_else(|| {
        Error::Gpu(format!(
            "no 8-bit unorm surface format in {:?}",
            caps.formats
        ))
    })?;
    if !caps
        .alpha_modes
        .contains(&wgpu::CompositeAlphaMode::PreMultiplied)
    {
        return Err(Error::Gpu(format!(
            "no transparent surface support ({:?})",
            caps.alpha_modes
        )));
    }
    // Mailbox/Immediate never block, so eight windows can present in one frame.
    let present_mode = [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Immediate]
        .into_iter()
        .find(|m| caps.present_modes.contains(m))
        .unwrap_or(wgpu::PresentMode::Fifo);
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        color_space: Default::default(),
        width: w.max(1),
        height: h.max(1),
        present_mode,
        desired_maximum_frame_latency: 1,
        alpha_mode: wgpu::CompositeAlphaMode::PreMultiplied,
        view_formats: vec![],
    };
    surface.configure(&gfx.device, &config);
    gfx.pipeline(format);

    let uniforms = gfx.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("glow-uniforms"),
        size: std::mem::size_of::<Uniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind_group = gfx.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("glow-uniforms"),
        layout: &gfx.layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniforms.as_entire_binding(),
        }],
    });
    tracing::debug!("strip {edge:?} on {} at {x},{y} {w}x{h}", monitor.name);
    Ok(Strip {
        window,
        surface,
        config,
        uniforms,
        bind_group,
        rect: [x as f32, y as f32, w as f32, h as f32],
    })
}

fn hwnd_of(window: &Window) -> Option<windows::Win32::Foundation::HWND> {
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::Win32(h) = handle.as_raw() else {
        return None;
    };
    Some(windows::Win32::Foundation::HWND(h.hwnd.get() as *mut _))
}

/// winit's skip_taskbar only hides the taskbar button. Tool windows are also
/// left out of Alt-Tab and Task View; NOACTIVATE means they never take focus.
fn hide_from_switchers(window: &Window) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW,
    };
    let Some(hwnd) = hwnd_of(window) else { return };
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let ex = (ex | WS_EX_TOOLWINDOW.0 as isize | WS_EX_NOACTIVATE.0 as isize)
            & !(WS_EX_APPWINDOW.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
    }
}

/// Shows/hides without going through winit: winit recomputes (and resets) the
/// extended styles on every visibility change, which would undo
/// `hide_from_switchers`. SW_SHOWNOACTIVATE never steals focus.
fn show_strip(window: &Window, show: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow};
    let Some(hwnd) = hwnd_of(window) else { return };
    unsafe {
        let _ = ShowWindow(hwnd, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
}

/// Top-left of the monitor where the foreground window covers the whole
/// screen (a borderless game, fullscreen video...), if any. The desktop and
/// taskbar don't count.
pub(crate) fn fullscreen_monitor_origin() -> Option<(i32, i32)> {
    // SAFETY: a read-only query.
    fullscreen_origin_of(unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() })
}

/// The same, for any window.
fn fullscreen_origin_of(fg: windows::Win32::Foundation::HWND) -> Option<(i32, i32)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetDesktopWindow, GetShellWindow, GetWindowRect, GetWindowThreadProcessId,
    };
    unsafe {
        if fg.is_invalid() || fg == GetDesktopWindow() || fg == GetShellWindow() {
            return None;
        }
        // Our own full-screen desktop scene is not a game.
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == std::process::id() {
            return None;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(fg, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(fg, &mut r).ok()?;
        let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONULL);
        if monitor.is_invalid() {
            return None;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        let m = info.rcMonitor;
        let covers =
            r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        covers.then_some((m.left, m.top))
    }
}

/// The full-screen window in front, if any, and its screen.
pub(crate) fn fullscreen_front() -> Option<(isize, (i32, i32))> {
    // SAFETY: a read-only query.
    let front = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    fullscreen_origin_of(front).map(|origin| (front.0 as isize, origin))
}

/// A full-screen window that lost the focus still fills `screen`, and nothing
/// was opened over it there: the focus went to another screen, to the desktop
/// or to the taskbar.
pub(crate) fn still_fills(window: isize, screen: (i32, i32)) -> bool {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, IsIconic,
        IsWindowVisible, IsZoomed, WS_CAPTION,
    };
    let hwnd = windows::Win32::Foundation::HWND(window as *mut _);
    // SAFETY: read-only queries; a closed window just answers "no".
    unsafe {
        // A maximized window with a title bar also fills a screen without a
        // taskbar, but that's ordinary work, not a game or a video.
        let caption = WS_CAPTION.0 as isize;
        let maximized =
            IsZoomed(hwnd).as_bool() && GetWindowLongPtrW(hwnd, GWL_STYLE) & caption == caption;
        // On another virtual desktop it still counts as visible, but isn't.
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        if !IsWindowVisible(hwnd).as_bool()
            || IsIconic(hwnd).as_bool()
            || maximized
            || cloaked != 0
            || fullscreen_origin_of(hwnd) != Some(screen)
        {
            return false;
        }
        let front = GetForegroundWindow();
        if front.is_invalid() || front == hwnd {
            return true;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(front, &mut class).max(0) as usize;
        if matches!(
            String::from_utf16_lossy(&class[..n]).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return true;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        !(GetMonitorInfoW(MonitorFromWindow(front, MONITOR_DEFAULTTONULL), &mut info).as_bool()
            && (info.rcMonitor.left, info.rcMonitor.top) == screen)
    }
}

// ───────────────────────────── Animation state ─────────────────────────────

const FADE_IN_TAU: f32 = 0.22;
const FADE_OUT_TAU: f32 = 0.5;
const PALETTE_CROSSFADE: Duration = Duration::from_millis(1600);
const MONITOR_RECHECK: Duration = Duration::from_secs(2);
/// How often to check for a fullscreen app while the glow is visible.
const FULLSCREEN_RECHECK: Duration = Duration::from_millis(500);
/// How often the strips put themselves back on top while shown. Windows can
/// push a topmost window under ordinary ones (it keeps the flag but sinks in
/// the stack), and then the glow is only seen through the taskbar.
const RAISE_EVERY: Duration = Duration::from_secs(2);
/// How often to look where the taskbars are (only with a glow that grows).
const BARS_EVERY: Duration = Duration::from_millis(250);
/// See `crate::lit`.
pub(crate) static LIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// After this long without light, the GPU device is released entirely (the
/// next play recreates it behind the fade-in). `GLOWTUNE_DEEP_SLEEP_SECS` overrides.
fn deep_sleep_after() -> Duration {
    let secs = std::env::var("GLOWTUNE_DEEP_SLEEP_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(45);
    Duration::from_secs(secs)
}

fn to_linear(c: [u8; 3]) -> [f32; 4] {
    let f = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    [f(c[0]), f(c[1]), f(c[2]), 1.0]
}

#[derive(Clone)]
struct Palette {
    colors: [[f32; 4]; 5],
    count: usize,
}

/// A screen's own colours (each screen its own scene look), crossfading like
/// the shared ones. Kept by monitor name in `App`, so it outlives the strips
/// rebuilt on a display change.
struct ScreenPalette {
    srgb: Vec<[u8; 3]>,
    from: Palette,
    to: Palette,
    start: Instant,
}

impl Palette {
    fn new(srgb: &[[u8; 3]]) -> Self {
        let mut colors = [[0.0; 4]; 5];
        let srgb: Vec<[u8; 3]> = if srgb.is_empty() {
            vec![[139, 124, 255], [92, 160, 255]]
        } else {
            srgb.to_vec()
        };
        for (slot, c) in colors.iter_mut().zip(&srgb) {
            *slot = to_linear(*c);
        }
        Self {
            colors,
            count: srgb.len().min(5),
        }
    }
}

struct App {
    /// `None` while in deep sleep (GPU fully released).
    gfx: Option<Gfx>,
    /// When the glow last went dark; drives the deep-sleep timer.
    dark_since: Option<Instant>,
    config: OverlayConfig,
    shared_monitors: Arc<Mutex<Vec<MonitorInfo>>>,
    monitors: Vec<MonitorGlow>,
    monitors_checked: Option<Instant>,
    fullscreen_checked: Option<Instant>,
    raised_at: Option<Instant>,
    /// The taskbars as last seen (only with a glow that grows).
    bars: Vec<stack::Taskbar>,
    bars_checked: Option<Instant>,

    start: Instant,
    last_tick: Instant,
    next_frame: Instant,
    playing: bool,
    fade: f32,
    energy: f32,
    target_energy: f32,
    drift: f32,
    /// How far the vine, garland or branches have grown, 0..1.
    grown: f32,
    from: Palette,
    to: Palette,
    crossfade_start: Instant,
    /// Screens with their own colours (by monitor name); the rest use `from`/`to`.
    screens: std::collections::HashMap<String, ScreenPalette>,
    shown: bool,
    /// The notch's light, on its own clock.
    light: light::Light,
}

impl App {
    fn new(gfx: Gfx, config: OverlayConfig, shared_monitors: Arc<Mutex<Vec<MonitorInfo>>>) -> Self {
        let now = Instant::now();
        let fallback = Palette::new(&[]);
        Self {
            gfx: Some(gfx),
            dark_since: Some(now),
            config,
            shared_monitors,
            monitors: Vec::new(),
            monitors_checked: None,
            fullscreen_checked: None,
            raised_at: None,
            bars: Vec::new(),
            bars_checked: None,
            start: now,
            last_tick: now,
            next_frame: now,
            playing: false,
            fade: 0.0,
            energy: 0.0,
            target_energy: 0.0,
            drift: 0.0,
            grown: 0.0,
            from: fallback.clone(),
            to: fallback,
            crossfade_start: now - PALETTE_CROSSFADE,
            screens: std::collections::HashMap::new(),
            shown: false,
            light: light::Light::default(),
        }
    }

    fn wants_light(&self) -> bool {
        self.playing && self.config.enabled
    }

    fn animating(&self) -> bool {
        self.wants_light() || self.fade > 0.0
    }

    /// The GPU device, made again if it was released. False: none to be had.
    fn wake_gpu(&mut self) -> bool {
        if self.gfx.is_none() {
            match Gfx::new() {
                Ok(gfx) => {
                    self.gfx = Some(gfx);
                    self.monitors_checked = None;
                }
                Err(e) => {
                    tracing::error!("glow GPU unavailable: {e}");
                    return false;
                }
            }
        }
        true
    }

    /// (Re)builds the strip windows if the monitor layout or glow size changed.
    fn sync_monitors(&mut self, event_loop: &ActiveEventLoop) {
        self.monitors_checked = Some(Instant::now());
        let primary = event_loop.primary_monitor();
        let all: Vec<MonitorInfo> = event_loop
            .available_monitors()
            .map(|m| monitor_info(&m, primary.as_ref()))
            .collect();
        if let Ok(mut shared) = self.shared_monitors.lock() {
            shared.clone_from(&all);
        }

        let wanted: Vec<&MonitorInfo> = all
            .iter()
            .filter(|m| match &self.config.monitors {
                MonitorSelection::All => true,
                MonitorSelection::Primary => m.primary,
                MonitorSelection::Only(names) => names.contains(&m.name),
            })
            .collect();

        let same = wanted.len() == self.monitors.len()
            && wanted
                .iter()
                .zip(&self.monitors)
                .all(|(w, have)| **w == have.info && have.look == Look::of(&self.config, w));
        if same {
            return;
        }

        tracing::info!("building glow for {} monitor(s)", wanted.len());
        self.fullscreen_checked = None; // re-check before the new strips show
        self.monitors.clear(); // drops old windows + surfaces
        let Some(gfx) = self.gfx.as_mut() else { return };
        gfx.vine = None;
        gfx.season = None;
        for info in wanted {
            let look = Look::of(&self.config, info);
            let plan = (look.grows == Some(Grows::Roses)).then(|| vine::plan(info.size));
            let dress = match look.grows {
                Some(Grows::Season(season, bar)) => Some(season::plan(
                    season,
                    season::Screen {
                        size: info.size,
                        scale: info.scale,
                        bar,
                    },
                )),
                _ => None,
            };
            let mut depth = strip_depth(look.thickness_px);
            if let Some(plan) = &plan {
                depth = depth.max(plan.reach(info.size).ceil() as u32);
            }
            if let Some(dress) = &dress {
                depth = depth.max(dress.reach(info.size).ceil() as u32);
            }
            let mut strips = Vec::with_capacity(4);
            for (edge, rect) in strip_rects(info.size, depth) {
                match create_strip(event_loop, gfx, info, edge, rect) {
                    Ok(s) => strips.push(s),
                    Err(e) => tracing::error!("glow strip {edge:?} on {}: {e}", info.name),
                }
            }
            let format = strips.first().map(|s: &Strip| s.config.format);
            let vine = plan
                .zip(format)
                .and_then(|(plan, format)| gfx.plant(&plan, format, strips.len()));
            let garland = dress
                .zip(format)
                .and_then(|(dress, format)| gfx.decorate(dress, format, strips.len()));
            self.monitors.push(MonitorGlow {
                info: info.clone(),
                strips,
                look,
                vine,
                garland,
                covered: false,
            });
        }
        self.shown = false;
    }

    fn set_shown(&mut self, shown: bool) {
        if self.shown == shown {
            return;
        }
        self.shown = shown;
        // In their place among the app's windows before anyone sees them.
        self.raised_at = None;
        if shown {
            self.raise_strips();
        }
        for m in &self.monitors {
            for s in &m.strips {
                show_strip(&s.window, shown && !m.covered);
            }
        }
    }

    /// What grows would cover the taskbar's icons, so it stays behind it. Windows
    /// moves the taskbar up and down as apps come to the front: follow soon.
    fn watch_taskbars(&mut self, now: Instant) {
        if self
            .bars_checked
            .is_some_and(|t| now.duration_since(t) < BARS_EVERY)
        {
            return;
        }
        self.bars_checked = Some(now);
        let bars = if self.monitors.iter().any(|m| m.look.grows.is_some()) {
            stack::taskbars()
        } else {
            Vec::new()
        };
        if bars != self.bars {
            self.bars = bars;
            self.raised_at = None;
        }
    }

    /// Back on top of everything but the app's own front windows. Windows can
    /// push a topmost window down, and other topmost windows raise themselves.
    fn raise_strips(&self) {
        let lights = self.light.windows();
        for m in self.monitors.iter().filter(|m| !m.covered) {
            for s in &m.strips {
                let at = (
                    m.info.position.0 + s.rect[0] as i32,
                    m.info.position.1 + s.rect[1] as i32,
                );
                stack::raise(
                    &s.window,
                    [at.0, at.1, at.0 + s.rect[2] as i32, at.1 + s.rect[3] as i32],
                    &lights,
                    if m.look.grows.is_some() {
                        &self.bars
                    } else {
                        &[]
                    },
                );
            }
        }
    }

    /// Hides the glow on screens where a fullscreen app or game is in front.
    fn update_fullscreen(&mut self) {
        self.fullscreen_checked = Some(Instant::now());
        for m in &mut self.monitors {
            let covered = self.config.hide_on_fullscreen && crate::screen_covered(m.info.position);
            if covered != m.covered {
                m.covered = covered;
                self.raised_at = None; // back in place on the next step
                tracing::debug!(
                    "glow on {}: {}",
                    m.info.name,
                    if covered {
                        "hidden (fullscreen app)"
                    } else {
                        "shown"
                    }
                );
                if self.shown {
                    for s in &m.strips {
                        show_strip(&s.window, !covered);
                    }
                }
            }
        }
    }

    fn tick(&mut self, now: Instant) {
        let dt = now.duration_since(self.last_tick).as_secs_f32().min(0.1);
        self.last_tick = now;

        let target = if self.wants_light() { 1.0 } else { 0.0 };
        let tau = if target > self.fade {
            FADE_IN_TAU
        } else {
            FADE_OUT_TAU
        };
        self.fade += (target - self.fade) * (1.0 - (-dt / tau).exp());
        if target == 0.0 && self.fade < 0.003 {
            self.fade = 0.0;
        }

        // Beat energy: fast attack, slow release (Phase 3 feeds this).
        let e_tau = if self.target_energy > self.energy {
            0.04
        } else {
            0.25
        };
        self.energy += (self.target_energy - self.energy) * (1.0 - (-dt / e_tau).exp());

        self.drift = (self.drift + dt * self.config.drift_speed / 60.0).fract();
        self.grown = vine::grow(self.grown, dt);
    }

    fn render(&mut self, now: Instant) {
        let Some(gfx) = self.gfx.as_ref() else { return };
        let Some((_, pipeline)) = &gfx.pipeline else {
            return;
        };
        let time = now.duration_since(self.start).as_secs_f32();
        let mix = (now.duration_since(self.crossfade_start).as_secs_f32()
            / PALETTE_CROSSFADE.as_secs_f32())
        .min(1.0);
        let energy = self.energy * self.config.beat_reactivity;
        let mut lost = false;

        for m in self.monitors.iter().filter(|m| !m.covered) {
            // This screen's own colours, if it has them.
            let own = self.screens.get(&m.info.name);
            let (from, to, mix) = match own {
                Some(p) => (
                    &p.from,
                    &p.to,
                    (now.duration_since(p.start).as_secs_f32() / PALETTE_CROSSFADE.as_secs_f32())
                        .min(1.0),
                ),
                None => (&self.from, &self.to, mix),
            };
            let rose = m.vine.as_ref().zip(gfx.vine.as_ref());
            let garland = m.garland.as_ref().zip(gfx.season.as_ref());
            // These keep their own colours, whatever plays.
            let season = match m.look.grows {
                Some(Grows::Season(season, _)) => Some(Palette::new(&season.light())),
                _ => None,
            };
            let (from, to) = season.as_ref().map_or((from, to), |p| (p, p));
            let dressed = garland.map(|(g, _)| {
                let now = season::Now {
                    grown: self.grown,
                    fade: self.fade,
                    clock: now.duration_since(self.start).as_secs_f64()
                        * f64::from(self.config.effect_speed),
                    sway: self.config.effect_strength,
                    beat: energy,
                };
                g.uniforms(m.info.size, now)
            });
            // The song's first colour, for the metal to catch on the beat.
            let color =
                [0, 1, 2].map(|i| from.colors[0][i] + (to.colors[0][i] - from.colors[0][i]) * mix);
            for (i, s) in m.strips.iter().enumerate() {
                let u = Uniforms {
                    rect: s.rect,
                    screen: [
                        m.info.size.0 as f32,
                        m.info.size.1 as f32,
                        m.look.thickness_px,
                        m.look.radius_px,
                    ],
                    anim: [time, self.fade, energy, self.config.intensity],
                    mixing: [mix, from.count as f32, to.count as f32, self.drift],
                    effects: [
                        self.config.effect as u32 as f32,
                        self.config.effect_speed
                            * if self.config.reverse_motion {
                                -1.0
                            } else {
                                1.0
                            },
                        self.config.effect_strength,
                        self.config.particle_sparkle,
                    ],
                    particles: [
                        self.config.particles as u32 as f32,
                        self.config.particle_density,
                        2.0 * self.config.particle_size * m.info.scale as f32,
                        self.config.particle_speed,
                    ],
                    from_colors: from.colors,
                    to_colors: to.colors,
                };
                if let Some((vine, _)) = rose {
                    let state = vine::Uniforms::new(
                        self.grown,
                        self.fade,
                        time * self.config.effect_speed,
                        self.config.effect_strength,
                        color,
                        energy,
                    );
                    vine.set(gfx, i, s.rect, state);
                }
                if let Some(((garland, _), state)) = garland.zip(dressed) {
                    garland.set(gfx, i, s.rect, state);
                }
                lost |= !draw_strip_with(gfx, s, pipeline, bytemuck::bytes_of(&u), |pass| {
                    if let Some((vine, kit)) = rose {
                        vine.draw(kit, pass, i);
                    }
                    if let Some((garland, kit)) = garland {
                        garland.draw(kit, pass, i);
                    }
                });
            }
        }
        if lost {
            // A display change usually caused this; re-check the layout soon.
            self.monitors_checked = None;
        }
    }

    fn handle(&mut self, event_loop: &ActiveEventLoop, cmd: Cmd) {
        match cmd {
            Cmd::Palette(colors) => {
                let now = Instant::now();
                // Start from whatever is on screen right now (mid-crossfade safe).
                let mid = (now.duration_since(self.crossfade_start).as_secs_f32()
                    / PALETTE_CROSSFADE.as_secs_f32())
                .min(1.0);
                if mid >= 0.5 {
                    self.from = self.to.clone();
                }
                self.to = Palette::new(&colors);
                // If the glow is hidden, switch instantly.
                self.crossfade_start = if self.fade == 0.0 {
                    now - PALETTE_CROSSFADE
                } else {
                    now
                };
            }
            Cmd::ScreenPalettes(list) => {
                let now = Instant::now();
                let hidden = self.fade == 0.0;
                let mut next = std::collections::HashMap::new();
                for (name, srgb) in list {
                    let to = Palette::new(&srgb);
                    let p = match self.screens.remove(&name) {
                        Some(old) if old.srgb == srgb => old,
                        Some(old) => {
                            let mid = (now.duration_since(old.start).as_secs_f32()
                                / PALETTE_CROSSFADE.as_secs_f32())
                            .min(1.0);
                            ScreenPalette {
                                srgb,
                                from: if mid >= 0.5 { old.to } else { old.from },
                                to,
                                start: if hidden { now - PALETTE_CROSSFADE } else { now },
                            }
                        }
                        // New: from what the screen showed (the shared colours).
                        None => ScreenPalette {
                            srgb,
                            from: self.to.clone(),
                            to,
                            start: if hidden { now - PALETTE_CROSSFADE } else { now },
                        },
                    };
                    next.insert(name, p);
                }
                self.screens = next;
            }
            Cmd::Playing(p) => self.playing = p,
            Cmd::Energy(e) => {
                self.target_energy = if e.is_finite() {
                    e.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            }
            Cmd::Config(c) => {
                if c.effect != self.config.effect {
                    self.grown = 0.0;
                }
                self.config = *c;
                self.monitors_checked = None;
                if self.shown {
                    self.sync_monitors(event_loop);
                }
            }
            Cmd::LightShape(shape) => self.light.set_shape(shape),
            Cmd::Light(cue) => self.light.cue(cue, Instant::now()),
            Cmd::VolumeLight(level, colors) => {
                self.light.volume(level, colors, Instant::now());
            }
            Cmd::Shutdown => event_loop.exit(),
        }
    }
}

impl ApplicationHandler<Cmd> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // Record monitors for the settings UI; windows are built on first play.
        let primary = event_loop.primary_monitor();
        if let Ok(mut shared) = self.shared_monitors.lock() {
            *shared = event_loop
                .available_monitors()
                .map(|m| monitor_info(&m, primary.as_ref()))
                .collect();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, cmd: Cmd) {
        self.handle(event_loop, cmd);
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let WindowEvent::ScaleFactorChanged { .. } = event {
            self.monitors_checked = None;
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // The glow and the notch's light each say when they need the next look.
        let light = self.step_light(event_loop, Instant::now());
        let glow = self.step_glow(event_loop);
        event_loop.set_control_flow(match (glow, light) {
            (Some(a), Some(b)) => ControlFlow::WaitUntil(a.min(b)),
            (Some(t), None) | (None, Some(t)) => ControlFlow::WaitUntil(t),
            (None, None) => ControlFlow::Wait, // sleep until a command arrives
        });
    }
}

impl App {
    /// Moves the glow on. Returns when it needs to be looked at again.
    fn step_glow(&mut self, event_loop: &ActiveEventLoop) -> Option<Instant> {
        let now = Instant::now();
        if !self.animating() {
            LIT.store(false, std::sync::atomic::Ordering::Relaxed);
            self.set_shown(false);
            self.grown = 0.0; // it grows in again with the next light
            if self.light.active() {
                self.dark_since = None; // the notch's light still needs the GPU
                return None;
            }
            let dark_since = *self.dark_since.get_or_insert(now);
            let release_at = dark_since + deep_sleep_after();
            if self.gfx.is_some() && now >= release_at {
                // Deep sleep: drop windows, swapchains and the GPU device.
                tracing::info!("glow idle: releasing GPU");
                self.monitors.clear();
                self.light.forget_gpu();
                self.gfx = None;
            }
            // One wake-up to release, then sleep.
            return self.gfx.is_some().then_some(release_at);
        }
        self.dark_since = None;

        if !self.wake_gpu() {
            self.playing = false;
            self.fade = 0.0;
            return None;
        }

        if self
            .monitors_checked
            .is_none_or(|t| now.duration_since(t) > MONITOR_RECHECK)
        {
            self.sync_monitors(event_loop);
        }
        if self
            .fullscreen_checked
            .is_none_or(|t| now.duration_since(t) > FULLSCREEN_RECHECK)
        {
            self.update_fullscreen();
        }
        // A full-screen app or game in front on every glowing screen: nothing
        // to see, so no frames (and no beat capture, see `crate::lit`) until
        // the next look.
        if !self.monitors.is_empty() && self.monitors.iter().all(|m| m.covered) {
            LIT.store(false, std::sync::atomic::Ordering::Relaxed);
            self.last_tick = now;
            self.next_frame = now;
            let look_again = self.fullscreen_checked.unwrap_or(now) + FULLSCREEN_RECHECK;
            return Some(look_again);
        }
        LIT.store(true, std::sync::atomic::Ordering::Relaxed);
        self.watch_taskbars(now);
        if self.shown
            && self
                .raised_at
                .is_none_or(|t| now.duration_since(t) > RAISE_EVERY)
        {
            self.raised_at = Some(now);
            self.raise_strips();
        }
        if !self.shown {
            self.last_tick = now;
            self.next_frame = now;
            // Draw the first (fully faded) frame before showing, so windows
            // never flash with stale content.
            self.render(now);
            self.set_shown(true);
        }

        if now >= self.next_frame {
            self.tick(now);
            self.render(now);
            let frame = Duration::from_secs_f64(1.0 / self.config.max_fps.clamp(10, 240) as f64);
            self.next_frame += frame;
            if self.next_frame < now {
                self.next_frame = now + frame; // fell behind; don't try to catch up
            }
        }
        Some(self.next_frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_tile_the_border_without_overlap() {
        let rects = strip_rects((2560, 1440), 70);
        let area: u64 = rects.iter().map(|(_, r)| r[2] as u64 * r[3] as u64).sum();
        let border = 2560u64 * 1440 - (2560 - 140) as u64 * (1440 - 140) as u64;
        assert_eq!(area, border);
    }

    #[test]
    fn strip_depth_covers_full_swell() {
        // All spatial formations clamp their full beat swell to × 1.51.
        let t = 56.0 * 1.5;
        assert!(strip_depth(t) as f32 >= t * 1.51);
    }

    #[test]
    #[ignore = "requires a Windows DX12 GPU"]
    fn glow_pipeline_compiles_on_gpu() {
        let mut gfx = Gfx::new().expect("DX12 device");
        gfx.pipeline(wgpu::TextureFormat::Bgra8Unorm);
    }

    #[test]
    fn glow_shader_validates() {
        let shader = wgpu::naga::front::wgsl::parse_str(include_str!("glow.wgsl"))
            .expect("valid glow shader syntax");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&shader)
        .expect("valid glow shader types and bindings");
    }

    #[test]
    fn vine_shader_validates() {
        let shader = wgpu::naga::front::wgsl::parse_str(include_str!("win/vine.wgsl"))
            .expect("valid vine shader syntax");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&shader)
        .expect("valid vine shader types and bindings");
    }

    #[test]
    fn season_shader_validates() {
        let shader = wgpu::naga::front::wgsl::parse_str(include_str!("win/season.wgsl"))
            .expect("valid season shader syntax");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&shader)
        .expect("valid season shader types and bindings");
    }

    #[test]
    fn a_new_effect_or_size_needs_new_strips() {
        let info = MonitorInfo {
            name: "A".into(),
            primary: true,
            position: (0, 0),
            size: (2560, 1440),
            scale: 1.0,
        };
        let mut c = OverlayConfig::default();
        let glow = Look::of(&c, &info);
        c.effect = crate::GlowEffect::Aurora;
        assert_eq!(Look::of(&c, &info), glow);
        c.effect = crate::GlowEffect::Roses;
        let roses = Look::of(&c, &info);
        assert_ne!(roses, glow);
        c.effect = crate::GlowEffect::Christmas;
        let christmas = Look::of(&c, &info);
        c.effect = crate::GlowEffect::Halloween;
        assert_ne!(christmas, roses);
        assert_ne!(christmas, Look::of(&c, &info));
        c.effect = crate::GlowEffect::Roses;
        // A very thick glow makes its light deeper, never the vine bigger.
        c.thickness = 200.0;
        let thick = Look::of(&c, &info).thickness_px;
        assert!(thick > roses.thickness_px && thick < 1.5 * roses.thickness_px);
    }

    #[test]
    fn uniforms_match_wgsl_layout() {
        // 6 vec4 + 2 × array<vec4, 5> = 16 × 16 bytes.
        assert_eq!(std::mem::size_of::<Uniforms>(), 16 * 16);
    }
}
