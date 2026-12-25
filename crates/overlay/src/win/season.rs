//! The "Christmas" and "Halloween" glows: a pine garland with small lights, or
//! bare branches with lit pumpkins, round the screen's edge over a soft glow.
//! They keep their own colours. Like the rose vine they grow in when the glow
//! comes on; then things only sway, and on the beat they get brighter.
//!
//! ```text
//!  plan.rs ──► branches (long ribbons) + things (pictures, lights, strings…)
//!              written to the graphics card once per screen
//!  every frame: 144 bytes (grown, clock, beat, bats) ──► the card does the rest
//! ```

mod plan;

pub(super) use plan::{Plan, Screen, Season, plan};
use wgpu::util::DeviceExt as _;

use super::vine::texture;

/// The pictures, 256 px each, one under the other (see `plan.rs`).
const CHRISTMAS: &[u8] = include_bytes!("season/christmas.webp");
const HALLOWEEN: &[u8] = include_bytes!("season/halloween.webp");
/// The two branches, 1536 × 128 each; they repeat sideways.
const BRANCHES: &[u8] = include_bytes!("season/branches.webp");

/// The clock starts over after this many seconds (200 π), so the graphics card
/// never counts in big, coarse numbers. Every movement in `season.wgsl` turns
/// in steps of 0.01 per second: whole turns by then, so nothing jumps.
const ROUND: f64 = 628.318_530_717_958_6;

/// What a thing is; the numbers are `season.wgsl`'s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum Kind {
    Picture,
    Shadow,
    /// A pumpkin's lit face, added over it.
    Light,
    /// The glow round a candle.
    Halo,
    /// What something hangs on.
    Thread,
    Lamp,
    Eyes,
    Flake,
    Spider,
    /// The spider's thread.
    Silk,
    Bat,
}

impl Season {
    /// The light behind it: a fixed pair, never the song's colours.
    pub fn light(self) -> [[u8; 3]; 2] {
        match self {
            Self::Christmas => [[0xff, 0xb2, 0x3e], [0xd8, 0x24, 0x2c]],
            Self::Halloween => [[0xff, 0x7a, 0x14], [0x7d, 0x2b, 0xff]],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Uniforms {
    rect: [f32; 4],
    state: [f32; 4],
    screen: [f32; 4],
    bats: [[f32; 4]; 5],
}

/// One moment, the same for every screen.
#[derive(Clone, Copy, Debug)]
pub(super) struct Now {
    /// As time, 0..1.
    pub grown: f32,
    pub fade: f32,
    /// Seconds, at the glow's own speed.
    pub clock: f64,
    /// How far things swing, 0..1.
    pub sway: f32,
    pub beat: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BranchPoint {
    at: [f32; 2],
    uv: [f32; 2],
    along: f32,
    layer: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Item {
    at: [f32; 4],
    hold: [f32; 4],
    moves: [f32; 4],
    more: [f32; 4],
    kind: u32,
    layer: u32,
}

/// `n` colour pictures from one WebP, one under the other.
fn pictures(gfx: &super::Gfx, webp: &[u8], n: u32) -> Result<wgpu::TextureView, image::ImageError> {
    let img = image::load_from_memory(webp)?.into_rgba8();
    let size = (img.width(), img.height() / n);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    Ok(texture::<4>(gfx, "season", img.as_raw(), size, format))
}

/// What every screen's garland shares. Only there while this glow is on.
pub(super) struct Kit {
    layout: wgpu::BindGroupLayout,
    branch: wgpu::RenderPipeline,
    thing: wgpu::RenderPipeline,
    smooth: wgpu::Sampler,
    round: wgpu::Sampler,
    pictures: wgpu::TextureView,
    branches: wgpu::TextureView,
}

impl Kit {
    pub fn new(
        gfx: &super::Gfx,
        season: Season,
        format: wgpu::TextureFormat,
    ) -> Result<Self, image::ImageError> {
        let device = &gfx.device;
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let picture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        };
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let uniforms = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let seen = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("season"),
            entries: &[
                entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, uniforms),
                entry(1, seen, sampler),
                entry(2, seen, picture),
                entry(3, seen, picture),
                entry(4, seen, sampler),
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("season.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("season.wgsl").into()),
        });
        let pipes = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("season"),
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
        let sampler = |address_mode_u| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("season"),
                address_mode_u,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        let sheet = match season {
            Season::Christmas => CHRISTMAS,
            Season::Halloween => HALLOWEEN,
        };
        Ok(Self {
            branch: pipeline(
                "branch_vs",
                "branch_fs",
                wgpu::VertexBufferLayout {
                    array_stride: size_of::<BranchPoint>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2, 1 => Float32x2, 2 => Float32, 3 => Uint32
                    ],
                },
            ),
            thing: pipeline(
                "thing_vs",
                "thing_fs",
                wgpu::VertexBufferLayout {
                    array_stride: size_of::<Item>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
                        4 => Uint32, 5 => Uint32
                    ],
                },
            ),
            smooth: sampler(wgpu::AddressMode::ClampToEdge),
            round: sampler(wgpu::AddressMode::Repeat),
            pictures: pictures(gfx, sheet, season.pictures())?,
            branches: pictures(gfx, BRANCHES, 2)?,
            layout,
        })
    }
}

/// The branches' ribbons, one after the other, and where each one ends.
fn ribbons(plan: &Plan) -> (Vec<BranchPoint>, Vec<u32>) {
    let mut points = Vec::new();
    let mut ends = Vec::new();
    for (layer, b) in plan.branches.iter().enumerate() {
        let last = (b.points.len() - 1) as f64;
        for (i, &([x, y], a, height)) in b.points.iter().enumerate() {
            let along = i as f64 / last;
            for side in [-0.5, 0.5] {
                points.push(BranchPoint {
                    at: [
                        (x - a.sin() * side * height) as f32,
                        (y + a.cos() * side * height) as f32,
                    ],
                    uv: [(along * b.laps) as f32, side as f32 + 0.5],
                    along: along as f32,
                    layer: layer as u32,
                });
            }
        }
        ends.push(points.len() as u32);
    }
    (points, ends)
}

fn items(plan: &Plan) -> Vec<Item> {
    plan.things
        .iter()
        .map(|t| Item {
            at: [t.at[0], t.at[1], t.size, t.turn].map(|v| v as f32),
            hold: [
                t.hold[0] as f32,
                t.hold[1] as f32,
                if t.flip { -1.0 } else { 1.0 },
                t.along as f32,
            ],
            moves: [t.sway, t.phase, t.string, 0.0].map(|v| v as f32),
            more: t.more.map(|v| v as f32),
            kind: t.kind as u32,
            layer: t.picture,
        })
        .collect()
}

/// One screen's garland.
pub(super) struct Garland {
    plan: Plan,
    /// The branches, if it has any, and where each one ends.
    branches: Option<(wgpu::Buffer, Vec<u32>)>,
    things: wgpu::Buffer,
    count: u32,
    /// Each strip window's own uniforms.
    strips: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
}

impl Garland {
    pub fn new(gfx: &super::Gfx, kit: &Kit, plan: Plan, strips: usize) -> Self {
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
                label: Some("season"),
                size: size_of::<Uniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let resources = [
                uniforms.as_entire_binding(),
                wgpu::BindingResource::Sampler(&kit.smooth),
                wgpu::BindingResource::TextureView(&kit.pictures),
                wgpu::BindingResource::TextureView(&kit.branches),
                wgpu::BindingResource::Sampler(&kit.round),
            ];
            let entries: Vec<_> = (0..)
                .zip(resources)
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
                .collect();
            let bind = gfx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("season"),
                layout: &kit.layout,
                entries: &entries,
            });
            (uniforms, bind)
        };
        let (points, ends) = ribbons(&plan);
        let items = items(&plan);
        Self {
            branches: (!points.is_empty())
                .then(|| (vertices("branches", bytemuck::cast_slice(&points)), ends)),
            things: vertices("season things", bytemuck::cast_slice(&items)),
            count: items.len() as u32,
            strips: (0..strips).map(strip).collect(),
            plan,
        }
    }

    /// This screen's uniforms for `now`; `set` puts each strip's place in.
    pub fn uniforms(&self, size: (u32, u32), now: Now) -> Uniforms {
        let grown = now.grown;
        let clock = now.clock.rem_euclid(ROUND);
        let mut bats = [[0.0; 4]; 5];
        for (slot, bat) in bats.iter_mut().zip(&self.plan.bats) {
            *slot = bat.at(&self.plan, clock);
        }
        Uniforms {
            rect: [0.0; 4],
            state: [
                grown * grown * (3.0 - 2.0 * grown),
                now.fade,
                clock as f32,
                now.sway,
            ],
            screen: [
                size.0 as f32,
                size.1 as f32,
                self.plan.unit as f32,
                now.beat,
            ],
            bats,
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
        if let Some((points, ends)) = &self.branches {
            pass.set_pipeline(&kit.branch);
            pass.set_vertex_buffer(0, points.slice(..));
            let mut start = 0;
            for end in ends {
                pass.draw(start..*end, 0..1);
                start = *end;
            }
        }
        pass.set_pipeline(&kit.thing);
        pass.set_vertex_buffer(0, self.things.slice(..));
        pass.draw(0..4, 0..self.count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_fit_their_textures() {
        for (webp, n, size) in [
            (CHRISTMAS, Season::Christmas.pictures(), (256, 256)),
            (HALLOWEEN, Season::Halloween.pictures(), (256, 256)),
            (BRANCHES, 2, (1536, 128)),
        ] {
            let img = image::load_from_memory(webp).expect("a picture");
            assert_eq!((img.width(), img.height()), (size.0, size.1 * n));
            assert!(img.color().has_alpha());
        }
    }

    /// Nothing may jump when the clock starts over: every speed in the shader
    /// is a whole number of hundredths.
    #[test]
    fn the_clock_starts_over_without_a_jump() {
        let shader = include_str!("season.wgsl");
        let mut speeds = 0;
        for part in shader
            .split("sin(t * ")
            .skip(1)
            .chain(shader.split("((t * ").skip(1))
        {
            let speed: f64 = part
                .split(|c: char| !(c.is_ascii_digit() || c == '.'))
                .next()
                .and_then(|n| n.parse().ok())
                .expect("a number");
            let turns = speed * ROUND / std::f64::consts::TAU;
            assert!((turns - turns.round()).abs() < 1e-6, "{speed}");
            speeds += 1;
        }
        assert!(speeds >= 12, "only {speeds} found");
    }

    /// What a frame costs the graphics card, next to the Roses:
    /// `VINE_SIZE=2560x1440 cargo test -p overlay --release a_frame_costs -- --ignored --nocapture`
    #[test]
    #[ignore = "needs a GPU"]
    fn a_frame_costs() {
        use crate::win::{Gfx, strip_rects, vine};
        let size = std::env::var("VINE_SIZE").unwrap_or("2560x1440".into());
        let (w, h) = size.split_once('x').expect("WxH");
        let size: (u32, u32) = (w.parse().expect("W"), h.parse().expect("H"));
        let format = wgpu::TextureFormat::Bgra8Unorm;
        for season in [None, Some(Season::Christmas), Some(Season::Halloween)] {
            let mut gfx = Gfx::new().expect("gpu");
            let (scale, bar) = (1.0, 48);
            let plan = season.map(|s| plan(s, Screen { size, scale, bar }));
            let roses = vine::plan(size);
            let reach = plan.as_ref().map_or(roses.reach(size), |p| p.reach(size));
            let rects = strip_rects(size, reach.ceil() as u32);
            let vine = gfx.plant(&roses, format, 4).expect("vine");
            let garland = plan.and_then(|p| gfx.decorate(p, format, 4));
            let targets: Vec<_> = rects
                .iter()
                .map(|(_, [_, _, w, h])| {
                    let target = gfx.device.create_texture(&wgpu::TextureDescriptor {
                        label: None,
                        size: wgpu::Extent3d {
                            width: *w,
                            height: *h,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                        view_formats: &[],
                    });
                    target.create_view(&Default::default())
                })
                .collect();
            let now = Now {
                grown: 1.0,
                fade: 1.0,
                clock: 3.0,
                sway: 1.0,
                beat: 0.5,
            };
            for (i, (_, r)) in rects.iter().enumerate() {
                let rect = r.map(|v| v as f32);
                match &garland {
                    Some(g) => g.set(&gfx, i, rect, g.uniforms(size, now)),
                    None => {
                        let u = vine::Uniforms::new(1.0, 1.0, 3.0, 1.0, [0.5; 3], 0.5);
                        vine.set(&gfx, i, rect, u);
                    }
                }
            }
            let mut took = 0.0;
            for frames in [50, 1000] {
                let start = std::time::Instant::now();
                for _ in 0..frames {
                    let mut enc = gfx.device.create_command_encoder(&Default::default());
                    for (i, view) in targets.iter().enumerate() {
                        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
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
                        match &garland {
                            Some(g) => g.draw(gfx.season.as_ref().expect("kit"), &mut pass, i),
                            None => vine.draw(gfx.vine.as_ref().expect("kit"), &mut pass, i),
                        }
                    }
                    gfx.queue.submit([enc.finish()]);
                }
                gfx.device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .expect("drawn");
                took = start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
            }
            let name = season.map_or("Roses".into(), |s| format!("{s:?}"));
            println!("{name}: {took:.3} ms a frame at {size:?}");
        }
    }

    /// Pictures of the four strips for a look at the design (see vine.rs):
    /// `VINE_OUT=folder VINE_SIZE=1920x1080 cargo test -p overlay season_frames -- --ignored`
    #[test]
    #[ignore = "needs a GPU and writes files"]
    fn season_frames() {
        use crate::win::{Gfx, strip_depth, strip_rects, vine};
        let out = std::path::PathBuf::from(std::env::var("VINE_OUT").expect("VINE_OUT"));
        let size = std::env::var("VINE_SIZE").unwrap_or("1920x1080".into());
        let (w, h) = size.split_once('x').expect("WxH");
        let size: (u32, u32) = (w.parse().expect("W"), h.parse().expect("H"));
        let bar = std::env::var("VINE_BAR").map_or(48, |b| b.parse().expect("px"));
        let format = wgpu::TextureFormat::Rgba8Unorm;
        for season in [Season::Christmas, Season::Halloween] {
            let effect = match season {
                Season::Christmas => crate::GlowEffect::Christmas,
                Season::Halloween => crate::GlowEffect::Halloween,
            };
            let mut gfx = Gfx::new().expect("gpu");
            gfx.pipeline(format);
            let screen = Screen {
                size,
                scale: 1.0,
                bar,
            };
            let plan = plan(season, screen);
            let light = vine::light_depth(size, 56.0);
            let reach = plan.reach(size);
            let depth = strip_depth(light).max(reach.ceil() as u32);
            println!(
                "{season:?}: reach {reach}, strips {depth}, {} things",
                plan.things.len()
            );
            let kit = Kit::new(&gfx, season, format).expect("kit");
            let garland = Garland::new(&gfx, &kit, plan, 4);
            for (name, grown, beat, clock) in [
                ("rest", 1.0, 0.0, 9.0),
                ("beat", 1.0, 1.0, 9.0),
                ("half", 0.5, 0.0, 2.0),
            ] {
                let now = Now {
                    grown,
                    fade: 1.0,
                    clock,
                    sway: 1.0,
                    beat,
                };
                let state = garland.uniforms(size, now);
                for (i, (_, r)) in strip_rects(size, depth).into_iter().enumerate() {
                    let rect = r.map(|v| v as f32);
                    let colors = crate::win::Palette::new(&season.light()).colors;
                    let u = crate::win::Uniforms {
                        rect,
                        screen: [size.0 as f32, size.1 as f32, light, 24.0],
                        anim: [3.0, 1.0, beat, 1.0],
                        mixing: [1.0, 2.0, 2.0, 0.0],
                        effects: [effect as u32 as f32, 1.0, 1.0, 0.5],
                        particles: [0.0, 0.0, 2.0, 1.0],
                        from_colors: colors,
                        to_colors: colors,
                    };
                    garland.set(&gfx, i, rect, state);
                    let pixels = vine::tests::frame(&gfx, (r[2], r[3]), format, &u, |pass| {
                        garland.draw(&kit, pass, i);
                    });
                    let file =
                        format!("{season:?}-{name}-{}-{}-{}-{}.rgba", r[0], r[1], r[2], r[3]);
                    std::fs::write(out.join(file), pixels).expect("written");
                }
            }
        }
    }
}
