//! Draws the glass: three small passes of `glass.hlsl`.

use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::{PCSTR, Result};

use super::GlassLook;
use crate::scene::shader::compile;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Uniforms {
    from: [f32; 4],
    size: [f32; 4],
    blur: [f32; 4],
    win: [f32; 4],
    lens: [f32; 4],
    edge: [f32; 4],
}

struct Pic {
    tex: ID3D11Texture2D,
    srv: ID3D11ShaderResourceView,
    rtv: ID3D11RenderTargetView,
}

pub(super) struct Painter {
    dev: ID3D11Device,
    cx: ID3D11DeviceContext,
    vs: ID3D11VertexShader,
    shrink: ID3D11PixelShader,
    soften: ID3D11PixelShader,
    bend: ID3D11PixelShader,
    cb: ID3D11Buffer,
    sampler: ID3D11SamplerState,
    /// The shrunk picture and its half-blurred twin, for this size.
    pics: Option<Pics>,
    /// The shrunk picture of the last draw (`changed`).
    last: Vec<u8>,
}

struct Pics {
    size: (u32, u32),
    a: Pic,
    b: Pic,
    /// A copy of `a` the processor can read.
    read: ID3D11Texture2D,
}

/// Where the glass is and how it looks, in the screen's px.
#[derive(Clone, Copy)]
pub(super) struct Job<'a> {
    pub screen: &'a ID3D11Texture2D,
    /// The window's top left in `screen`, and its size.
    pub at: (i32, i32),
    pub size: (u32, u32),
    pub look: &'a GlassLook,
    pub scale: f32,
    /// Joined to the screen's edge: no rim and no corners along the top.
    pub flat_top: bool,
}

/// How much smaller the picture is blurred, and how far around the window it
/// reaches (physical px), for a blur of `sigma` physical px.
pub(super) fn plan(sigma: f32) -> (u32, u32) {
    let shrink = if sigma < 7.0 { 2 } else { 4 };
    let margin = (sigma * 3.0).ceil() as u32 + 2;
    (shrink, margin.next_multiple_of(shrink))
}

impl Painter {
    pub fn new(dev: &ID3D11Device) -> Result<Self> {
        let src = include_str!("glass.hlsl");
        let ps = |entry: &std::ffi::CStr| -> Result<ID3D11PixelShader> {
            let code = compile(
                src,
                PCSTR(entry.as_ptr().cast()),
                PCSTR(c"ps_4_0".as_ptr().cast()),
                "glass",
            )?;
            let mut s = None;
            // SAFETY: compiled bytecode in a live slice.
            unsafe { dev.CreatePixelShader(&code, None, Some(&mut s))? };
            Ok(s.expect("pixel shader"))
        };
        let vs_code = compile(
            src,
            PCSTR(c"vs".as_ptr().cast()),
            PCSTR(c"vs_4_0".as_ptr().cast()),
            "glass",
        )?;
        // SAFETY: D3D11 object creation with descriptions that outlive the calls.
        unsafe {
            let mut vs = None;
            dev.CreateVertexShader(&vs_code, None, Some(&mut vs))?;
            let mut cb = None;
            dev.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: std::mem::size_of::<Uniforms>() as u32,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut cb),
            )?;
            let mut sampler = None;
            dev.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            Ok(Self {
                dev: dev.clone(),
                cx: dev.GetImmediateContext()?,
                vs: vs.expect("vertex shader"),
                shrink: ps(c"shrink")?,
                soften: ps(c"soften")?,
                bend: ps(c"bend")?,
                cb: cb.expect("constant buffer"),
                sampler: sampler.expect("sampler"),
                pics: None,
                last: Vec::new(),
            })
        }
    }

    fn pic(&self, w: u32, h: u32) -> Result<Pic> {
        // SAFETY: as in `new`.
        unsafe {
            let mut tex = None;
            self.dev.CreateTexture2D(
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
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                    ..Default::default()
                },
                None,
                Some(&mut tex),
            )?;
            let tex = tex.expect("texture");
            let (mut srv, mut rtv) = (None, None);
            self.dev
                .CreateShaderResourceView(&tex, None, Some(&mut srv))?;
            self.dev
                .CreateRenderTargetView(&tex, None, Some(&mut rtv))?;
            Ok(Pic {
                tex,
                srv: srv.expect("view"),
                rtv: rtv.expect("view"),
            })
        }
    }

    fn staging(&self, w: u32, h: u32) -> Result<ID3D11Texture2D> {
        let mut tex = None;
        // SAFETY: as in `new`.
        unsafe {
            self.dev.CreateTexture2D(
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
                    Usage: D3D11_USAGE_STAGING,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut tex),
            )?;
        }
        Ok(tex.expect("texture"))
    }

    /// First pass: the part of the screen behind the glass, shrunk. Returns
    /// what the later passes need.
    fn begin(&mut self, job: &Job) -> Result<Uniforms> {
        let sigma = (job.look.blur * job.scale).max(0.5);
        let (shrink, margin) = plan(sigma);
        let small = (
            (job.size.0 + 2 * margin).div_ceil(shrink),
            (job.size.1 + 2 * margin).div_ceil(shrink),
        );
        if self.pics.as_ref().is_none_or(|p| p.size != small) {
            self.pics = None;
            self.pics = Some(Pics {
                size: small,
                a: self.pic(small.0, small.1)?,
                b: self.pic(small.0, small.1)?,
                read: self.staging(small.0, small.1)?,
            });
        }
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        let mut srv = None;
        // SAFETY: a view of a live texture from this device.
        unsafe {
            job.screen.GetDesc(&mut desc);
            self.dev
                .CreateShaderResourceView(job.screen, None, Some(&mut srv))?;
        }
        let (sw, sh) = (desc.Width as f32, desc.Height as f32);
        let (w, h) = (small.0 as f32, small.1 as f32);
        let steps = sigma / shrink as f32;
        let u = Uniforms {
            from: [
                (job.at.0 as f32 - margin as f32) / sw,
                (job.at.1 as f32 - margin as f32) / sh,
                w * shrink as f32 / sw,
                h * shrink as f32 / sh,
            ],
            size: [w, h, 1.0 / w, 1.0 / h],
            blur: [1.0 / w, 0.0, steps, (steps * 1.4).ceil().max(1.0)],
            win: [
                job.size.0 as f32,
                job.size.1 as f32,
                margin as f32,
                shrink as f32,
            ],
            lens: [
                job.look.radius * job.scale,
                job.look.bend * job.scale,
                job.look.band * job.scale,
                job.look.saturation,
            ],
            // Far enough that the rim up there is out of sight.
            edge: [
                if job.flat_top { 200.0 * job.scale } else { 0.0 },
                0.0,
                0.0,
                0.0,
            ],
        };
        if let (Some(p), Some(srv)) = (&self.pics, &srv) {
            self.pass(&self.shrink, &u, srv, &p.a.rtv, small);
        }
        Ok(u)
    }

    /// Whether the screen behind the glass looks different from the last time
    /// this was asked. Compared small, so it costs little.
    pub fn changed(&mut self, job: &Job) -> Result<bool> {
        self.begin(job)?;
        let Some(p) = &self.pics else {
            return Ok(true);
        };
        let (row, rows) = (p.size.0 as usize * 4, p.size.1 as usize);
        let mut same = self.last.len() == row * rows;
        self.last.resize(row * rows, 0);
        // SAFETY: maps our own staging copy and reads its rows.
        unsafe {
            self.cx.CopyResource(&p.read, &p.a.tex);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.cx.Map(&p.read, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            for (y, was) in self.last.chunks_exact_mut(row).enumerate() {
                let is = std::slice::from_raw_parts(
                    (m.pData as *const u8).add(y * m.RowPitch as usize),
                    row,
                );
                if was != is {
                    same = false;
                    was.copy_from_slice(is);
                }
            }
            self.cx.Unmap(&p.read, 0);
        }
        Ok(!same)
    }

    /// Draws the glass into the top left of `out`; the rest of it is empty.
    pub fn draw(&mut self, job: &Job, out: &ID3D11Texture2D) -> Result<()> {
        let mut u = self.begin(job)?;
        let Some(p) = &self.pics else {
            return Ok(());
        };
        let mut rtv = None;
        // SAFETY: a view of a live texture from this device.
        unsafe {
            self.dev.CreateRenderTargetView(out, None, Some(&mut rtv))?;
        }
        let rtv: ID3D11RenderTargetView = rtv.expect("view");
        // SAFETY: clears our own target.
        unsafe { self.cx.ClearRenderTargetView(&rtv, &[0.0; 4]) };
        self.pass(&self.soften, &u, &p.a.srv, &p.b.rtv, p.size);
        u.blur[0] = 0.0;
        u.blur[1] = 1.0 / p.size.1 as f32;
        self.pass(&self.soften, &u, &p.b.srv, &p.a.rtv, p.size);
        self.pass(&self.bend, &u, &p.a.srv, &rtv, job.size);
        Ok(())
    }

    fn pass(
        &self,
        ps: &ID3D11PixelShader,
        u: &Uniforms,
        from: &ID3D11ShaderResourceView,
        to: &ID3D11RenderTargetView,
        size: (u32, u32),
    ) {
        // SAFETY: plain state setting and one draw with live objects.
        unsafe {
            let cx = &self.cx;
            cx.UpdateSubresource(&self.cb, 0, None, std::ptr::from_ref(u).cast(), 0, 0);
            cx.OMSetRenderTargets(Some(&[Some(to.clone())]), None);
            cx.RSSetViewports(Some(&[D3D11_VIEWPORT {
                Width: size.0 as f32,
                Height: size.1 as f32,
                MaxDepth: 1.0,
                ..Default::default()
            }]));
            cx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            cx.VSSetShader(&self.vs, None);
            cx.PSSetShader(ps, None);
            cx.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            cx.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            cx.PSSetShaderResources(0, Some(&[Some(from.clone())]));
            cx.Draw(3, 0);
            // The next pass draws into what this one read.
            cx.PSSetShaderResources(0, Some(&[None]));
            cx.OMSetRenderTargets(None, None);
        }
    }
}
