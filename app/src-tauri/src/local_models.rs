//! Local models: a model server on this PC that is writing a reply (Ollama,
//! llama.cpp) shows up on the notch like an AI agent at work, with nothing to
//! set up. Chatting in the Ollama app or a terminal counts.
//!
//! How it knows: the process that runs the model (the "runner") uses a lot of
//! CPU while it writes and next to none while it waits. We look for runners
//! by name (one process list every few seconds; nothing else happens while
//! there are none), then read each one's CPU time once a second. We never
//! read a chat, a prompt or a reply. The one thing asked of a server is the
//! name of the model it has loaded (Ollama's /api/ps), once per reply.

use std::time::Duration;

use serde_json::{Value, json};
use tauri::AppHandle;

/// How often to look for runners while there are none.
const SCAN_EVERY: Duration = Duration::from_secs(4);
/// How often to read the runners' CPU time.
const TICK: Duration = Duration::from_secs(1);
/// While runners exist, look for new ones every this many ticks.
const RESCAN_TICKS: u32 = 4;
/// A runner using at least this much of one core is writing a reply
/// (idle: under 0.01; a 3B model on a GPU: about a core).
const BUSY_CORES: f64 = 0.25;
/// Busy this many ticks in a row before the notch shows it ...
const HOT_TICKS: u8 = 2;
/// ... and quiet this many before it goes away again.
const COLD_TICKS: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Ollama,
    LlamaCpp,
}

impl Kind {
    /// The agent id the notch knows it by.
    fn agent(self) -> &'static str {
        match self {
            Kind::Ollama => "ollama",
            Kind::LlamaCpp => "llamacpp",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Kind::Ollama => "Ollama",
            Kind::LlamaCpp => "llama.cpp",
        }
    }
}

/// Whether a session on the notch is one of these.
pub fn is_local(agent: &str) -> bool {
    [Kind::Ollama, Kind::LlamaCpp]
        .iter()
        .any(|k| k.agent() == agent)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Runner {
    pid: u32,
    kind: Kind,
}

/// Whether a process runs a model, from its name and its parent's name.
/// Ollama starts its runner as a child of its own server; plain llama.cpp
/// programs have no such parent.
fn classify(name: &str, parent: &str) -> Option<Kind> {
    let name = name.to_ascii_lowercase();
    let parent = parent.to_ascii_lowercase();
    match name.as_str() {
        "ollama_llama_server.exe" => Some(Kind::Ollama),
        "llama-server.exe" | "llama-cli.exe" => Some(if parent == "ollama.exe" {
            Kind::Ollama
        } else {
            Kind::LlamaCpp
        }),
        // Newer Ollama runs the model inside a second `ollama.exe`.
        "ollama.exe" if parent == "ollama.exe" => Some(Kind::Ollama),
        _ => None,
    }
}

#[derive(Debug, PartialEq)]
enum Change {
    Busy,
    Quiet,
}

/// Turns CPU use readings into "started writing" / "stopped writing", so one
/// busy or quiet moment doesn't flicker the notch.
#[derive(Default)]
struct Gate {
    hot: u8,
    cold: u8,
    busy: bool,
}

impl Gate {
    /// `cores`: how much of one core the runner used since the last reading.
    fn feed(&mut self, cores: f64) -> Option<Change> {
        if cores >= BUSY_CORES {
            self.cold = 0;
            self.hot = self.hot.saturating_add(1);
            if !self.busy && self.hot >= HOT_TICKS {
                self.busy = true;
                return Some(Change::Busy);
            }
        } else {
            self.hot = 0;
            self.cold = self.cold.saturating_add(1);
            if self.busy && self.cold >= COLD_TICKS {
                self.busy = false;
                return Some(Change::Quiet);
            }
        }
        None
    }
}

/// The loaded model's name from Ollama's /api/ps reply ("name", or "name +1"
/// when more are loaded).
fn model_of(reply: &str) -> Option<String> {
    let body = reply.get(reply.find('{')?..=reply.rfind('}')?)?;
    let v: Value = serde_json::from_str(body).ok()?;
    let names: Vec<&str> = v
        .get("models")?
        .as_array()?
        .iter()
        .filter_map(|m| m.get("name").and_then(Value::as_str))
        .collect();
    let first: String = names
        .first()?
        .chars()
        .filter(|c| !c.is_control())
        .take(40)
        .collect();
    if first.is_empty() {
        return None;
    }
    Some(match names.len() {
        1 => first,
        n => format!("{first} +{}", n - 1),
    })
}

/// The model Ollama has loaded, asked on this PC only. Short timeouts: the
/// watcher waits on it, nothing else does.
fn ollama_model() -> Option<String> {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};
    let addr: SocketAddr = ([127, 0, 0, 1], 11434).into();
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    let limit = Some(Duration::from_millis(300));
    s.set_read_timeout(limit).ok()?;
    s.set_write_timeout(limit).ok()?;
    s.write_all(b"GET /api/ps HTTP/1.0\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .ok()?;
    let mut buf = Vec::new();
    // A late or cut-off reply just leaves what arrived.
    let _ = (&mut s).take(64 * 1024).read_to_end(&mut buf);
    model_of(&String::from_utf8_lossy(&buf))
}

/// The event that puts a row on the notch (Claude Code's shape, like every
/// other agent). `project` is what the row is called.
fn busy_event(kind: Kind, project: &str, at: u64) -> Value {
    json!({
        "hook_event_name": "PreToolUse",
        "session_id": kind.agent(),
        "cwd": project,
        "glowtune_agent": kind.agent(),
        "glowtune_at": at,
        "tool_name": "Working",
        "tool_input": { "description": "answering" },
    })
}

/// The event that takes the row away again.
fn quiet_event(kind: Kind, at: u64) -> Value {
    json!({
        "hook_event_name": "SessionEnd",
        "session_id": kind.agent(),
        "glowtune_agent": kind.agent(),
        "glowtune_at": at,
    })
}

/// Starts the watcher (one thread; it mostly sleeps).
pub fn start(app: &AppHandle) {
    #[cfg(windows)]
    {
        let app = app.clone();
        let _ = std::thread::Builder::new()
            .name("glowtune-local-ai".into())
            .spawn(move || watch::run(app));
    }
    #[cfg(not(windows))]
    let _ = app;
}

#[cfg(windows)]
mod watch {
    use std::collections::HashMap;
    use std::time::Instant;

    use tauri::{AppHandle, Manager};

    use super::{
        Change, Gate, Kind, RESCAN_TICKS, Runner, SCAN_EVERY, TICK, busy_event, classify,
        ollama_model, quiet_event,
    };

    fn now_ms() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64)
    }

    /// Looked for only when the switch is on and the notch is visible (not
    /// while a full-screen game has it out of the way).
    fn wanted(app: &AppHandle) -> bool {
        let s = crate::current_settings(app);
        if !s.local_ai_notch || !s.notch_enabled {
            return false;
        }
        app.try_state::<crate::notch::NotchState>()
            .map(|st| crate::notch::current_view(&st))
            .is_none_or(|v| v.away != Some("fullscreen"))
    }

    #[derive(Default)]
    struct Watch {
        runners: Vec<Runner>,
        /// Each runner's CPU seconds and when we read them.
        last: HashMap<u32, (f64, Instant)>,
        gates: HashMap<Kind, Gate>,
        /// The kinds with a row on the notch now.
        shown: Vec<Kind>,
        ticks: u32,
    }

    impl Watch {
        fn end_all(&mut self, app: &AppHandle) {
            for kind in std::mem::take(&mut self.shown) {
                crate::agents::take_local(app, &quiet_event(kind, now_ms()));
            }
            self.gates.clear();
            self.last.clear();
        }

        fn sample(&mut self, app: &AppHandle) {
            let now = Instant::now();
            let mut load: HashMap<Kind, f64> = HashMap::new();
            let mut last = HashMap::new();
            for r in &self.runners {
                let Some(cpu) = win::cpu_secs(r.pid) else {
                    continue;
                };
                if let Some((before, at)) = self.last.get(&r.pid) {
                    let secs = now.duration_since(*at).as_secs_f64();
                    if secs > 0.05 {
                        *load.entry(r.kind).or_default() += ((cpu - before) / secs).max(0.0);
                    }
                }
                last.insert(r.pid, (cpu, now));
            }
            self.last = last;
            for kind in [Kind::Ollama, Kind::LlamaCpp] {
                if !self.runners.iter().any(|r| r.kind == kind) {
                    self.gates.remove(&kind);
                    if let Some(i) = self.shown.iter().position(|k| *k == kind) {
                        self.shown.remove(i);
                        crate::agents::take_local(app, &quiet_event(kind, now_ms()));
                    }
                    continue;
                }
                let Some(cores) = load.get(&kind).copied() else {
                    continue;
                };
                match self.gates.entry(kind).or_default().feed(cores) {
                    Some(Change::Busy) if !self.shown.contains(&kind) => {
                        let project = match kind {
                            Kind::Ollama => ollama_model(),
                            Kind::LlamaCpp => None,
                        }
                        .unwrap_or_else(|| kind.label().to_string());
                        tracing::info!("local models: {} is writing", kind.label());
                        self.shown.push(kind);
                        crate::agents::take_local(app, &busy_event(kind, &project, now_ms()));
                    }
                    Some(Change::Quiet) => {
                        if let Some(i) = self.shown.iter().position(|k| *k == kind) {
                            self.shown.remove(i);
                            crate::agents::take_local(app, &quiet_event(kind, now_ms()));
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn run(app: AppHandle) {
        let mut w = Watch::default();
        loop {
            if !wanted(&app) {
                w.end_all(&app);
                w.runners.clear();
                std::thread::sleep(SCAN_EVERY);
                continue;
            }
            if w.runners.is_empty() || w.ticks % RESCAN_TICKS == 0 {
                w.runners = win::runners();
            }
            w.ticks = w.ticks.wrapping_add(1);
            if w.runners.is_empty() {
                w.end_all(&app);
                std::thread::sleep(SCAN_EVERY);
                continue;
            }
            w.sample(&app);
            std::thread::sleep(TICK);
        }
    }

    mod win {
        use std::collections::HashMap;

        use windows::Win32::Foundation::{CloseHandle, FILETIME};
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        };
        use windows::Win32::System::Threading::{
            GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };

        use super::{Runner, classify};

        /// Every process that runs a model right now.
        pub fn runners() -> Vec<Runner> {
            let mut all: Vec<(u32, u32, String)> = Vec::new();
            // SAFETY: a process snapshot walked with a correctly sized entry,
            // closed right after.
            unsafe {
                let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                    return Vec::new();
                };
                let mut e = PROCESSENTRY32W {
                    dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                    ..Default::default()
                };
                let mut more = Process32FirstW(snap, &mut e).is_ok();
                while more {
                    let n = e
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(e.szExeFile.len());
                    all.push((
                        e.th32ProcessID,
                        e.th32ParentProcessID,
                        String::from_utf16_lossy(&e.szExeFile[..n]),
                    ));
                    more = Process32NextW(snap, &mut e).is_ok();
                }
                let _ = CloseHandle(snap);
            }
            let names: HashMap<u32, &str> = all.iter().map(|(p, _, n)| (*p, n.as_str())).collect();
            all.iter()
                .filter_map(|(pid, ppid, name)| {
                    let parent = names.get(ppid).copied().unwrap_or("");
                    classify(name, parent).map(|kind| Runner { pid: *pid, kind })
                })
                .collect()
        }

        /// The CPU seconds a process has used so far (None: gone, or not ours).
        pub fn cpu_secs(pid: u32) -> Option<f64> {
            let (mut c, mut e, mut k, mut u) = (
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
            );
            // SAFETY: the handle is ours, closed right after; the times are
            // plain out-values.
            let ok = unsafe {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
                let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u).is_ok();
                let _ = CloseHandle(h);
                ok
            };
            let secs = |f: FILETIME| {
                ((u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)) as f64 / 1e7
            };
            ok.then(|| secs(k) + secs(u))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::Agents;

    #[test]
    fn only_model_runners_are_picked() {
        assert_eq!(
            classify("llama-server.exe", "ollama.exe"),
            Some(Kind::Ollama)
        );
        assert_eq!(
            classify("Llama-Server.EXE", "cmd.exe"),
            Some(Kind::LlamaCpp)
        );
        assert_eq!(classify("llama-cli.exe", "pwsh.exe"), Some(Kind::LlamaCpp));
        assert_eq!(classify("ollama_llama_server.exe", ""), Some(Kind::Ollama));
        // The server, the app and a terminal's `ollama run` are not runners.
        assert_eq!(classify("ollama.exe", "ollama app.exe"), None);
        assert_eq!(classify("ollama.exe", "powershell.exe"), None);
        assert_eq!(classify("ollama app.exe", "explorer.exe"), None);
        // Newer Ollama: the model runs in a child of its own server.
        assert_eq!(classify("ollama.exe", "ollama.exe"), Some(Kind::Ollama));
        assert_eq!(classify("LM Studio.exe", "explorer.exe"), None);
    }

    #[test]
    fn the_notch_waits_for_two_busy_readings_and_three_quiet_ones() {
        let mut g = Gate::default();
        assert_eq!(g.feed(0.0), None);
        assert_eq!(g.feed(0.9), None, "one busy reading is not enough");
        assert_eq!(g.feed(0.0), None, "a gap resets the count");
        assert_eq!(g.feed(0.9), None);
        assert_eq!(g.feed(0.9), Some(Change::Busy));
        assert_eq!(g.feed(1.0), None, "already busy: nothing new");
        assert_eq!(g.feed(0.1), None);
        assert_eq!(g.feed(0.9), None, "a short pause between words is fine");
        assert_eq!(g.feed(0.0), None);
        assert_eq!(g.feed(0.0), None);
        assert_eq!(g.feed(0.0), Some(Change::Quiet));
        assert_eq!(g.feed(0.0), None);
    }

    #[test]
    fn a_reading_just_under_the_line_is_quiet() {
        let mut g = Gate::default();
        for _ in 0..10 {
            assert_eq!(g.feed(BUSY_CORES - 0.01), None);
        }
    }

    #[test]
    fn the_model_name_comes_out_of_ollamas_reply() {
        let one = "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{\"models\":[{\"name\":\"qwen2.5vl:3b\",\"size\":1}]}";
        assert_eq!(model_of(one).as_deref(), Some("qwen2.5vl:3b"));
        let two = "{\"models\":[{\"name\":\"a:1\"},{\"name\":\"b:2\"},{\"name\":\"c\"}]}";
        assert_eq!(model_of(two).as_deref(), Some("a:1 +2"));
        assert_eq!(model_of("{\"models\":[]}"), None);
        assert_eq!(model_of("HTTP/1.0 404 Not Found\r\n\r\nnot json"), None);
        assert_eq!(model_of(""), None);
        let ctrl = "{\"models\":[{\"name\":\"x\\u0007y\"}]}";
        assert_eq!(model_of(ctrl).as_deref(), Some("xy"));
    }

    #[test]
    fn a_busy_model_is_one_working_row_and_quiet_removes_it() {
        let agents = Agents::default();
        agents.apply_event(&busy_event(Kind::Ollama, "qwen2.5vl:3b", 1_000), 1_000);
        let rows = agents.view();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].agent, "ollama");
        assert_eq!(rows[0].project, "qwen2.5vl:3b");
        assert_eq!(rows[0].state, "working");
        assert_eq!(
            rows[0].steps.len(),
            1,
            "a row needs a step to show on the closed notch"
        );
        assert!(rows[0].ask.is_none());
        // A second "busy" for the same model is still one row.
        agents.apply_event(&busy_event(Kind::Ollama, "qwen2.5vl:3b", 2_000), 2_000);
        assert_eq!(agents.view().len(), 1);
        // llama.cpp is its own row.
        agents.apply_event(&busy_event(Kind::LlamaCpp, "llama.cpp", 2_500), 2_500);
        assert_eq!(agents.view().len(), 2);
        agents.apply_event(&quiet_event(Kind::Ollama, 3_000), 3_000);
        let rows = agents.view();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].agent, "llamacpp");
    }
}
