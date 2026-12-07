//! Edge glow: album palette → overlay, and beat energy while playing.
//!
//! ```text
//!  hub ──art bytes──► Glow::palette_for ──► extract palette (cached)
//!  hub ──colors─────► Shared::refresh_glow_palette ──► Overlay::set_palette
//!  hub ──playing────► Glow::on_playing ─┬─► Overlay::set_playing (fade in / out)
//!                                       └─► beat thread: start / stop capture
//!
//!  beat thread (only while playing, and only while the glow is on screen or
//!  a wallpaper wants kicks: not for a glow that's off or behind a game):
//!   LoopbackCapture ─samples─► BeatDetector ─energy (60/s)─► Overlay::set_energy
//!                                            └─kick (onset)─► on_kick (≤ 8/s, only
//!                                              while a wallpaper asked: WANT_KICKS)
//! ```

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use analysis::{BeatDetector, GlowPalette, extract_palette};
use audio_capture::LoopbackCapture;
use overlay::{Overlay, OverlayConfig};

const PALETTE_CACHE: usize = 32;
/// How often the beat thread drains captured audio while playing.
const BEAT_POLL: Duration = Duration::from_millis(16);
/// While playing but nobody needs the beat, look again this often.
const NEEDED_RECHECK: Duration = Duration::from_millis(500);
/// Kicks closer together than this are one kick (rolls, double hits).
const KICK_GAP: Duration = Duration::from_millis(120);

/// True while a scene wallpaper reacts to the beat; otherwise kicks aren't sent.
pub static WANT_KICKS: AtomicBool = AtomicBool::new(false);

/// Called on each kick with its strength (0..1), on the beat thread.
pub type OnKick = Box<dyn Fn(f32) + Send>;

/// Who in which scene window wants kicks right now: (window, part), e.g. its
/// wallpaper and the Garden lyrics, each switched on and off by itself.
static KICK_WINDOWS: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

/// A part of a scene window (`who`: the wallpaper when not given, or the
/// Garden lyrics) starts (`on`) or stops reacting to the beat.
#[tauri::command]
pub fn want_kicks(on: bool, who: Option<String>, window: tauri::Window) {
    let Ok(mut list) = KICK_WINDOWS.lock() else {
        return;
    };
    let key = (
        window.label().to_string(),
        who.unwrap_or_else(|| "wall".into()),
    );
    list.retain(|k| *k != key);
    if on {
        list.push(key);
    }
    WANT_KICKS.store(!list.is_empty(), Ordering::Relaxed);
}

pub struct Glow {
    overlay: Arc<Overlay>,
    beat: Sender<bool>,
    cache: HashMap<u64, GlowPalette>,
    _beat_thread: std::thread::JoinHandle<()>,
}

impl Glow {
    pub fn start(config: OverlayConfig, on_kick: OnKick) -> Result<Self, String> {
        let overlay = Arc::new(Overlay::spawn(config).map_err(|e| format!("glow overlay: {e}"))?);
        let (beat, rx) = mpsc::channel();
        let beat_overlay = overlay.clone();
        let beat_thread = std::thread::Builder::new()
            .name("glowtune-beat".into())
            .spawn(move || beat_loop(rx, beat_overlay, on_kick))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            overlay,
            beat,
            cache: HashMap::new(),
            _beat_thread: beat_thread,
        })
    }

    /// Computes (or recalls) the palette for this art. Doesn't show it: the
    /// hub decides (a theme may pin its own colors).
    pub fn palette_for(&mut self, key: u64, bytes: &[u8]) -> Option<GlowPalette> {
        if !self.cache.contains_key(&key) {
            let started = Instant::now();
            match extract_palette(bytes) {
                Ok(p) => {
                    tracing::info!("palette {:?} in {:?}", p.colors, started.elapsed());
                    if self.cache.len() >= PALETTE_CACHE {
                        self.cache.clear();
                    }
                    self.cache.insert(key, p);
                }
                Err(e) => {
                    tracing::warn!("album art: {e}");
                    return None;
                }
            }
        }
        Some(self.cache[&key].clone())
    }

    pub fn on_playing(&self, playing: bool) {
        self.overlay.set_playing(playing);
        let _ = self.beat.send(playing);
    }

    /// The overlay handle, for applying settings from other threads.
    pub fn overlay(&self) -> Arc<Overlay> {
        self.overlay.clone()
    }
}

/// Captures system audio only while something plays and something shows the
/// beat, and feeds beat energy to the glow. While paused it blocks on the
/// channel: no capture, no CPU.
fn beat_loop(control: Receiver<bool>, overlay: Arc<Overlay>, on_kick: OnKick) {
    let mut playing = false;
    let mut last_kick = Instant::now();
    loop {
        if !playing {
            match control.recv() {
                Ok(p) => playing = p,
                Err(_) => return,
            }
            continue;
        }
        if !beat_needed() {
            // The glow is off or hidden behind a game: no capture until it shows.
            match control.recv_timeout(NEEDED_RECHECK) {
                Ok(p) => playing = p,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
            continue;
        }

        let mut capture = match LoopbackCapture::start() {
            Ok(c) => c,
            Err(e) => {
                // The glow still works without audio, just without pulsing.
                tracing::warn!("beat detection off: {e}");
                playing = false;
                continue;
            }
        };
        let mut detector = BeatDetector::new(capture.sample_rate());
        let mut buf = Vec::with_capacity(16_384);

        loop {
            match control.try_recv() {
                Ok(p) => playing = p,
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => return,
            }
            if !playing || !beat_needed() {
                overlay.set_energy(0.0);
                break; // drops `capture` → WASAPI stream stops
            }
            std::thread::sleep(BEAT_POLL);
            capture.read(&mut buf);
            // Run every analysis in the chunk and keep the strongest, so a
            // kick that falls between two polls is never lost.
            let mut peak: Option<f32> = None;
            let mut kick: Option<f32> = None;
            for f in buf.chunks(256).filter_map(|c| detector.push(c)) {
                peak = Some(peak.map_or(f.energy, |p| p.max(f.energy)));
                if f.onset {
                    kick = Some(kick.map_or(f.energy, |k| k.max(f.energy)));
                }
            }
            if let Some(energy) = peak {
                overlay.set_energy(energy);
            }
            if let Some(k) = kick
                && WANT_KICKS.load(Ordering::Relaxed)
                && last_kick.elapsed() >= KICK_GAP
            {
                last_kick = Instant::now();
                on_kick(k.clamp(0.0, 1.0));
            }
        }
    }
}

/// Someone shows the beat right now: the glow on screen, or a wallpaper.
fn beat_needed() -> bool {
    overlay::lit() || WANT_KICKS.load(Ordering::Relaxed)
}
