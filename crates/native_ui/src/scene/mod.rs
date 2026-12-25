//! Native desktop scene (work in progress, slice 1: the wall in its own window).
//! Mirrors `app/src/routes/stage/+page.svelte`.

mod live;
pub(crate) mod shader;
mod track;
mod wall;
mod window;

pub(crate) use live::{action, available, hide, kick, on_action, set};
pub(crate) use window::current as window_handle;

use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::core::Result;

use crate::color::Rgba;
use crate::gpu::{self, Gpu};
use crate::{SceneState, SceneWallpaper};

/// GPU device + image decoder for one scene thread.
pub(crate) struct Painter {
    pub gpu: Gpu,
    pub wic: IWICImagingFactory,
}

impl Painter {
    pub fn new() -> Result<Self> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            Ok(Self {
                gpu: Gpu::new()?,
                wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
            })
        }
    }

    pub fn wall(&self, s: &SceneState) -> Result<wall::Wall> {
        let p = s.place;
        let spec = wall::Spec {
            kind: match s.wallpaper {
                SceneWallpaper::Art => wall::Kind::Art,
                SceneWallpaper::Cover => wall::Kind::Cover,
                SceneWallpaper::Silk => wall::Kind::Shader(shader::Look::Silk),
                SceneWallpaper::Water => wall::Kind::Shader(shader::Look::Water),
                SceneWallpaper::Frost => wall::Kind::Shader(shader::Look::Frost),
                SceneWallpaper::Mosaic => wall::Kind::Shader(shader::Look::Mosaic),
                SceneWallpaper::Halftone => wall::Kind::Shader(shader::Look::Halftone),
                SceneWallpaper::Dots => wall::Kind::Shader(shader::Look::Dots),
                SceneWallpaper::Living => wall::Kind::Shader(shader::Look::Living),
                SceneWallpaper::Aurora => wall::Kind::Shader(shader::Look::Aurora),
                SceneWallpaper::Ascii => wall::Kind::Shader(shader::Look::Ascii),
            },
            art: s.art.as_deref(),
            palette: s.palette.map(Rgba::rgb),
            palette_u8: s.palette,
            css: (p.width as f32 / p.scale, p.height as f32 / p.scale),
            scale: p.scale,
            reduce: gpu::reduce_motion(),
        };
        wall::Wall::build(&self.gpu.ctx, &self.gpu.factory, &self.wic, &spec)
    }
}

/// The scene `t` seconds into its motion, offscreen (side-by-side check).
pub(crate) fn render_rgba(
    s: &SceneState,
    t: f64,
    kick_since: Option<f32>,
) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let p = Painter::new()?;
        let wall = p.wall(s)?;
        // The shader layer first (it may use the D2D context itself).
        let shaded = match &wall.shader {
            Some(spec) => {
                let mut r = shader::Renderer::new(&p.gpu.d3d)?;
                let dcomp: windows::Win32::Graphics::DirectComposition::IDCompositionDevice =
                    windows::Win32::Graphics::DirectComposition::DCompositionCreateDevice(
                        &windows::core::Interface::cast::<
                            windows::Win32::Graphics::Dxgi::IDXGIDevice,
                        >(&p.gpu.d3d)?,
                    )?;
                let mut layer = shader::Layer::new(&mut r, &dcomp, spec.clone())?;
                layer.set_art(&r, &p.gpu.ctx, &p.wic, s.art.as_ref(), false)?;
                Some((
                    layer.render_offscreen(&mut r, &p.gpu.ctx, t, kick_since)?,
                    spec.rect,
                ))
            }
            None => None,
        };
        let (w, h) = (s.place.width, s.place.height);
        let mut props = gpu::target_props(1.0, false);
        props.bitmapOptions = D2D1_BITMAP_OPTIONS_TARGET;
        let ctx = &p.gpu.ctx;
        let target = ctx.CreateBitmap(
            D2D_SIZE_U {
                width: w,
                height: h,
            },
            None,
            0,
            &props,
        )?;
        ctx.SetTarget(&target);
        ctx.SetDpi(96.0, 96.0);
        ctx.BeginDraw();
        wall.paint(ctx, t, || {
            if let Some((tex, rect)) = &shaded {
                let _ = shader::draw_into(ctx, tex, *rect);
            }
        });
        ctx.EndDraw(None, None)?;
        ctx.SetTarget(None);
        let out = gpu::read_rgba(ctx, &target, w, h, 1.0)?;
        Ok((w, h, out))
    }
}
