//! The SMTC listener in a process of its own.
//!
//! Windows' media component (`Windows.Media.MediaControl.dll`) now and then frees
//! the same memory twice, and Windows then ends the whole process at once: nothing
//! in-process can catch that. So the listener runs in a small helper (our own exe
//! with one argument). If Windows ends the helper, the app starts another one and
//! carries on.
//!
//! ```text
//!  app: MediaWatcher ─Cmd─► supervisor ──stdin (Ask)───► helper: Watcher (smtc.rs)
//!        events ◄── Seen ◄─ reader     ◄─stdout (Said)─┘
//! ```
//!
//! A new helper starts with a full snapshot. [`Seen`] drops what the app already
//! knows from it, so a restart doesn't look like a new song.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::smtc::{Cmd, Watcher};
use crate::types::TIMELINE_TOLERANCE;
use crate::{
    AlbumArt, Control, Error, MediaEvent, PlayModes, PlaybackStatus, RepeatMode, Result, Timeline,
    TrackInfo,
};

/// Longest message we accept (album art is at most 16 MB).
const MAX_FRAME: usize = 17 * 1024 * 1024;
/// The first wait before a new helper; doubles while helpers keep ending early.
const FIRST_WAIT: Duration = Duration::from_millis(250);
const LONGEST_WAIT: Duration = Duration::from_secs(30);
/// A helper that lived this long was fine: the next wait is short again.
const FINE_AFTER: Duration = Duration::from_secs(60);

/// What the app asks of the helper.
#[derive(Debug, PartialEq)]
enum Ask {
    Control(Control),
    Volume,
}

/// What the helper says.
#[derive(Debug)]
pub(crate) enum Said {
    Event(MediaEvent),
    /// One per [`Ask::Volume`], in order.
    Volume(Option<f32>),
}

// ---- The app's side ---------------------------------------------------------

/// A running helper: its two pipes, and the process (none in tests).
struct Helper {
    from: Box<dyn Read + Send>,
    to: Box<dyn Write + Send>,
    process: Option<Child>,
}

/// Starts the listener in a helper: this exe with `arg`, which must call [`serve`].
/// `ended` is told each time a helper ended by itself, with its exit code.
pub(crate) fn start(
    arg: &'static str,
    ended: impl Fn(Option<i32>) + Send + 'static,
) -> Result<(Watcher, Receiver<MediaEvent>)> {
    supervise(move || launch(arg), ended)
}

fn launch(arg: &str) -> io::Result<Helper> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut child = Command::new(std::env::current_exe()?)
        .arg(arg)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    job::tie_to_us(&child);
    match (child.stdout.take(), child.stdin.take()) {
        (Some(from), Some(to)) => Ok(Helper {
            from: Box::new(from),
            to: Box::new(to),
            process: Some(child),
        }),
        _ => Err(io::Error::other("the helper has no pipes")),
    }
}

fn supervise(
    mut launch: impl FnMut() -> io::Result<Helper> + Send + 'static,
    ended: impl Fn(Option<i32>) + Send + 'static,
) -> Result<(Watcher, Receiver<MediaEvent>)> {
    let first = launch().map_err(|e| Error::Thread(format!("media helper: {e}")))?;
    let (event_tx, event_rx) = mpsc::channel();
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let inbox = cmd_tx.clone();
    let thread = std::thread::Builder::new()
        .name("media_source-apart".into())
        .spawn(move || {
            let mut seen = Seen::default();
            let mut wait = FIRST_WAIT;
            let mut next = Some(first);
            for number in 0u64.. {
                if let Some(helper) = next.take() {
                    let started = Instant::now();
                    match attend(helper, number, &inbox, &cmd_rx, &event_tx, &mut seen) {
                        Over::Stop => return,
                        Over::Ended(code) => ended(code),
                    }
                    if started.elapsed() >= FINE_AFTER {
                        wait = FIRST_WAIT;
                    }
                }
                if !rest(&cmd_rx, wait) {
                    return;
                }
                wait = (wait * 2).min(LONGEST_WAIT);
                seen.replay = true;
                next = launch()
                    .inspect_err(|e| tracing::warn!("media helper didn't start: {e}"))
                    .ok();
            }
        })
        .map_err(|e| Error::Thread(e.to_string()))?;
    Ok((
        Watcher {
            cmd: cmd_tx,
            thread: Some(thread),
        },
        event_rx,
    ))
}

enum Over {
    /// The app doesn't want the listener any more.
    Stop,
    /// The helper ended by itself.
    Ended(Option<i32>),
}

/// Looks after one helper until it ends or the app stops listening.
fn attend(
    mut helper: Helper,
    number: u64,
    inbox: &Sender<Cmd>,
    cmds: &Receiver<Cmd>,
    events: &Sender<MediaEvent>,
    seen: &mut Seen,
) -> Over {
    let mut from = helper.from;
    let inbox = inbox.clone();
    let reader = std::thread::Builder::new()
        .name("media_source-read".into())
        .spawn(move || {
            while let Ok(said) = read_frame(&mut from).and_then(|f| said_from(&f).ok_or_else(bad)) {
                if inbox.send(Cmd::Helper(number, Some(said))).is_err() {
                    return;
                }
            }
            let _ = inbox.send(Cmd::Helper(number, None));
        });
    let mut volumes: VecDeque<Sender<Option<f32>>> = VecDeque::new();
    let mut over = Over::Ended(None);
    if reader.is_ok() {
        while let Ok(cmd) = cmds.recv() {
            let alive = match cmd {
                Cmd::Stop => {
                    over = Over::Stop;
                    false
                }
                Cmd::Control(c) => {
                    write_frame(&mut helper.to, &ask_bytes(&Ask::Control(c))).is_ok()
                }
                Cmd::Volume(reply) => {
                    volumes.push_back(reply);
                    write_frame(&mut helper.to, &ask_bytes(&Ask::Volume)).is_ok()
                }
                Cmd::Helper(n, said) if n == number => match said {
                    Some(Said::Event(event)) => {
                        if seen.is_news(&event) && events.send(event).is_err() {
                            over = Over::Stop;
                            false
                        } else {
                            true
                        }
                    }
                    Some(Said::Volume(v)) => {
                        if let Some(reply) = volumes.pop_front() {
                            let _ = reply.send(v);
                        }
                        true
                    }
                    None => false,
                },
                _ => true, // an earlier helper's last words
            };
            if !alive {
                break;
            }
        }
    }
    drop(helper.to);
    if let Some(mut process) = helper.process {
        // Its pipe is closed, so it is ending or already gone; make sure.
        if matches!(over, Over::Stop) || !gone_soon(&mut process) {
            let _ = process.kill();
        }
        let code = process.wait().ok().and_then(|s| s.code());
        if let Over::Ended(c) = &mut over {
            *c = code;
        }
    }
    over
}

/// Gives a crashing helper a moment, so its real exit code is kept.
fn gone_soon(process: &mut Child) -> bool {
    for _ in 0..20 {
        if !matches!(process.try_wait(), Ok(None)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// The pause before the next helper. Presses made now are dropped: a Next that
/// arrives late would skip the wrong song. False = the app stopped listening.
fn rest(cmds: &Receiver<Cmd>, wait: Duration) -> bool {
    let until = Instant::now() + wait;
    loop {
        match cmds.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => return false,
            Ok(_) => {} // a dropped volume question answers None at once
            Err(RecvTimeoutError::Timeout) => return true,
        }
    }
}

/// What the app was told last.
#[derive(Default)]
struct Seen {
    session: Option<Option<String>>,
    track: Option<TrackInfo>,
    art: Option<Option<AlbumArt>>,
    status: Option<PlaybackStatus>,
    timeline: Option<Timeline>,
    modes: Option<PlayModes>,
    /// A new helper is sending its snapshot.
    replay: bool,
}

impl Seen {
    /// False for something the app already knows, from a new helper's snapshot.
    fn is_news(&mut self, event: &MediaEvent) -> bool {
        let known = match event {
            MediaEvent::SessionChanged(s) => self.session.as_ref() == Some(s),
            MediaEvent::TrackChanged(t) => self.track.as_ref() == Some(t),
            MediaEvent::ArtChanged(a) => self.art.as_ref() == Some(a),
            MediaEvent::PlaybackChanged(p) => self.status == Some(*p),
            MediaEvent::TimelineChanged(t) => self.timeline.is_some_and(|last| {
                // Both as of now: the player's own report can be seconds old.
                let (a, b) = if self.status == Some(PlaybackStatus::Playing) {
                    (last.position_now(), t.position_now())
                } else {
                    (last.position, t.position)
                };
                last.duration == t.duration
                    && last.rate == t.rate
                    && a.abs_diff(b) < TIMELINE_TOLERANCE
            }),
            MediaEvent::ModesChanged(m) => self.modes == Some(*m),
        };
        if self.replay && known {
            // The position is the last part of a snapshot that can be stale.
            if matches!(event, MediaEvent::TimelineChanged(_)) {
                self.replay = false;
            }
            return false;
        }
        match event {
            MediaEvent::SessionChanged(s) => {
                // A new player: everything after it is news.
                *self = Self {
                    session: Some(s.clone()),
                    ..Self::default()
                };
            }
            MediaEvent::TrackChanged(t) => self.track = Some(t.clone()),
            MediaEvent::ArtChanged(a) => self.art = Some(a.clone()),
            MediaEvent::PlaybackChanged(p) => {
                self.status = Some(*p);
                // Its position must follow, even if it looks the same.
                self.replay = false;
            }
            MediaEvent::TimelineChanged(t) => {
                self.timeline = Some(*t);
                self.replay = false;
            }
            MediaEvent::ModesChanged(m) => self.modes = Some(*m),
        }
        true
    }
}

mod job {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::sync::OnceLock;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    /// The helper ends when we do, even if we are killed: it runs in a job that
    /// closes with us. Otherwise it could keep the exe locked during an update.
    pub fn tie_to_us(child: &Child) {
        static JOB: OnceLock<Option<usize>> = OnceLock::new();
        // SAFETY: plain calls on a job we own; the handle stays open on purpose.
        let job = JOB.get_or_init(|| unsafe {
            let job = CreateJobObjectW(None, None).ok()?;
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .ok()?;
            Some(job.0 as usize)
        });
        if let Some(job) = job {
            // SAFETY: both handles are open.
            unsafe {
                let _ =
                    AssignProcessToJobObject(HANDLE(*job as *mut _), HANDLE(child.as_raw_handle()));
            }
        }
    }
}

// ---- The helper's side ------------------------------------------------------

/// The helper's whole life: listen, talk over stdin/stdout, and end when the app
/// closes the pipe.
pub(crate) fn serve() -> ! {
    let Ok((watcher, events)) = Watcher::start() else {
        std::process::exit(1)
    };
    let out = Arc::new(Mutex::new(io::stdout()));
    let writer = Arc::clone(&out);
    std::thread::spawn(move || {
        for event in events {
            if !say(&writer, &Said::Event(event)) {
                break;
            }
        }
        std::process::exit(1)
    });
    let mut stdin = io::stdin().lock();
    while let Some(ask) = read_frame(&mut stdin).ok().and_then(|f| ask_from(&f)) {
        match ask {
            Ask::Control(c) => watcher.control(c),
            Ask::Volume => {
                if !say(&out, &Said::Volume(watcher.volume())) {
                    break;
                }
            }
        }
    }
    std::process::exit(0)
}

fn say(out: &Mutex<io::Stdout>, said: &Said) -> bool {
    out.lock()
        .is_ok_and(|mut out| write_frame(&mut *out, &said_bytes(said)).is_ok())
}

// ---- The wire: a length, then a kind and its fields, little-endian ----------

fn bad() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn write_frame(to: &mut (impl Write + ?Sized), body: &[u8]) -> io::Result<()> {
    to.write_all(&(body.len() as u32).to_le_bytes())?;
    to.write_all(body)?;
    to.flush()
}

fn read_frame(from: &mut (impl Read + ?Sized)) -> io::Result<Vec<u8>> {
    let mut len = [0; 4];
    from.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX_FRAME {
        return Err(bad());
    }
    let mut body = vec![0; len];
    from.read_exact(&mut body)?;
    Ok(body)
}

#[derive(Default)]
struct Put(Vec<u8>);

impl Put {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn bytes(&mut self, v: &[u8]) {
        self.0.extend((v.len() as u32).to_le_bytes());
        self.0.extend(v);
    }
    fn time(&mut self, v: Duration) {
        self.0.extend(v.as_secs().to_le_bytes());
        self.0.extend(v.subsec_nanos().to_le_bytes());
    }
    fn maybe<T>(&mut self, v: Option<T>, put: impl FnOnce(&mut Self, T)) {
        self.u8(v.is_some() as u8);
        if let Some(v) = v {
            put(self, v);
        }
    }
}

struct Take<'a>(&'a [u8]);

impl<'a> Take<'a> {
    fn some(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(n)?;
        self.0 = tail;
        Some(head)
    }
    fn fixed<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.some(N)?.try_into().ok()
    }
    fn u8(&mut self) -> Option<u8> {
        self.fixed::<1>().map(|b| b[0])
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = u32::from_le_bytes(self.fixed()?) as usize;
        self.some(n)
    }
    fn text(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?.to_vec()).ok()
    }
    fn time(&mut self) -> Option<Duration> {
        let secs = u64::from_le_bytes(self.fixed()?);
        let nanos = u32::from_le_bytes(self.fixed()?);
        (nanos < 1_000_000_000).then(|| Duration::new(secs, nanos))
    }
    /// Outer `None` = broken message.
    fn maybe<T>(&mut self, take: impl FnOnce(&mut Self) -> Option<T>) -> Option<Option<T>> {
        match self.u8()? {
            0 => Some(None),
            _ => take(self).map(Some),
        }
    }
}

fn repeat_byte(mode: RepeatMode) -> u8 {
    match mode {
        RepeatMode::Off => 0,
        RepeatMode::Track => 1,
        RepeatMode::List => 2,
    }
}

fn repeat_from(byte: u8) -> Option<RepeatMode> {
    [RepeatMode::Off, RepeatMode::Track, RepeatMode::List]
        .into_iter()
        .find(|m| repeat_byte(*m) == byte)
}

fn status_byte(status: PlaybackStatus) -> u8 {
    match status {
        PlaybackStatus::Playing => 0,
        PlaybackStatus::Paused => 1,
        PlaybackStatus::Stopped => 2,
    }
}

fn status_from(byte: u8) -> Option<PlaybackStatus> {
    [
        PlaybackStatus::Playing,
        PlaybackStatus::Paused,
        PlaybackStatus::Stopped,
    ]
    .into_iter()
    .find(|s| status_byte(*s) == byte)
}

fn ask_bytes(ask: &Ask) -> Vec<u8> {
    let mut p = Put::default();
    match ask {
        Ask::Volume => p.u8(0),
        Ask::Control(c) => match *c {
            Control::PlayPause => p.u8(1),
            Control::Play => p.u8(2),
            Control::Pause => p.u8(3),
            Control::Next => p.u8(4),
            Control::Previous => p.u8(5),
            Control::SeekTo(to) => {
                p.u8(6);
                p.time(to);
            }
            Control::SetShuffle(on) => {
                p.u8(7);
                p.u8(on as u8);
            }
            Control::SetRepeat(mode) => {
                p.u8(8);
                p.u8(repeat_byte(mode));
            }
            Control::SetVolume(v) => {
                p.u8(9);
                p.0.extend(v.to_le_bytes());
            }
        },
    }
    p.0
}

fn ask_from(body: &[u8]) -> Option<Ask> {
    let mut t = Take(body);
    Some(Ask::Control(match t.u8()? {
        0 => return Some(Ask::Volume),
        1 => Control::PlayPause,
        2 => Control::Play,
        3 => Control::Pause,
        4 => Control::Next,
        5 => Control::Previous,
        6 => Control::SeekTo(t.time()?),
        7 => Control::SetShuffle(t.u8()? != 0),
        8 => Control::SetRepeat(repeat_from(t.u8()?)?),
        9 => Control::SetVolume(f32::from_le_bytes(t.fixed()?)),
        _ => return None,
    }))
}

fn said_bytes(said: &Said) -> Vec<u8> {
    let mut p = Put::default();
    let event = match said {
        Said::Volume(v) => {
            p.u8(0);
            p.maybe(*v, |p, v| p.0.extend(v.to_le_bytes()));
            return p.0;
        }
        Said::Event(event) => event,
    };
    match event {
        MediaEvent::SessionChanged(app) => {
            p.u8(1);
            p.maybe(app.as_ref(), |p, a| p.bytes(a.as_bytes()));
        }
        MediaEvent::TrackChanged(t) => {
            p.u8(2);
            for text in [
                &t.title,
                &t.artist,
                &t.album,
                &t.album_artist,
                &t.source_app,
            ] {
                p.bytes(text.as_bytes());
            }
            p.maybe(t.duration, Put::time);
        }
        MediaEvent::ArtChanged(art) => {
            p.u8(3);
            p.maybe(art.as_ref(), |p, art| match art {
                AlbumArt::Bytes { data, mime } => {
                    p.u8(0);
                    p.bytes(mime.as_bytes());
                    p.bytes(data);
                }
                AlbumArt::Url(url) => {
                    p.u8(1);
                    p.bytes(url.as_bytes());
                }
            });
        }
        MediaEvent::PlaybackChanged(status) => {
            p.u8(4);
            p.u8(status_byte(*status));
        }
        MediaEvent::TimelineChanged(t) => {
            p.u8(5);
            p.time(t.position);
            p.maybe(t.duration, Put::time);
            p.0.extend(t.rate.to_le_bytes());
            // An `Instant` means nothing in another process: send its age.
            p.time(t.reported_at.elapsed());
        }
        MediaEvent::ModesChanged(m) => {
            p.u8(6);
            p.maybe(m.shuffle, |p, on| p.u8(on as u8));
            p.maybe(m.repeat, |p, mode| p.u8(repeat_byte(mode)));
        }
    }
    p.0
}

fn said_from(body: &[u8]) -> Option<Said> {
    let mut t = Take(body);
    Some(Said::Event(match t.u8()? {
        0 => {
            return Some(Said::Volume(
                t.maybe(|t| t.fixed().map(f32::from_le_bytes))?,
            ));
        }
        1 => MediaEvent::SessionChanged(t.maybe(Take::text)?),
        2 => MediaEvent::TrackChanged(TrackInfo {
            title: t.text()?,
            artist: t.text()?,
            album: t.text()?,
            album_artist: t.text()?,
            source_app: t.text()?,
            duration: t.maybe(Take::time)?,
        }),
        3 => MediaEvent::ArtChanged(t.maybe(|t| match t.u8()? {
            0 => Some(AlbumArt::Bytes {
                mime: t.text()?,
                data: Arc::from(t.bytes()?),
            }),
            1 => t.text().map(AlbumArt::Url),
            _ => None,
        })?),
        4 => MediaEvent::PlaybackChanged(status_from(t.u8()?)?),
        5 => {
            let position = t.time()?;
            let duration = t.maybe(Take::time)?;
            let rate = f64::from_le_bytes(t.fixed()?);
            let age = t.time()?;
            let now = Instant::now();
            MediaEvent::TimelineChanged(Timeline {
                position,
                duration,
                rate,
                reported_at: now.checked_sub(age).unwrap_or(now),
            })
        }
        6 => MediaEvent::ModesChanged(PlayModes {
            shuffle: t.maybe(|t| t.u8().map(|b| b != 0))?,
            repeat: t.maybe(|t| t.u8().and_then(repeat_from))?,
        }),
        _ => return None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str) -> TrackInfo {
        TrackInfo {
            title: title.into(),
            artist: "Ärtist 音".into(),
            album: String::new(),
            album_artist: "x".into(),
            duration: Some(Duration::from_millis(200_123)),
            source_app: "player.exe".into(),
        }
    }

    fn timeline(position: u64) -> Timeline {
        Timeline {
            position: Duration::from_secs(position),
            duration: Some(Duration::from_secs(200)),
            rate: 1.0,
            reported_at: Instant::now() - Duration::from_secs(3),
        }
    }

    fn snapshot(title: &str, position: u64) -> Vec<MediaEvent> {
        vec![
            MediaEvent::SessionChanged(Some("player.exe".into())),
            MediaEvent::TrackChanged(track(title)),
            MediaEvent::ArtChanged(Some(AlbumArt::Bytes {
                data: Arc::from(&b"\xFF\xD8picture"[..]),
                mime: "image/jpeg".into(),
            })),
            MediaEvent::ModesChanged(PlayModes {
                shuffle: Some(true),
                repeat: Some(RepeatMode::List),
            }),
            MediaEvent::PlaybackChanged(PlaybackStatus::Playing),
            MediaEvent::TimelineChanged(timeline(position)),
        ]
    }

    #[test]
    fn events_survive_the_wire() {
        let mut all = snapshot("Song", 10);
        all.push(MediaEvent::SessionChanged(None));
        all.push(MediaEvent::ArtChanged(None));
        all.push(MediaEvent::ArtChanged(Some(AlbumArt::Url(
            "https://x".into(),
        ))));
        all.push(MediaEvent::ModesChanged(PlayModes::default()));
        for event in all {
            let bytes = said_bytes(&Said::Event(event.clone()));
            let Some(Said::Event(back)) = said_from(&bytes) else {
                panic!("{event:?}")
            };
            if let (MediaEvent::TimelineChanged(a), MediaEvent::TimelineChanged(b)) =
                (&event, &back)
            {
                assert_eq!(
                    (a.position, a.duration, a.rate),
                    (b.position, b.duration, b.rate)
                );
                let age = b.reported_at.elapsed();
                assert!(age >= Duration::from_secs(3) && age < Duration::from_millis(3500));
            } else {
                assert_eq!(format!("{event:?}"), format!("{back:?}"));
            }
            // Cut short, it is refused, never a panic.
            for n in 0..bytes.len() {
                assert!(said_from(&bytes[..n]).is_none(), "{event:?} at {n}");
            }
        }
        for v in [None, Some(0.25)] {
            assert!(
                matches!(said_from(&said_bytes(&Said::Volume(v))), Some(Said::Volume(b)) if b == v)
            );
        }
    }

    #[test]
    fn asks_survive_the_wire() {
        for ask in [
            Ask::Volume,
            Ask::Control(Control::PlayPause),
            Ask::Control(Control::Play),
            Ask::Control(Control::Pause),
            Ask::Control(Control::Next),
            Ask::Control(Control::Previous),
            Ask::Control(Control::SeekTo(Duration::from_millis(61_500))),
            Ask::Control(Control::SetShuffle(true)),
            Ask::Control(Control::SetRepeat(RepeatMode::Track)),
            Ask::Control(Control::SetVolume(0.4)),
        ] {
            assert_eq!(ask_from(&ask_bytes(&ask)), Some(ask));
        }
        assert_eq!(ask_from(&[]), None);
        assert_eq!(ask_from(&[99]), None);
        assert!(read_frame(&mut &u32::MAX.to_le_bytes()[..]).is_err());
    }

    #[test]
    fn a_new_helpers_snapshot_is_not_news_unless_it_changed() {
        let mut seen = Seen::default();
        assert!(snapshot("One", 10).iter().all(|e| seen.is_news(e)));
        // The same again, a moment later: nothing to tell.
        seen.replay = true;
        assert!(!snapshot("One", 10).iter().any(|e| seen.is_news(e)));
        // From then on a repeat is meant (a fresh position after play/pause).
        assert!(seen.is_news(&MediaEvent::TimelineChanged(timeline(10))));
        // The song changed while no helper was there.
        seen.replay = true;
        let news: Vec<_> = snapshot("Two", 1)
            .into_iter()
            .filter(|e| seen.is_news(e))
            .collect();
        assert!(matches!(&news[..],
            [MediaEvent::TrackChanged(t), MediaEvent::TimelineChanged(_)] if t.title == "Two"));
        // Another player: everything counts, even what looks the same.
        seen.replay = true;
        assert!(seen.is_news(&MediaEvent::SessionChanged(Some("other.exe".into()))));
        assert!(snapshot("Two", 1)[1..].iter().all(|e| seen.is_news(e)));
    }

    #[test]
    fn a_helper_that_dies_is_replaced_and_the_app_hears_only_what_changed() {
        // Each launch hands the test the helper's ends of the two pipes.
        let (ends_tx, ends_rx) = mpsc::channel();
        let (ended_tx, ended_rx) = mpsc::channel();
        let (watcher, events) = supervise(
            move || {
                let (from, helper_out) = io::pipe()?;
                let (helper_in, to) = io::pipe()?;
                let _ = ends_tx.send((helper_in, helper_out));
                Ok(Helper {
                    from: Box::new(from),
                    to: Box::new(to),
                    process: None,
                })
            },
            move |code| {
                let _ = ended_tx.send(code);
            },
        )
        .unwrap();
        let long = Duration::from_secs(5);
        let tell = |out: &mut io::PipeWriter, events: Vec<MediaEvent>| {
            for e in events {
                write_frame(out, &said_bytes(&Said::Event(e))).unwrap();
            }
        };

        // The player's last report, the same for both helpers.
        let playing = snapshot("One", 10);
        let (mut asks, mut out) = ends_rx.recv_timeout(long).unwrap();
        tell(&mut out, playing.clone());
        for _ in 0..6 {
            events.recv_timeout(long).unwrap();
        }
        watcher.control(Control::Next);
        let ask = ask_from(&read_frame(&mut asks).unwrap());
        assert_eq!(ask, Some(Ask::Control(Control::Next)));

        // It dies. A press in between is dropped, and volume answers at once.
        drop((asks, out));
        ended_rx.recv_timeout(long).unwrap();
        watcher.control(Control::Next);
        assert_eq!(watcher.volume(), None);

        let (mut asks, mut out) = ends_rx.recv_timeout(long).unwrap();
        tell(&mut out, playing);
        tell(&mut out, vec![MediaEvent::TrackChanged(track("Two"))]);
        let first = events.recv_timeout(long).unwrap();
        assert!(matches!(first, MediaEvent::TrackChanged(t) if t.title == "Two"));
        // The first thing the new helper is asked is new, not the old press.
        let helper = std::thread::spawn(move || {
            let ask = ask_from(&read_frame(&mut asks).unwrap());
            write_frame(&mut out, &said_bytes(&Said::Volume(Some(0.5)))).unwrap();
            // The app stops: the pipe closes.
            (ask, read_frame(&mut asks).is_err())
        });
        assert_eq!(watcher.volume(), Some(0.5));
        drop(watcher);
        assert_eq!(helper.join().unwrap(), (Some(Ask::Volume), true));
    }
}
