//! The "Roses" glow: a thorny vine of polished metal round the screen's edge,
//! laid over a soft glow. It grows in when the glow comes on, then only sways.
//!
//! ```text
//!  plan.rs ──► stems (two long ribbons) + pictures (roses, leaves, thorns…)
//!              written to the graphics card once per screen
//!  every frame: 48 bytes (grown, clock, beat) ──► the card does the rest
//! ```

mod plan;

pub(super) use plan::{Plan, Rng, unit};
use wgpu::util::DeviceExt as _;

/// The pictures, grey + alpha: 11 of 256 px, one under the other
/// (3 roses, 2 buds, 3 leaves, 3 thorns).
const SPRITES: &[u8] = include_bytes!("vine/sprites.png");
/// The two stems, 1536 × 128 each; they repeat sideways.
const STEMS: &[u8] = include_bytes!("vine/stems.png");
/// Seconds until it's fully grown.
const GROWS: f32 = 4.5;

pub(super) fn plan(size: (u32, u32)) -> Plan {
    plan::plan(size)
}

/// The light behind the vine: how deep it is (px), for the theme's `thickness`
/// (logical px, 56 = normal).
pub(super) fn light_depth(size: (u32, u32), thickness: f32) -> f32 {
    68.0 * plan::unit(size) as f32 * (thickness / 56.0).clamp(0.7, 1.3)
}

/// How far the vine has grown (0..1), one step of `dt` seconds on.
pub(super) fn grow(grown: f32, dt: f32) -> f32 {
    (grown + dt / GROWS).min(1.0)
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Uniforms {
    pub rect: [f32; 4],
    pub state: [f32; 4],
    pub flash: [f32; 4],
}

impl Uniforms {
    /// `grown` as time (0..1), `color` linear.
    pub fn new(grown: f32, fade: f32, clock: f32, sway: f32, color: [f32; 3], beat: f32) -> Self {
        let [r, g, b] = color.map(|v| v.max(0.0).powf(1.0 / 2.2));
        Self {
            rect: [0.0; 4],
            state: [grown * grown * (3.0 - 2.0 * grown), fade, clock, sway],
            flash: [r, g, b, beat],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct StemPoint {
    at: [f32; 2],
    uv: [f32; 2],
    along: f32,
    layer: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Sprite {
    at: [f32; 4],
    hold: [f32; 4],
    sway: [f32; 4],
    drop: [f32; 2],
    layer: u32,
}

/// One level of a picture, premultiplied.
type Level = (u32, u32, Vec<u8>);

/// A picture (`C` bytes a pixel, the last one alpha) and its smaller versions,
/// each half the size of the one before.
fn levels<const C: usize>(w: u32, h: u32, pixels: &[u8]) -> Vec<Level> {
    let mut first = pixels.to_vec();
    for px in first.as_chunks_mut::<C>().0 {
        let a = u16::from(px[C - 1]);
        for v in &mut px[..C - 1] {
            *v = ((u16::from(*v) * a + 127) / 255) as u8;
        }
    }
    let mut all = vec![(w, h, first)];
    while let Some((w, h, p)) = all.last().filter(|(w, h, _)| w % 2 == 0 && h % 2 == 0) {
        let (hw, hh) = (w / 2, h / 2);
        let px = |x: u32, y: u32, c: usize| u16::from(p[(y * w + x) as usize * C + c]);
        let half = (0..hh)
            .flat_map(|y| (0..hw).map(move |x| (x * 2, y * 2)))
            .flat_map(|(x, y)| {
                std::array::from_fn::<u8, C, _>(|c| {
                    let sum = px(x, y, c) + px(x + 1, y, c) + px(x, y + 1, c) + px(x + 1, y + 1, c);
                    ((sum + 2) / 4) as u8
                })
            })
            .collect();
        all.push((hw, hh, half));
    }
    all
}

/// `n` pictures from one PNG, one under the other.
fn pictures(gfx: &super::Gfx, png: &[u8], n: u32) -> Result<wgpu::TextureView, image::ImageError> {
    let img = image::load_from_memory(png)?.into_luma_alpha8();
    let size = (img.width(), img.height() / n);
    let format = wgpu::TextureFormat::Rg8Unorm;
    Ok(texture::<2>(gfx, "vine", img.as_raw(), size, format))
}

/// Pictures of `w` × `h` (`C` bytes a pixel, the last one alpha), one after the
/// other, as a layered texture.
pub(super) fn texture<const C: usize>(
    gfx: &super::Gfx,
    label: &str,
    pixels: &[u8],
    (w, h): (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let layers: Vec<Vec<Level>> = pixels
        .chunks_exact((w * h) as usize * C)
        .map(|p| levels::<C>(w, h, p))
        .collect();
    let texture = gfx.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: layers.len() as u32,
        },
        mip_level_count: layers[0].len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (z, levels) in layers.iter().enumerate() {
        for (mip, (w, h, pixels)) in levels.iter().enumerate() {
            gfx.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip as u32,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: z as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * C as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: *w,
                    height: *h,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// What every screen's vine shares. Only there while this glow is on.
pub(super) struct Kit {
    layout: wgpu::BindGroupLayout,
    stem: wgpu::RenderPipeline,
    sprite: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    sprites: wgpu::TextureView,
    stems: wgpu::TextureView,
}

impl Kit {
    pub fn new(gfx: &super::Gfx, format: wgpu::TextureFormat) -> Result<Self, image::ImageError> {
        let device = &gfx.device;
        let picture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vine"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                picture(2),
                picture(3),
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vine.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("vine.wgsl").into()),
        });
        let pipes = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("vine"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |vs: &str, fs: &str, buffer: wgpu::VertexBufferLayout<'_>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(&pipes),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    buffers: &[Some(buffer)],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Ok(Self {
            stem: pipeline(
                "stem_vs",
                "stem_fs",
                wgpu::VertexBufferLayout {
                    array_stride: size_of::<StemPoint>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2, 1 => Float32x2, 2 => Float32, 3 => Uint32
                    ],
                },
            ),
            sprite: pipeline(
                "sprite_vs",
                "sprite_fs",
                wgpu::VertexBufferLayout {
                    array_stride: size_of::<Sprite>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x2, 4 => Uint32
                    ],
                },
            ),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("vine"),
                address_mode_u: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            sprites: pictures(gfx, SPRITES, 11)?,
            stems: pictures(gfx, STEMS, 2)?,
            layout,
        })
    }
}

/// The stems' ribbons, one after the other, and where the second one starts.
fn ribbons(plan: &Plan) -> (Vec<StemPoint>, u32) {
    let mut points = Vec::new();
    let mut second = 0;
    for (layer, s) in plan.stems.iter().enumerate() {
        second = if layer == 1 { points.len() as u32 } else { 0 };
        let last = (s.points.len() - 1) as f64;
        for (i, &([x, y], a)) in s.points.iter().enumerate() {
            let along = i as f64 / last;
            for side in [-0.5, 0.5] {
                points.push(StemPoint {
                    at: [
                        (x - a.sin() * side * s.height) as f32,
                        (y + a.cos() * side * s.height) as f32,
                    ],
                    uv: [(along * s.laps) as f32, side as f32 + 0.5],
                    along: along as f32,
                    layer: layer as u32,
                });
            }
        }
    }
    (points, second)
}

/// Every picture, each right after its own shadow.
fn sprites(plan: &Plan) -> Vec<Sprite> {
    let drop = plan.drop as f32;
    plan.bits
        .iter()
        .flat_map(|b| {
            [(b.shade() as f32, [drop, 2.0 * drop]), (0.0, [0.0; 2])].map(|(shade, drop)| Sprite {
                at: [b.at[0] as f32, b.at[1] as f32, b.size as f32, b.turn as f32],
                hold: [
                    b.hold[0] as f32,
                    b.hold[1] as f32,
                    if b.flip { -1.0 } else { 1.0 },
                    b.along as f32,
                ],
                sway: [b.sway as f32, b.speed as f32, b.phase as f32, shade],
                drop,
                layer: b.picture,
            })
        })
        .collect()
}

/// One screen's vine.
pub(super) struct Vine {
    points: wgpu::Buffer,
    second: u32,
    ends: u32,
    bits: wgpu::Buffer,
    under: u32,
    count: u32,
    /// Each strip window's own uniforms.
    strips: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
}

impl Vine {
    pub fn new(gfx: &super::Gfx, kit: &Kit, plan: &Plan, strips: usize) -> Self {
        let (points, second) = ribbons(plan);
        let bits = sprites(plan);
        let vertices = |label, contents| {
            gfx.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage: wgpu::BufferUsages::VERTEX,
                })
        };
        let strip = |_| {
            let uniforms = gfx.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("vine"),
                size: size_of::<Uniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind = gfx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("vine"),
                layout: &kit.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniforms.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&kit.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&kit.sprites),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&kit.stems),
                    },
                ],
            });
            (uniforms, bind)
        };
        Self {
            ends: points.len() as u32,
            points: vertices("vine stems", bytemuck::cast_slice(&points)),
            second,
            count: bits.len() as u32,
            bits: vertices("vine pictures", bytemuck::cast_slice(&bits)),
            under: plan.under as u32 * 2,
            strips: (0..strips).map(strip).collect(),
        }
    }

    /// Sets strip `i` (at `rect` on its screen) up for this frame.
    pub fn set(&self, gfx: &super::Gfx, i: usize, rect: [f32; 4], uniforms: Uniforms) {
        if let Some((buffer, _)) = self.strips.get(i) {
            let u = Uniforms { rect, ..uniforms };
            gfx.queue.write_buffer(buffer, 0, bytemuck::bytes_of(&u));
        }
    }

    pub fn draw(&self, kit: &Kit, pass: &mut wgpu::RenderPass<'_>, i: usize) {
        let Some((_, bind)) = self.strips.get(i) else {
            return;
        };
        pass.set_bind_group(0, bind, &[]);
        // Thorns and some leaves, the stems over them, the rest on top.
        pass.set_pipeline(&kit.sprite);
        pass.set_vertex_buffer(0, self.bits.slice(..));
        pass.draw(0..4, 0..self.under);
        pass.set_pipeline(&kit.stem);
        pass.set_vertex_buffer(0, self.points.slice(..));
        pass.draw(self.second..self.ends, 0..1);
        pass.draw(0..self.second, 0..1);
        pass.set_pipeline(&kit.sprite);
        pass.set_vertex_buffer(0, self.bits.slice(..));
        pass.draw(0..4, self.under..self.count);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[test]
    fn pictures_fit_their_textures() {
        for (png, n, size) in [(SPRITES, 11, (256, 256)), (STEMS, 2, (1536, 128))] {
            let img = image::load_from_memory(png).expect("a picture");
            assert_eq!((img.width(), img.height() / n), size);
        }
        let l = levels::<2>(4, 4, &[255, 128].repeat(16));
        assert_eq!(l.len(), 3);
        // Premultiplied, and the same all the way down.
        assert!(l.iter().all(|(_, _, p)| p.iter().all(|v| *v == 128)));
    }

    #[test]
    fn it_grows_once_and_stays() {
        let mut grown = 0.0;
        for _ in 0..400 {
            grown = grow(grown, 1.0 / 60.0);
        }
        assert_eq!(grown, 1.0);
        let u = Uniforms::new(1.0, 1.0, 0.0, 1.0, [0.2; 3], 0.0);
        assert_eq!(u.state[0], 1.0);
    }

    /// Pictures of the four strips for a look at the design:
    /// `VINE_OUT=folder VINE_SIZE=1920x1080 cargo test -p overlay vine_frames -- --ignored`
    /// (raw premultiplied RGBA, named name-x-y-w-h.rgba).
    #[test]
    #[ignore = "needs a GPU and writes files"]
    fn vine_frames() {
        use crate::win::{Gfx, strip_depth, strip_rects};
        let out = std::path::PathBuf::from(std::env::var("VINE_OUT").expect("VINE_OUT"));
        let size = std::env::var("VINE_SIZE").unwrap_or("1920x1080".into());
        let (w, h) = size.split_once('x').expect("WxH");
        let size: (u32, u32) = (w.parse().expect("W"), h.parse().expect("H"));
        let mut gfx = Gfx::new().expect("gpu");
        let format = wgpu::TextureFormat::Rgba8Unorm;
        gfx.pipeline(format);
        let plan = plan(size);
        let vine = gfx.plant(&plan, format, 4).expect("vine");
        let light = light_depth(size, 56.0);
        let depth = strip_depth(light).max(plan.reach(size).ceil() as u32);
        println!("light {light}, reach {}, strips {depth}", plan.reach(size));
        for (name, grown, beat) in [("rest", 1.0, 0.0), ("beat", 1.0, 1.0), ("half", 0.5, 0.0)] {
            for (i, (_, r)) in strip_rects(size, depth).into_iter().enumerate() {
                let rect = r.map(|v| v as f32);
                let mut colors = [[0.0; 4]; 5];
                colors[0] = [0.9, 0.12, 0.3, 1.0];
                colors[1] = [0.2, 0.1, 0.8, 1.0];
                let u = crate::win::Uniforms {
                    rect,
                    screen: [size.0 as f32, size.1 as f32, light, 24.0],
                    anim: [3.0, 1.0, beat, 1.0],
                    mixing: [1.0, 2.0, 2.0, 0.0],
                    effects: [crate::GlowEffect::Roses as u32 as f32, 1.0, 1.0, 0.5],
                    particles: [0.0, 0.0, 2.0, 1.0],
                    from_colors: colors,
                    to_colors: colors,
                };
                vine.set(
                    &gfx,
                    i,
                    rect,
                    Uniforms::new(grown, 1.0, 3.0, 1.0, [0.9, 0.12, 0.3], beat),
                );
                let pixels = frame(&gfx, (r[2], r[3]), format, &u, |pass| {
                    vine.draw(gfx.vine.as_ref().expect("kit"), pass, i);
                });
                let file = format!("{name}-{}-{}-{}-{}.rgba", r[0], r[1], r[2], r[3]);
                std::fs::write(out.join(file), pixels).expect("written");
            }
        }
    }

    /// One strip as pixels, drawn like the real ones.
    pub(in crate::win) fn frame(
        gfx: &crate::win::Gfx,
        (w, h): (u32, u32),
        format: wgpu::TextureFormat,
        uniforms: &crate::win::Uniforms,
        over: impl FnOnce(&mut wgpu::RenderPass<'_>),
    ) -> Vec<u8> {
        let target = gfx.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let glow = gfx
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::bytes_of(uniforms),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bind = gfx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &gfx.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: glow.as_entire_binding(),
            }],
        });
        let mut enc = gfx.device.create_command_encoder(&Default::default());
        crate::win::paint(
            &mut enc,
            &target.create_view(&Default::default()),
            &gfx.pipeline.as_ref().expect("pipeline").1,
            &bind,
            over,
        );
        // Rows are padded to 256 bytes on the way back.
        let row = (w * 4).next_multiple_of(256);
        let pixels = gfx.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &pixels,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            target.size(),
        );
        gfx.queue.submit([enc.finish()]);
        pixels
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.unwrap());
        gfx.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("drawn");
        let data = pixels.slice(..).get_mapped_range().expect("mapped");
        data.chunks_exact(row as usize)
            .flat_map(|r| r[..(w * 4) as usize].to_vec())
            .collect()
    }
}
