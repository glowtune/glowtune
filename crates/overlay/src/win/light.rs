//! The notch's light (see `light.wgsl`): it answers something that happened
//! (an AI agent starts, needs you or is done, a reminder's time is up), never
//! the beat.
//!
//! ```text
//!  cue ─► the line spreads along the top edge (a strip window)
//!     └─► the wave runs over the screen (a whole-screen window, gone after
//!         1.35 s: that size is only paid for while it's seen)
//!  work: fades by itself after 12 s     done: after 3 s
//!  ask, a reminder: pulses, then stands still (no frames drawn) until answered
//!  volume: lit from the left up to the level, over any of those, 2 s
//! ```
//!
//! Its windows sit right under the notch's, take no clicks, and exist only
//! while there is light. It works with the glow switched off and no music,
//! and never touches `LIT` (that would start the beat capture).

use super::*;
use crate::{LightCue, LightShape, LightTone};

/// How often to look for a full-screen app while it's lit.
const LOOK: Duration = Duration::from_secs(1);
const FRAME: Duration = Duration::from_micros(16_667);
/// How long the wave runs, seconds.
const WAVE: f32 = 1.35;
/// The strip's depth in page px: the tallest card and the light under it.
const DEPTH: f32 = 340.0;
/// The work light starts to fade here, seconds.
const WORK_FADES: f32 = 12.0;
/// The ask light stands still from here, seconds.
const ASK_STILL: f32 = 12.0;
/// The volume stays this long after its last change, seconds.
const VOLUME_STAYS: f32 = 1.5;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LightUniforms {
    rect: [f32; 4],
    space: [f32; 4],
    notch: [f32; 4],
    first: [f32; 4],
    second: [f32; 4],
    level: [f32; 4],
}

fn colors(tone: LightTone) -> ([f32; 3], [f32; 3]) {
    match tone {
        LightTone::Work => ([0.42, 0.62, 1.0], [0.62, 0.5, 1.0]),
        LightTone::Ask => ([1.0, 0.66, 0.22], [1.0, 0.42, 0.2]),
        LightTone::Done => ([0.4, 0.95, 0.62], [0.35, 0.8, 0.95]),
        LightTone::Bell(picked) => pair(picked),
    }
}

/// A picked color as light: a little richer, and its neighbour on the color
/// wheel (warm ones turn towards red, the others away from it).
fn pair(picked: [u8; 3]) -> ([f32; 3], [f32; 3]) {
    let [r, g, b] = picked.map(|c| f32::from(c) / 255.0);
    let v = r.max(g).max(b);
    let d = v - r.min(g).min(b);
    let hue = 60.0
        * if d <= 0.0 {
            0.0
        } else if v == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if v == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
    let s = (if v > 0.0 { d / v } else { 0.0 } * 1.35).min(1.0);
    let v = v.max(0.95);
    let at = |hue: f32| {
        [5.0, 3.0, 1.0].map(|n: f32| {
            let k = (n + hue / 60.0).rem_euclid(6.0);
            v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
        })
    };
    (at(hue), at(hue + if hue < 70.0 { -18.0 } else { 18.0 }))
}

fn ease(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

/// The line's brightness `t` seconds in; `None` once it's over.
fn line_level(tone: LightTone, t: f32) -> Option<f32> {
    let rise = (t / 0.18).clamp(0.0, 1.0);
    let level = match tone {
        LightTone::Work => {
            (1.0 - 0.45 * ((t - 1.4) / 1.6).clamp(0.0, 1.0)) * (1.0 - ease((t - WORK_FADES) / 2.0))
        }
        LightTone::Done => 1.0 - ease((t - 1.7) / 1.1),
        LightTone::Ask | LightTone::Bell(_) => {
            let calm = 1.0 - ease((t - ASK_STILL + 3.0) / 3.0);
            0.75 + 0.25 * (t * 3.4).cos() * calm
        }
    };
    (level > 0.0).then_some(rise * level)
}

/// Whether the light looks different from one frame to the next.
fn moving(tone: LightTone, t: f32) -> bool {
    match tone {
        LightTone::Work => !(9.0..WORK_FADES).contains(&t),
        LightTone::Ask | LightTone::Bell(_) => t < ASK_STILL,
        LightTone::Done => true,
    }
}

/// The travelling spot slows to a stop, so a still frame is never a jump.
fn flow(t: f32) -> f32 {
    if t < 3.0 {
        t
    } else {
        3.0 + 1.5 * (1.0 - (-(t - 3.0) / 1.5).exp())
    }
}

/// The wave's (radius, brightness) `t` seconds in, `far` = the screen's corner.
fn wave_at(t: f32, far: f32) -> Option<(f32, f32)> {
    let p = t / WAVE;
    (p < 1.0).then(|| {
        (
            far * (0.35 * p + 0.65 * p * p),
            (t / 0.1).min(1.0) * (1.0 - p).powf(0.8),
        )
    })
}

/// The volume, shown as light.
struct Volume {
    level: f32,
    /// What's drawn: follows `level`.
    shown: f32,
    colors: [[f32; 3]; 2],
    start: Instant,
    /// The last change, and the last frame.
    changed: Instant,
    drawn: Instant,
}

impl Volume {
    /// (brightness, how far it's filled, seconds in) now; `None` once over.
    fn look(&mut self, now: Instant) -> Option<(f32, f32, f32)> {
        let since = |t: Instant| now.saturating_duration_since(t).as_secs_f32();
        let left = 1.0 - ease((since(self.changed) - VOLUME_STAYS) / 0.5);
        if left <= 0.0 {
            return None;
        }
        self.shown += (self.level - self.shown) * (1.0 - (-since(self.drawn) / 0.05).exp());
        self.drawn = now;
        let t = since(self.start);
        Some(((t / 0.12).min(1.0) * left, self.shown, t))
    }
}

struct Run {
    cue: LightCue,
    /// The first frame's time (set as it's drawn: waking the GPU up must not
    /// eat the start of the wave).
    start: Option<Instant>,
    /// Fading out since.
    end: Option<Instant>,
    wave: Option<Strip>,
}

#[derive(Default)]
pub(super) struct Light {
    shape: Option<LightShape>,
    run: Option<Run>,
    volume: Option<Volume>,
    line: Option<Strip>,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    /// When the next frame is due; `None` = it stands still.
    next_frame: Option<Instant>,
    /// The last look for a full-screen app, and the last frame.
    looked: Option<Instant>,
    drawn: Option<Instant>,
    /// The notch moved or changed size: draw even if the light stands still.
    dirty: bool,
}

impl Light {
    pub(super) fn active(&self) -> bool {
        self.run.is_some() || self.volume.is_some()
    }

    pub(super) fn set_shape(&mut self, shape: LightShape) {
        if self.shape != Some(shape) {
            if self.shape.is_some_and(|s| s.area != shape.area) {
                // Another screen, or another size: new windows.
                self.line = None;
                if let Some(run) = &mut self.run {
                    run.wave = None;
                    run.cue.wave = false;
                }
            }
            self.shape = Some(shape);
            self.dirty = true;
        }
    }

    pub(super) fn cue(&mut self, cue: Option<LightCue>, now: Instant) {
        self.dirty = true;
        match cue {
            Some(cue) => {
                // News from an agent goes first.
                self.volume = None;
                self.run = Some(Run {
                    cue,
                    start: None,
                    end: None,
                    wave: None,
                })
            }
            None => {
                if let Some(run) = &mut self.run {
                    run.end.get_or_insert(now);
                }
            }
        }
    }

    pub(super) fn volume(&mut self, level: f32, colors: [[u8; 3]; 2], now: Instant) {
        let level = level.clamp(0.0, 1.0);
        let colors = colors.map(|c| c.map(|v| f32::from(v) / 255.0));
        self.dirty = true;
        self.next_frame = Some(now);
        match &mut self.volume {
            Some(v) => (v.level, v.colors, v.changed) = (level, colors, now),
            None => {
                self.volume = Some(Volume {
                    level,
                    shown: level,
                    colors,
                    start: now,
                    changed: now,
                    drawn: now,
                })
            }
        }
    }

    /// Everything goes, windows and pipeline (they belong to the GPU device).
    fn stop(&mut self) {
        self.run = None;
        self.volume = None;
        self.line = None;
        self.next_frame = None;
        self.looked = None;
        self.drawn = None;
    }

    /// Its windows, shown or not: the glow stays under them too.
    pub(super) fn windows(&self) -> Vec<isize> {
        let wave = self.run.as_ref().and_then(|r| r.wave.as_ref());
        [self.line.as_ref(), wave]
            .into_iter()
            .flatten()
            .filter_map(|s| hwnd_of(&s.window))
            .map(|h| h.0 as isize)
            .collect()
    }

    pub(super) fn forget_gpu(&mut self) {
        self.stop();
        self.pipeline = None;
    }
}

/// Windows' "Animation effects" switch.
fn animations_on() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut on = windows::core::BOOL(1);
    // SAFETY: reads one BOOL into a local of that size.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut on).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_err() || on.as_bool()
}

/// Shows a window without focus, right under the notch's.
fn show_under(window: &Window, notch: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_TOPMOST, IsWindowVisible, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
        SWP_SHOWWINDOW, SetWindowPos,
    };
    let Some(hwnd) = hwnd_of(window) else { return };
    let notch = HWND(notch as *mut _);
    // SAFETY: z-order and visibility of our own window; a gone notch handle
    // just reads as not visible.
    unsafe {
        let after = if IsWindowVisible(notch).as_bool() {
            notch
        } else {
            HWND_TOPMOST
        };
        let _ = SetWindowPos(
            hwnd,
            Some(after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
        );
    }
}

impl App {
    /// Moves the light on. Returns when it needs to be looked at again.
    pub(super) fn step_light(
        &mut self,
        event_loop: &ActiveEventLoop,
        now: Instant,
    ) -> Option<Instant> {
        if !self.light.active() {
            return None;
        }
        let Some(shape) = self.light.shape else {
            self.light.stop();
            return None;
        };
        // Once a second (it can stand still for minutes): never over a game.
        let looked = self.light.looked.filter(|at| now < *at + LOOK);
        if looked.is_none() {
            if fullscreen_monitor_origin() == Some(shape.monitor) {
                self.light.stop();
                return None;
            }
            self.light.looked = Some(now);
        }
        let look_again = looked.unwrap_or(now) + LOOK;
        // The notch's motion redraws a still light too, 60 times a second at most.
        let moved = self
            .light
            .dirty
            .then(|| self.light.drawn.map_or(now, |at| at + FRAME));
        let due = match (self.light.next_frame, moved) {
            (Some(a), Some(b)) => a.min(b),
            (Some(at), None) | (None, Some(at)) => at,
            (None, None) => return Some(look_again),
        };
        if now < due {
            return Some(due.min(look_again));
        }
        if !self.wake_gpu() {
            self.light.stop();
            return None;
        }
        match self.draw_light(event_loop, now, shape) {
            Ok(next) => {
                if !self.light.active() {
                    self.light.stop();
                    return None;
                }
                self.light.next_frame = next;
                self.light.drawn = Some(now);
                self.light.dirty = false;
                Some(next.map_or(look_again, |at| at.min(look_again)))
            }
            Err(e) => {
                tracing::warn!("notch light: {e}");
                self.light.stop();
                None
            }
        }
    }

    /// Draws one frame. `Ok(None)`: nothing more to draw until a new cue.
    fn draw_light(
        &mut self,
        event_loop: &ActiveEventLoop,
        now: Instant,
        shape: LightShape,
    ) -> Result<Option<Instant>> {
        let (Some(gfx), light) = (self.gfx.as_mut(), &mut self.light) else {
            return Ok(None);
        };
        let volume = light
            .volume
            .as_mut()
            .and_then(|v| Some((v.look(now)?, v.colors)));
        if volume.is_none() && light.volume.take().is_some() && light.run.is_none() {
            return Ok(None);
        }
        let first = light.run.as_ref().is_some_and(|r| r.start.is_none());
        let (x, y, w, h) = shape.area;
        let scale = shape.scale.max(0.2);
        let place = MonitorInfo {
            name: "notch light".into(),
            primary: true,
            position: (x, y),
            size: (w, h),
            scale: scale as f64,
        };
        let mut show_line = false;
        if light.line.is_none() {
            let depth = ((DEPTH * scale) as u32).clamp(1, h.max(1));
            light.line = Some(create_strip(
                event_loop,
                gfx,
                &place,
                Edge::Top,
                [0, 0, w, depth],
            )?);
            show_line = true;
        }
        if first
            && volume.is_none()
            && let Some(run) = light.run.as_mut()
            && run.cue.wave
            && animations_on()
        {
            run.wave = Some(create_strip(
                event_loop,
                gfx,
                &place,
                Edge::Top,
                [0, 0, w, h],
            )?);
        }
        let Some(line) = light.line.as_mut() else {
            return Ok(None);
        };
        let format = line.config.format;
        if light.pipeline.as_ref().is_none_or(|(f, _)| *f != format) {
            let shader = gfx
                .device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("light.wgsl"),
                    source: wgpu::ShaderSource::Wgsl(include_str!("../light.wgsl").into()),
                });
            light.pipeline = Some((format, gfx.make_pipeline("light", &shader, format)));
        }
        let Some((_, pipeline)) = &light.pipeline else {
            return Ok(None);
        };

        let size = (w as f32 / scale, h as f32 / scale);
        let notch = [
            shape.rect[0] + shape.rect[2] / 2.0,
            shape.rect[1],
            shape.rect[2],
            shape.rect[3],
        ];
        if let Some(((level, filled, t), [[ar, ag, ab], [br, bg, bb]])) = volume {
            // An agent's light goes on under it, without its wave.
            if let Some(run) = light.run.as_mut() {
                run.wave = None;
                run.start.get_or_insert(now);
            }
            // The island has no line along the screen: its own outline fills.
            let upto = if shape.island {
                shape.rect[0] + shape.rect[2] * filled
            } else {
                size.0 * filled
            };
            let u = LightUniforms {
                rect: [0.0, 0.0, scale, 0.0],
                space: [size.0, size.1, flow(t), f32::from(shape.island)],
                notch,
                first: [ar, ag, ab, shape.radius],
                second: [br, bg, bb, 1e5],
                level: [level, 0.0, 0.0, upto + 1.0],
            };
            draw_strip(gfx, line, pipeline, bytemuck::bytes_of(&u));
            if show_line {
                show_under(&line.window, shape.above);
            }
            return Ok(Some(now + FRAME));
        }
        let Some(run) = light.run.as_mut() else {
            return Ok(None);
        };

        // Making the windows (and waking the GPU) took a while: from now.
        let start = *run.start.get_or_insert_with(Instant::now);
        let now = now.max(start);
        let t = now.duration_since(start).as_secs_f32();
        let leaving = run.end.map_or(1.0, |e| {
            1.0 - now.saturating_duration_since(e).as_secs_f32() / 0.7
        });
        let wave = wave_at(t, (size.0 / 2.0).hypot(size.1)).filter(|_| run.wave.is_some());
        let level = line_level(run.cue.tone, t).filter(|_| leaving > 0.0);
        if level.is_none() && wave.is_none() {
            light.run = None;
            return Ok(None);
        }
        let ([ar, ag, ab], [br, bg, bb]) = colors(run.cue.tone);
        let spread = if run.cue.fresh {
            60.0 + size.0 * 0.75 * ease(t / 1.1)
        } else {
            1e5
        };
        let (radius, strength) = wave.unwrap_or_default();
        let mut u = LightUniforms {
            rect: [0.0, 0.0, scale, 0.0],
            space: [size.0, size.1, flow(t), f32::from(shape.island)],
            notch,
            first: [ar, ag, ab, shape.radius],
            second: [br, bg, bb, spread],
            level: [
                level.unwrap_or(0.0) * leaving.max(0.0),
                radius,
                strength * leaving.max(0.0),
                0.0,
            ],
        };
        let mut again = !draw_strip(gfx, line, pipeline, bytemuck::bytes_of(&u));
        if show_line {
            show_under(&line.window, shape.above);
        }
        if wave.is_some()
            && let Some(sheet) = &run.wave
        {
            u.rect[3] = 1.0;
            again |= !draw_strip(gfx, sheet, pipeline, bytemuck::bytes_of(&u));
            if first {
                show_under(&sheet.window, shape.above);
            }
        } else {
            run.wave = None;
        }

        // 60 frames a second while it runs, half of that once it only glows.
        let busy = moving(run.cue.tone, t) || run.end.is_some() || wave.is_some() || again;
        Ok(if busy {
            let fps = if t < 3.0 { 60.0 } else { 30.0 };
            Some(now + Duration::from_secs_f64(1.0 / fps))
        } else if run.cue.tone == LightTone::Work {
            Some(start + Duration::from_secs_f32(WORK_FADES))
        } else {
            None
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_and_done_end_by_themselves_and_ask_stays() {
        assert!(line_level(LightTone::Work, 5.0).unwrap() > 0.4);
        assert!(line_level(LightTone::Work, WORK_FADES + 2.0).is_none());
        assert!(line_level(LightTone::Done, 1.0).is_some());
        assert!(line_level(LightTone::Done, 2.9).is_none());
        let still = line_level(LightTone::Ask, 600.0).unwrap();
        assert!((still - 0.75).abs() < 1e-3);
    }

    #[test]
    fn a_reminder_lights_up_in_its_own_color() {
        let near = |a: [f32; 3], b: [i32; 3]| {
            a.iter()
                .zip(b)
                .all(|(x, y)| ((x * 255.0).round() as i32 - y).abs() <= 1)
        };
        // Amber, blue and pink, as in the approved design.
        for (picked, a, b) in [
            ([255, 181, 71], [255, 155, 7], [255, 81, 7]),
            ([116, 172, 255], [67, 143, 255], [67, 87, 255]),
            ([255, 141, 199], [255, 101, 179], [255, 101, 133]),
        ] {
            let (x, y) = colors(LightTone::Bell(picked));
            assert!(near(x, a) && near(y, b), "{picked:?}: {x:?} {y:?}");
        }
        // Grey, white and black stay plain light, never NaN.
        for c in [0, 128, 255] {
            let (x, y) = colors(LightTone::Bell([c; 3]));
            assert!(x == y && x[0] == x[1] && x[1] == x[2] && x[0] >= 0.95);
        }
        assert_eq!(
            line_level(LightTone::Bell([1, 2, 3]), 600.0),
            line_level(LightTone::Ask, 600.0)
        );
        assert!(!moving(LightTone::Bell([1, 2, 3]), ASK_STILL));
    }

    #[test]
    fn a_still_light_draws_no_frames() {
        assert!(moving(LightTone::Work, 1.0));
        assert!(!moving(LightTone::Work, 10.0));
        assert!(moving(LightTone::Work, WORK_FADES + 1.0));
        assert!(!moving(LightTone::Ask, ASK_STILL));
        // ...and it stops where it stood: the pulse and the spot have settled.
        let a = line_level(LightTone::Ask, ASK_STILL).unwrap();
        let b = line_level(LightTone::Ask, ASK_STILL + 100.0).unwrap();
        assert!((a - b).abs() < 1e-3 && (flow(9.0) - flow(99.0)).abs() < 0.05);
    }

    #[test]
    fn the_volume_light_follows_the_level_and_goes() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut l = Light::default();
        l.volume(0.4, [[255, 0, 0], [0, 0, 255]], t);
        l.volume(0.6, [[255, 0, 0], [0, 0, 255]], at(300));
        let v = l.volume.as_mut().unwrap();
        let (_, filled, _) = v.look(at(320)).unwrap();
        assert!(filled > 0.4 && filled < 0.6);
        let (bright, filled, _) = v.look(at(900)).unwrap();
        assert!(bright > 0.99 && (filled - 0.6).abs() < 0.01);
        // 2 s after the last change it's over.
        assert!(v.look(at(2310)).is_none());
        // An agent's news replaces it.
        l.cue(
            Some(LightCue {
                tone: LightTone::Ask,
                fresh: true,
                wave: true,
            }),
            at(400),
        );
        assert!(l.volume.is_none() && l.active());
    }

    #[test]
    fn the_wave_crosses_the_screen_and_is_gone() {
        assert_eq!(wave_at(0.0, 1000.0), Some((0.0, 0.0)));
        let (r, a) = wave_at(WAVE * 0.99, 1000.0).unwrap();
        assert!(r > 960.0 && a < 0.05);
        assert_eq!(wave_at(WAVE, 1000.0), None);
    }

    #[test]
    fn light_shader_validates() {
        let shader = wgpu::naga::front::wgsl::parse_str(include_str!("../light.wgsl"))
            .expect("valid light shader syntax");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&shader)
        .expect("valid light shader types and bindings");
    }

    /// Draws the light without a window, to look at it:
    /// `LIGHT_OUT=dir cargo test -p overlay light_frames -- --ignored`
    /// (raw premultiplied RGBA, 1920 x 1080).
    #[test]
    #[ignore = "needs a GPU and writes files"]
    fn light_frames() {
        let out = std::path::PathBuf::from(std::env::var("LIGHT_OUT").expect("LIGHT_OUT"));
        let mut gfx = Gfx::new().expect("gpu");
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let shader = gfx
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(include_str!("../light.wgsl").into()),
            });
        let pipeline = gfx.make_pipeline("light", &shader, format);
        let (w, h) = (1920u32, 1080u32);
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
        let view = target.create_view(&Default::default());
        let uniforms = gfx.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = gfx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &gfx.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let pixels = gfx.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (w * h * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        for (name, tone, t, part, island) in [
            ("edge-work", LightTone::Work, 0.5, 0.0, 0.0),
            ("wave-work", LightTone::Work, 0.5, 1.0, 0.0),
            ("edge-ask", LightTone::Ask, 2.0, 0.0, 0.0),
            ("wave-ask", LightTone::Ask, 0.9, 1.0, 0.0),
            ("edge-island", LightTone::Done, 1.0, 0.0, 1.0),
            ("volume", LightTone::Ask, 2.0, 0.0, 0.0),
        ] {
            let size = (w as f32, h as f32);
            let ([ar, ag, ab], [br, bg, bb]) = colors(tone);
            let (radius, strength) = wave_at(t, (size.0 / 2.0).hypot(size.1)).unwrap_or_default();
            let u = LightUniforms {
                rect: [0.0, 0.0, 1.0, part],
                space: [size.0, size.1, flow(t), island],
                notch: [960.0, island * 10.0, 230.0, 34.0],
                first: [ar, ag, ab, 17.0],
                second: [br, bg, bb, 60.0 + size.0 * 0.75 * ease(t / 1.1)],
                level: [
                    line_level(tone, t).unwrap(),
                    radius,
                    strength,
                    if name == "volume" { size.0 * 0.6 } else { 0.0 },
                ],
            };
            gfx.queue.write_buffer(&uniforms, 0, bytemuck::bytes_of(&u));
            let mut enc = gfx.device.create_command_encoder(&Default::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &bind, &[]);
                pass.draw(0..3, 0..1);
            }
            enc.copy_texture_to_buffer(
                target.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &pixels,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * 4),
                        rows_per_image: None,
                    },
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            gfx.queue.submit([enc.finish()]);
            pixels
                .slice(..)
                .map_async(wgpu::MapMode::Read, |r| r.unwrap());
            gfx.device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("drawn");
            std::fs::write(
                out.join(format!("{name}.rgba")),
                &*pixels.slice(..).get_mapped_range().expect("mapped"),
            )
            .expect("written");
            pixels.unmap();
        }
        gfx.pipeline = None;
    }

    #[test]
    fn light_uniforms_fit_the_strip_buffer() {
        // 6 vec4, in the buffer every strip has for the glow's uniforms.
        assert_eq!(std::mem::size_of::<LightUniforms>(), 6 * 16);
        assert!(std::mem::size_of::<LightUniforms>() <= std::mem::size_of::<Uniforms>());
    }
}
