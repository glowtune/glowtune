//! Native desktop scene (work in progress, slice 1: the wall in its own window).
//! Mirrors `app/src/routes/stage/+page.svelte`.

mod live;
mod track;
mod wall;
mod window;

pub(crate) use live::{action, available, hide, on_action, set};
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
            },
            art: s.art.as_deref(),
            palette: s.palette.map(Rgba::rgb),
            css: (p.width as f32 / p.scale, p.height as f32 / p.scale),
            scale: p.scale,
            reduce: gpu::reduce_motion(),
        };
        wall::Wall::build(&self.gpu.ctx, &self.gpu.factory, &self.wic, &spec)
    }
}

/// The scene `t` seconds into its motion, offscreen (side-by-side check).
pub(crate) fn render_rgba(s: &SceneState, t: f64) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let p = Painter::new()?;
        let wall = p.wall(s)?;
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
        wall.paint(ctx, t);
        ctx.EndDraw(None, None)?;
        ctx.SetTarget(None);
        let out = gpu::read_rgba(ctx, &target, w, h, 1.0)?;
        Ok((w, h, out))
    }
}
