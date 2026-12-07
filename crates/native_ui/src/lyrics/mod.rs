//! Native desktop lyrics: one thread with its own click-through window.
//!
//! ```text
//!  set(state) ─► channel + wake ─► lyrics thread
//!                                   ├─ song clock → current line; sleeps until the next one starts
//!                                   ├─ line change → old pair flies out, new one in (rise / fade)
//!                                   ├─ frames only while something moves (karaoke: while the line fills)
//!                                   ├─ shown = false → window hidden, pictures dropped
//!                                   └─ hidden IDLE_RELEASE → GPU + window released, thread ends
//! ```
//! Mirrors `app/src/routes/lyrics/+page.svelte` (the theme look).

mod draw;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Threading::{GetCurrentThreadId, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

pub(crate) use draw::render_rgba;
use draw::{Fly, Painter, Pair, STAGE_MS, stage_ease};

use crate::gpu::{self, Surface};
use crate::{LyricsState, LyricsStyle};

/// How long the thread keeps its window and GPU device while hidden
/// (paused, a game in front). Same grace as the web lyrics window.
const IDLE_RELEASE: Duration = Duration::from_secs(90);
const WM_WAKE: u32 = WM_APP + 1;

enum Msg {
    State(Box<LyricsState>),
    Hide,
}

struct Link {
    tx: Sender<Msg>,
    thread_id: u32,
}

static LINK: Mutex<Option<Link>> = Mutex::new(None);
/// Set when the native path failed: the app falls back to its web window.
static BROKEN: AtomicBool = AtomicBool::new(false);

pub(crate) fn available() -> bool {
    !BROKEN.load(Ordering::Relaxed)
}

pub(crate) fn hide() {
    if let Ok(link) = LINK.lock()
        && let Some(l) = link.as_ref()
        && l.tx.send(Msg::Hide).is_ok()
    {
        unsafe {
            let _ = PostThreadMessageW(l.thread_id, WM_WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

pub(crate) fn set(state: LyricsState) -> bool {
    if BROKEN.load(Ordering::Relaxed) {
        return false;
    }
    let Ok(mut link) = LINK.lock() else {
        return false;
    };
    if let Some(l) = link.as_ref() {
        if l.tx.send(Msg::State(Box::new(state.clone()))).is_ok() {
            unsafe {
                let _ = PostThreadMessageW(l.thread_id, WM_WAKE, WPARAM(0), LPARAM(0));
            }
            return true;
        }
        *link = None;
    }
    // Nothing on screen and nothing to show: don't start a thread for it.
    if !state.shown {
        return true;
    }
    let (tx, rx) = channel();
    let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel(1);
    let spawned = std::thread::Builder::new()
        .name("glowtune-native-lyrics".into())
        .spawn(move || {
            let mut msg = MSG::default();
            unsafe {
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            }
            let me = unsafe { GetCurrentThreadId() };
            let _ = ready_tx.send(me);
            if let Err(e) = run(rx) {
                tracing::warn!("native lyrics failed, using the web window: {e}");
                BROKEN.store(true, Ordering::Relaxed);
            }
            if let Ok(mut l) = LINK.lock()
                && l.as_ref().is_some_and(|l| l.thread_id == me)
            {
                *l = None;
            }
        });
    if spawned.is_err() {
        return false;
    }
    let Ok(thread_id) = ready_rx.recv() else {
        return false;
    };
    if tx.send(Msg::State(Box::new(state))).is_err() {
        return false;
    }
    *link = Some(Link { tx, thread_id });
    true
}

fn wall_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

/// Where the song is now (`np.positionAt()` + offset on the page).
fn position(s: &LyricsState) -> f64 {
    let c = &s.clock;
    let mut pos = c.position_ms;
    if c.playing {
        let rate = if c.rate > 0.0 { c.rate } else { 1.0 };
        pos += (wall_ms() - c.reported_at_ms).max(0.0) * rate;
    }
    match c.duration_ms {
        Some(d) if d > 0.0 && pos <= d + 3000.0 => pos.min(d),
        _ => pos,
    }
}

/// Index of the line active at `ms`, or None before the first.
fn line_at(s: &LyricsState, ms: f64) -> Option<usize> {
    let n = s.lines.partition_point(|l| l.time_ms <= ms);
    n.checked_sub(1)
}

/// One `{#key}` block of the page: a line pair entering, resting or leaving.
struct Layer {
    pair: Pair,
    index: usize,
    born: Instant,
    leaving: Option<Instant>,
}

/// The `.stage` opacity transition.
struct Stage {
    from: f32,
    to: f32,
    since: Instant,
}

impl Stage {
    fn at(&self, now: Instant) -> f32 {
        let t = now.duration_since(self.since).as_secs_f32() * 1000.0 / STAGE_MS;
        self.from + (self.to - self.from) * stage_ease(t.min(1.0))
    }

    fn moving(&self, now: Instant) -> bool {
        now.duration_since(self.since).as_secs_f32() * 1000.0 < STAGE_MS && self.from != self.to
    }

    fn go(&mut self, to: f32, now: Instant) {
        if to != self.to {
            *self = Stage {
                from: self.at(now),
                to,
                since: now,
            };
        }
    }
}

struct Lyrics {
    painter: Painter,
    surface: Option<Surface>,
    state: Option<LyricsState>,
    layers: Vec<Layer>,
    /// (line index, re-plan count) of the pair on screen.
    key: Option<(usize, u64)>,
    plans: u64,
    stage: Stage,
    on_screen: bool,
    dirty: bool,
}

fn run(rx: Receiver<Msg>) -> Result<()> {
    let started = Instant::now();
    let painter = Painter::new()?;
    let surface = gpu::make_window(&painter.gpu.d3d, w!("GlowtuneNativeLyrics"))?;
    tracing::debug!(
        "native lyrics ready in {:.1} ms (GPU device + window)",
        started.elapsed().as_secs_f64() * 1000.0
    );
    let now = Instant::now();
    let mut ly = Lyrics {
        painter,
        surface: Some(surface),
        state: None,
        layers: Vec::new(),
        key: None,
        plans: 0,
        stage: Stage {
            from: 0.0,
            to: 0.0,
            since: now,
        },
        on_screen: false,
        dirty: false,
    };
    let mut hidden_since: Option<Instant> = None;
    let mut carry: Option<Msg> = None;

    loop {
        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        loop {
            let next = match carry.take() {
                Some(m) => Ok(m),
                None => rx.try_recv(),
            };
            match next {
                Ok(Msg::State(s)) => ly.take(*s)?,
                Ok(Msg::Hide) => {
                    if let Some(mut s) = ly.state.take() {
                        s.shown = false;
                        ly.take(s)?;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }

        let now = Instant::now();
        let timeout = if ly.on_screen {
            hidden_since = None;
            ly.tick(now)?;
            let moving = ly.moving(now);
            if ly.dirty || moving {
                ly.paint(now)?;
                ly.dirty = false;
            }
            if moving {
                // Present waited for the next refresh: draw the next frame.
                continue;
            }
            ly.next_line_in()
        } else {
            let since = *hidden_since.get_or_insert(now);
            if now.duration_since(since) >= IDLE_RELEASE {
                let Ok(mut link) = LINK.lock() else {
                    return Ok(());
                };
                match rx.try_recv() {
                    Ok(m) => {
                        drop(link);
                        carry = Some(m);
                        continue;
                    }
                    Err(_) => {
                        *link = None;
                        drop(ly.surface.take());
                        tracing::debug!("native lyrics idle: window and GPU device released");
                        return Ok(());
                    }
                }
            }
            Some(IDLE_RELEASE - now.duration_since(since))
        };
        let ms = timeout
            .map(|d| d.as_millis().clamp(1, u32::MAX as u128) as u32)
            .unwrap_or(INFINITE);
        unsafe {
            MsgWaitForMultipleObjects(None, false, ms, QS_ALLINPUT);
        }
    }
}

impl Lyrics {
    fn surface(&mut self) -> &mut Surface {
        self.surface.as_mut().expect("surface")
    }

    /// A new state from the app.
    fn take(&mut self, s: LyricsState) -> Result<()> {
        let now = Instant::now();
        let old = self.state.take();
        let look_changed = old.as_ref().is_none_or(|o| {
            o.look != s.look
                || (o.place.width, o.place.height, o.place.scale)
                    != (s.place.width, s.place.height, s.place.scale)
        });
        let lines_changed = old.as_ref().is_none_or(|o| o.lines != s.lines);
        let clock_changed = old.as_ref().is_none_or(|o| o.clock != s.clock);
        let moved = old.as_ref().is_none_or(|o| o.place != s.place);
        let was_shown = self.on_screen;
        self.state = Some(s);

        if !self.state.as_ref().expect("state").shown {
            if was_shown {
                let surf = self.surface();
                unsafe {
                    let _ = ShowWindow(surf.hwnd, SW_HIDE);
                }
                surf.clear();
            }
            self.on_screen = false;
            self.layers.clear();
            self.key = None;
            self.stage = Stage {
                from: 0.0,
                to: 0.0,
                since: now,
            };
            return Ok(());
        }
        if look_changed && !self.layers.is_empty() {
            // New colors / font / size apply at once, like CSS variables.
            self.rebuild()?;
        }
        if clock_changed || lines_changed {
            // The page re-plans; karaoke re-keys so its fill restarts there.
            self.plans += 1;
        }
        if moved || !was_shown {
            self.place()?;
        }
        self.tick(now)?;
        if !was_shown {
            self.on_screen = true;
            self.dirty = true;
            self.paint(now)?;
            gpu::show_topmost(self.surface().hwnd);
        }
        // The gate re-sends the same state every 500 ms and on every report:
        // only a real change costs a frame (a line change is marked by tick).
        if look_changed || lines_changed || clock_changed || moved {
            self.dirty = true;
        }
        Ok(())
    }

    fn place(&mut self) -> Result<()> {
        let p = self.state.as_ref().expect("state").place;
        let (w, h) = draw::device_size((p.width, p.height), p.scale);
        let hwnd = self.surface().hwnd;
        unsafe {
            SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                p.x,
                p.y,
                w as i32,
                h as i32,
                SWP_NOACTIVATE,
            )
        }
    }

    fn style(&self) -> LyricsStyle {
        self.state
            .as_ref()
            .map_or(LyricsStyle::Rise, |s| s.look.style)
    }

    fn pair_for(&mut self, index: usize) -> Result<Pair> {
        let s = self.state.as_ref().expect("state");
        let now = s.lines[index].text.clone();
        let next = s.lines.get(index + 1).map(|l| l.text.clone());
        let look = s.look.clone();
        let size = (s.place.width, s.place.height);
        let scale = s.place.scale;
        self.painter
            .prepare(&now, next.as_deref(), &look, size, scale)
    }

    /// Re-rasterises the pairs on screen for a new look (no animation restart).
    fn rebuild(&mut self) -> Result<()> {
        let mut layers = std::mem::take(&mut self.layers);
        for l in &mut layers {
            l.pair = self.pair_for(l.index)?;
        }
        self.layers = layers;
        Ok(())
    }

    /// Follows the clock: a new line (or a karaoke re-plan) swaps the pair.
    fn tick(&mut self, now: Instant) -> Result<()> {
        let Some(s) = self.state.as_ref() else {
            return Ok(());
        };
        let fly = Fly::of(s.look.style);
        let index = line_at(s, position(s));
        let karaoke = s.look.style == LyricsStyle::Karaoke;
        let key = index.map(|i| (i, if karaoke { self.plans } else { 0 }));
        let visible = s.clock.playing && index.is_some();
        if key != self.key {
            for l in &mut self.layers {
                if l.leaving.is_none() {
                    l.leaving = Some(now);
                }
            }
            if let Some(i) = index {
                let pair = self.pair_for(i)?;
                self.layers.push(Layer {
                    pair,
                    index: i,
                    born: now,
                    leaving: None,
                });
            }
            self.key = key;
            self.dirty = true;
        }
        // Finished outros leave the page.
        self.layers.retain(|l| {
            l.leaving
                .is_none_or(|t| now.duration_since(t).as_secs_f32() * 1000.0 < fly.leave_ms)
        });
        self.stage.go(if visible { 1.0 } else { 0.0 }, now);
        Ok(())
    }

    /// Karaoke fill of line `i` now (0..1).
    fn fill(&self, i: usize) -> f32 {
        let s = self.state.as_ref().expect("state");
        let start = s.lines[i].time_ms;
        let len = s
            .lines
            .get(i + 1)
            .map_or(4000.0, |n| n.time_ms - start)
            .max(1.0);
        ((position(s) - start) / len).clamp(0.0, 1.0) as f32
    }

    fn moving(&self, now: Instant) -> bool {
        let fly = Fly::of(self.style());
        let ms = |t: Instant| now.duration_since(t).as_secs_f32() * 1000.0;
        let playing = self.state.as_ref().is_some_and(|s| s.clock.playing);
        self.stage.moving(now)
            || self.layers.iter().any(|l| match l.leaving {
                Some(t) => ms(t) < fly.leave_ms,
                None => ms(l.born) < fly.enter_ms,
            })
            || (self.style() == LyricsStyle::Karaoke
                && playing
                && self
                    .layers
                    .iter()
                    .any(|l| l.leaving.is_none() && self.fill(l.index) < 1.0))
    }

    /// Time until the next line starts (re-checked then), if playing.
    fn next_line_in(&self) -> Option<Duration> {
        let s = self.state.as_ref()?;
        if !s.clock.playing {
            return None;
        }
        let pos = position(s);
        let next = match line_at(s, pos) {
            Some(i) => s.lines.get(i + 1)?,
            None => s.lines.first()?,
        };
        let rate = if s.clock.rate > 0.0 {
            s.clock.rate
        } else {
            1.0
        };
        let wait = ((next.time_ms - pos) / rate).max(16.0);
        Some(Duration::from_secs_f64(wait / 1000.0))
    }

    fn paint(&mut self, now: Instant) -> Result<()> {
        tracing::trace!("native lyrics frame");
        let s = self.state.as_ref().expect("state");
        let p = s.place;
        let (w, h) = draw::device_size((p.width, p.height), p.scale);
        let fly = Fly::of(s.look.style);
        let karaoke = s.look.style == LyricsStyle::Karaoke;
        let stage = self.stage.at(now);
        let d3d = self.painter.gpu.d3d.clone();
        let sc = self.surface().swapchain_for(&d3d, w, h, p.scale)?;
        let ctx = self.painter.gpu.ctx.clone();
        let target = gpu::back_buffer(&ctx, &sc, p.scale)?;
        unsafe {
            ctx.SetTarget(&target);
            ctx.SetDpi(96.0 * p.scale, 96.0 * p.scale);
            ctx.BeginDraw();
            ctx.Clear(Some(&D2D1_COLOR_F::default()));
            let ms = |t: Instant| now.duration_since(t).as_secs_f32() * 1000.0;
            if stage > 0.0 {
                let group = stage < 1.0;
                if group {
                    draw::push_opacity(&ctx, stage);
                }
                // Leaving pairs first: the new one is later in the page.
                for l in self.layers.iter().filter(|l| l.leaving.is_some()) {
                    let (dy, op) = fly.leave(ms(l.leaving.expect("leaving")));
                    let fill = karaoke.then(|| self.fill(l.index));
                    self.painter.draw_pair(&l.pair, dy, op, fill)?;
                }
                for l in self.layers.iter().filter(|l| l.leaving.is_none()) {
                    let (dy, op) = fly.enter(ms(l.born));
                    let fill = karaoke.then(|| self.fill(l.index));
                    self.painter.draw_pair(&l.pair, dy, op, fill)?;
                }
                if group {
                    ctx.PopLayer();
                }
            }
            ctx.EndDraw(None, None)?;
            ctx.SetTarget(None);
            sc.Present(1, DXGI_PRESENT(0)).ok()?;
        }
        Ok(())
    }
}
