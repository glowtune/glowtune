// Adapted from Coucou (c) 2026 Louis Raillé, MIT License.
//! AI agents in the notch: Claude Code sessions, what they're doing, and
//! their permission requests answered with a click.
//!
//! ```text
//!  glowtune.exe --agent-hook (agent_hook.rs)
//!      │ one JSON line per hook event
//!      ▼
//!  pipe server (one thread waits; one short thread per connection)
//!      ├─ sessions (memory only): working / needs you / done, last steps
//!      ├─ "agents" event ─► notch page (Agents tab, the ask card)
//!      └─ PermissionRequest: card shown? (page acks within 800 ms)
//!            yes ─► wait for Allow / Always / Deny (≤108 s), or the
//!                   terminal answering first (the relay goes away)
//!            no  ─► answer nothing at once: the terminal asks as usual
//! ```
//! Privacy: commands and file names stay in memory, are never saved, logged
//! or sent anywhere.
//!
//! Installing writes our hooks into Claude Code's settings.json (see
//! `install`): a dated backup first, our entries only, and only on a click.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::{Map, Value, json};
use tauri::{AppHandle, Emitter, Manager};

/// A little under the relay's own 110 s, so we always answer first.
const DECISION_TIMEOUT: Duration = Duration::from_secs(108);
/// How long the notch gets to say "the card is on screen".
const ACK_TIMEOUT: Duration = Duration::from_millis(800);
/// How long a card for a server's agent waits for a click (its hook gives up
/// a little later).
const REMOTE_BUDGET: Duration = Duration::from_secs(95);
/// Cards waiting on servers at once; more are left to the terminal.
const MAX_REMOTE_ASKS: usize = 4;
/// A finished session stays this long, then goes.
const DONE_KEEP_MS: u64 = 10 * 60 * 1000;
/// A session we haven't heard from in this long is dropped.
const STALE_MS: u64 = 3 * 3600 * 1000;
const MAX_LINE: usize = 1 << 20;
const MAX_TEXT: usize = 160;
const MAX_SESSIONS: usize = 12;
/// How many colours the page has for sessions.
const COLORS: u8 = 6;

/// Each event Claude Code tells us about, with its hook timeout (s).
/// Every event but PermissionRequest runs "async": Claude Code doesn't wait
/// for it, so a tool call never pays for the relay.
pub const HOOK_EVENTS: &[(&str, u64)] = &[
    ("SessionStart", 10),
    ("SessionEnd", 10),
    ("UserPromptSubmit", 10),
    ("PreToolUse", 10),
    ("PermissionRequest", 120),
    ("Stop", 10),
];
/// Tools the plain PreToolUse hook leaves alone (shown by their own ask).
const ANSWERED_ELSEWHERE: &[&str] = &["AskUserQuestion", "ExitPlanMode"];
/// Marks our entries in settings.json.
const MARKER: &str = "--agent-hook";

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// "Read", "Edit", "Run", "Search", ...
    pub verb: String,
    pub what: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    pub id: u64,
    pub tool: String,
    /// The command, the file, or what it wants to do.
    pub what: String,
    /// A question (AskUserQuestion / plan).
    pub question: Option<String>,
    /// AskUserQuestion's questions, when the card can answer them.
    pub questions: Vec<Question>,
    /// Claude Code offered to remember the choice ("Always").
    pub always: bool,
    /// The notch is waiting for a click (false: answer in the terminal).
    pub card: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    /// Which tool: "claude", "codex", "gemini", ... or the name of your own AI.
    pub agent: String,
    /// Its colour (an index into the page's palette), kept for its whole life
    /// so its moon and dot don't change colour when the list is re-sorted.
    pub color: u8,
    /// The project folder's name.
    pub project: String,
    /// "idle", "working", "ask" or "done".
    pub state: String,
    /// Newest first, at most 3.
    pub steps: VecDeque<Step>,
    pub ask: Option<Ask>,
    pub at_ms: u64,
    /// When the newest event we acted on left Claude Code (relay start).
    /// Most hooks run async, so one can arrive after a later one.
    #[serde(skip)]
    pub event_at: u64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub question: String,
    pub header: String,
    pub multi: bool,
    pub options: Vec<Choice>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub label: String,
    pub description: String,
}

/// AskUserQuestion's questions, as the card shows them.
fn questions_of(input: &Value) -> Vec<Question> {
    input
        .get("questions")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .take(4)
                .map(|q| Question {
                    question: text(q, "question"),
                    header: text(q, "header"),
                    multi: q.get("multiSelect").and_then(Value::as_bool) == Some(true),
                    options: q
                        .get("options")
                        .and_then(Value::as_array)
                        .map(|o| {
                            o.iter()
                                .take(6)
                                .map(|c| Choice {
                                    label: text(c, "label"),
                                    description: text(c, "description"),
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

enum Reply {
    Ack,
    Decision(String),
}

#[derive(Default)]
pub struct Agents {
    sessions: Mutex<Vec<Session>>,
    pending: Mutex<HashMap<u64, mpsc::Sender<Reply>>>,
    /// A server's request id -> the ask it made (cards waiting on a server).
    remote: Mutex<HashMap<String, u64>>,
}

static NEXT_ASK: AtomicU64 = AtomicU64::new(1);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn short(s: &str) -> String {
    let line = s
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let mut out: String = line.chars().take(MAX_TEXT).collect();
    if line.chars().count() > MAX_TEXT || s.lines().filter(|l| !l.trim().is_empty()).count() > 1 {
        out.push('…');
    }
    out
}

fn base_name(p: &str) -> String {
    p.rsplit(['/', '\\'])
        .find(|s| !s.is_empty())
        .unwrap_or(p)
        .to_string()
}

fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// What a tool call is about, in a few words.
fn step_of(tool: &str, input: &Value) -> Step {
    let (verb, what) = match tool {
        "Bash" | "PowerShell" | "Monitor" => ("Run", short(&text(input, "command"))),
        "Read" => ("Read", base_name(&text(input, "file_path"))),
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => {
            let p = text(input, "file_path");
            let p = if p.is_empty() {
                text(input, "notebook_path")
            } else {
                p
            };
            ("Edit", base_name(&p))
        }
        "Grep" | "Glob" => ("Search", short(&text(input, "pattern"))),
        "WebSearch" => ("Search", short(&text(input, "query"))),
        "WebFetch" => (
            "Read",
            text(input, "url")
                .split('/')
                .nth(2)
                .unwrap_or_default()
                .to_string(),
        ),
        "Task" | "Agent" => ("Agent", short(&text(input, "description"))),
        t if t.starts_with("mcp__") => ("Use", t.rsplit("__").next().unwrap_or(t).to_string()),
        // Your own AI: just what it said.
        "Working" => ("Working", short(&text(input, "description"))),
        t => return other_step(t, input),
    };
    Step {
        verb: verb.to_string(),
        what,
    }
}

/// Another tool's call (Codex, Gemini CLI, Antigravity, Copilot, Cursor),
/// read from its name: "run_shell_command", "read_file", "replace", ...
fn other_step(tool: &str, input: &Value) -> Step {
    let first = |keys: &[&str]| {
        keys.iter()
            .map(|k| text(input, k))
            .find(|s| !s.is_empty())
            .unwrap_or_default()
    };
    let file = || {
        base_name(&first(&[
            "file_path",
            "path",
            "absolute_path",
            "filePath",
            "target_file",
            "dir_path",
        ]))
    };
    let t = tool.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    let (verb, what) = if has(&["shell", "bash", "command", "exec", "terminal", "powershell"]) {
        ("Run", short(&first(&["command", "cmd"])))
    } else if has(&[
        "edit", "write", "replace", "patch", "create", "delete", "insert",
    ]) {
        ("Edit", file())
    } else if has(&["grep", "search", "glob", "find", "list"]) {
        (
            "Search",
            short(&first(&["pattern", "query", "path", "dir_path"])),
        )
    } else if has(&["fetch", "web", "url", "browse"]) {
        (
            "Read",
            text(input, "url")
                .split('/')
                .nth(2)
                .unwrap_or_default()
                .to_string(),
        )
    } else if has(&["read", "view", "open", "cat"]) {
        ("Read", file())
    } else {
        (
            tool,
            short(&first(&["description", "command", "file_path", "path"])),
        )
    };
    Step {
        verb: verb.to_string(),
        what,
    }
}

/// The question in an AskUserQuestion / plan request, if any.
fn question_of(tool: &str, input: &Value) -> Option<String> {
    match tool {
        "AskUserQuestion" => input
            .get("questions")
            .and_then(Value::as_array)
            .and_then(|q| q.first())
            .map(|q| short(&text(q, "question")))
            .or_else(|| Some("Claude has a question".into())),
        "ExitPlanMode" => Some("Claude has a plan ready".into()),
        _ => None,
    }
}

impl Agents {
    pub fn view(&self) -> Vec<Session> {
        self.sessions.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Applies one hook event. Returns the new ask, if this event made one.
    /// The ask an event made (tests: most only care about that).
    #[cfg(test)]
    fn apply(&self, p: &Value, now: u64) -> Option<Ask> {
        self.apply_event(p, now).0
    }

    /// Applies one hook event: the ask it made, and whether a turn of work
    /// just finished (for the ding).
    pub(crate) fn apply_event(&self, p: &Value, now: u64) -> (Option<Ask>, bool) {
        let sid = text(p, "session_id");
        if sid.is_empty() {
            return (None, false);
        }
        let agent = match text(p, "glowtune_agent") {
            a if a.is_empty() => "claude".to_string(),
            a => a,
        };
        // Two tools could pick the same session id.
        let id = if agent == "claude" {
            sid
        } else {
            format!("{agent}:{sid}")
        };
        // A server's sessions never mix with this PC's, and say where they run.
        let host = text(p, "glowtune_host");
        let (id, project) = if host.is_empty() {
            (id, base_name(&text(p, "cwd")))
        } else {
            (
                format!("{host}/{id}"),
                format!("{} · {host}", base_name(&text(p, "cwd"))),
            )
        };
        let event = text(p, "hook_event_name");
        let Ok(mut list) = self.sessions.lock() else {
            return (None, false);
        };
        list.retain(|s| {
            now.saturating_sub(s.at_ms) < STALE_MS
                && !(s.state == "done" && now.saturating_sub(s.at_ms) > DONE_KEEP_MS)
        });
        if event == "SessionEnd" {
            list.retain(|s| s.id != id);
            tracing::info!("agents: a session ended ({} left)", list.len());
            return (None, false);
        }
        let i = match list.iter().position(|s| s.id == id) {
            Some(i) => i,
            None => {
                if list.len() >= MAX_SESSIONS {
                    list.sort_by_key(|s| std::cmp::Reverse(s.at_ms));
                    list.truncate(MAX_SESSIONS - 1);
                }
                let color = (0..COLORS)
                    .find(|c| !list.iter().any(|s| s.color == *c))
                    .unwrap_or((list.len() % COLORS as usize) as u8);
                list.push(Session {
                    id: id.clone(),
                    agent,
                    color,
                    project,
                    state: "idle".into(),
                    steps: VecDeque::new(),
                    ask: None,
                    at_ms: now,
                    event_at: 0,
                });
                tracing::info!("agents: a session started ({} now)", list.len());
                list.len() - 1
            }
        };
        let s = &mut list[i];
        s.at_ms = now;
        // Older than what we already showed: keep its step, not its state
        // (a late PreToolUse must not wipe the ask that came after it).
        let at = p.get("glowtune_at").and_then(Value::as_u64).unwrap_or(now);
        let late = at < s.event_at;
        if !late {
            s.event_at = at;
        }
        let tool = text(p, "tool_name");
        let input = p.get("tool_input").cloned().unwrap_or(Value::Null);
        let mut made = None;
        let mut finished = false;
        // The "--ask" hook: the card answers the question.
        let card_question = p.get("glowtune_ask").and_then(Value::as_bool) == Some(true);
        match event.as_str() {
            "SessionStart" => {}
            "UserPromptSubmit" if !late => {
                s.state = "working".into();
                s.ask = None;
            }
            // The plain (async) hook seeing a question: the ask hook or the
            // permission request shows it; this one must not clear it.
            "PreToolUse" if !card_question && ANSWERED_ELSEWHERE.contains(&tool.as_str()) => {}
            "PreToolUse" if card_question => {
                let ask = Ask {
                    id: NEXT_ASK.fetch_add(1, Ordering::Relaxed),
                    tool: tool.clone(),
                    what: question_of(&tool, &input).unwrap_or_default(),
                    question: question_of(&tool, &input),
                    questions: questions_of(&input),
                    always: false,
                    card: true,
                };
                tracing::info!("agents: a question for the card");
                s.state = "ask".into();
                s.ask = Some(ask.clone());
                made = Some(ask);
            }
            "PreToolUse" => {
                if !late {
                    s.state = "working".into();
                    s.ask = None;
                }
                let step = step_of(&tool, &input);
                if s.steps.front() != Some(&step) {
                    s.steps.push_front(step);
                    s.steps.truncate(3);
                }
            }
            "PermissionRequest" => {
                let question = question_of(&tool, &input);
                let what = match step_of(&tool, &input) {
                    st if st.what.is_empty() => tool.clone(),
                    st => st.what,
                };
                let ask = Ask {
                    id: NEXT_ASK.fetch_add(1, Ordering::Relaxed),
                    tool,
                    what,
                    always: p
                        .get("permission_suggestions")
                        .and_then(Value::as_array)
                        .is_some_and(|a| !a.is_empty()),
                    question,
                    questions: Vec::new(),
                    card: p.get("glowtune_waits").and_then(Value::as_bool) == Some(true),
                };
                tracing::info!("agents: {} asks (card: {})", ask.tool, ask.card);
                s.state = "ask".into();
                s.ask = Some(ask.clone());
                made = Some(ask);
            }
            "Stop" if !late => {
                finished = matches!(s.state.as_str(), "working" | "ask");
                s.state = "done".into();
                s.ask = None;
            }
            _ => {}
        }
        (made, finished)
    }

    /// The ask is over (answered here, in the terminal, or timed out).
    fn settle(&self, ask_id: u64, back_to_work: bool) {
        if let Ok(mut list) = self.sessions.lock() {
            for s in list.iter_mut() {
                if s.ask.as_ref().is_some_and(|a| a.id == ask_id) {
                    s.ask = None;
                    if back_to_work {
                        s.state = "working".into();
                    }
                }
            }
        }
        if let Ok(mut p) = self.pending.lock() {
            p.remove(&ask_id);
        }
    }

    /// The card stays, but nobody waits on it: "answer in the terminal".
    fn uncard(&self, ask_id: u64) {
        if let Ok(mut list) = self.sessions.lock() {
            for s in list.iter_mut() {
                if let Some(a) = s.ask.as_mut().filter(|a| a.id == ask_id) {
                    a.card = false;
                }
            }
        }
        if let Ok(mut p) = self.pending.lock() {
            p.remove(&ask_id);
        }
    }

    fn any_card(&self) -> bool {
        self.sessions
            .lock()
            .is_ok_and(|l| l.iter().any(|s| s.ask.as_ref().is_some_and(|a| a.card)))
    }
}

/// What the notch's light shows for these sessions. A chat with a model on this
/// PC never lights it (nor dings): every reply would.
fn light_of(sessions: &[Session]) -> Option<overlay::LightTone> {
    let any = |state: &str| {
        sessions
            .iter()
            .any(|s| s.state == state && !crate::local_models::is_local(&s.agent))
    };
    if any("ask") {
        Some(overlay::LightTone::Ask)
    } else if any("working") {
        Some(overlay::LightTone::Work)
    } else {
        None
    }
}

fn publish(app: &AppHandle) {
    let Some(agents) = app.try_state::<Agents>() else {
        return;
    };
    let view = agents.view();
    crate::notch::set_agent_ask(app, agents.any_card());
    crate::notch::set_agent_light(app, light_of(&view));
    let _ = app.emit("agents", view);
}

/// Starts the pipe server (one thread, asleep until a relay connects).
pub fn start(app: &AppHandle) {
    app.manage(Agents::default());
    #[cfg(windows)]
    {
        let app = app.clone();
        let _ = std::thread::Builder::new()
            .name("glowtune-agents".into())
            .spawn(move || server::run(app));
    }
}

/// A model server on this PC at work (local_models.rs): a row on the notch,
/// no ding (every reply of a chat would ring).
pub(crate) fn take_local(app: &AppHandle, payload: &Value) {
    let Some(agents) = app.try_state::<Agents>() else {
        return;
    };
    agents.apply_event(payload, now_ms());
    publish(app);
}

/// An event from a server you watch (agent_remote.rs): shown, never answered
/// here (it was cleaned to make no card).
pub(crate) fn take_remote(app: &AppHandle, payload: &Value) {
    let Some(agents) = app.try_state::<Agents>() else {
        return;
    };
    let (_, finished) = agents.apply_event(payload, now_ms());
    if finished {
        crate::notch::agent_finished(app);
    }
    if finished && crate::current_settings(app).agent_ding {
        let _ = app.emit("agent-done", text(payload, "cwd"));
    }
    publish(app);
}

/// An event from a server you watch. A permission request that carries a good
/// request id (agent_remote.rs checked it) gets a card, if one can be seen;
/// everything else is only shown.
pub(crate) fn take_remote_ask(app: &AppHandle, payload: &Value) {
    let Some(req) = payload
        .get("glowtune_req")
        .and_then(Value::as_str)
        .map(str::to_string)
    else {
        return take_remote(app, payload);
    };
    let Some(agents) = app.try_state::<Agents>() else {
        return;
    };
    let agy = text(payload, "glowtune_agent") == "antigravity";
    let s = crate::current_settings(app);
    let away = app
        .try_state::<crate::notch::NotchState>()
        .map(|st| crate::notch::current_view(&st))
        .is_some_and(|v| v.away == Some("fullscreen"));
    let full = agents
        .remote
        .lock()
        .map_or(true, |m| m.len() >= MAX_REMOTE_ASKS);
    // The same rules as a card on this PC (Antigravity's is behind its switch).
    if !s.notch_enabled || away || full || (agy && !s.agy_cards) {
        take_remote(app, payload);
        crate::agent_remote::send_reply(&req, "pass");
        return;
    }
    let mut p = payload.clone();
    p["hook_event_name"] = json!("PermissionRequest");
    p["glowtune_waits"] = json!(true);
    let Some(ask) = agents.apply_event(&p, now_ms()).0.filter(|a| a.card) else {
        publish(app);
        crate::agent_remote::send_reply(&req, "pass");
        return;
    };
    let (tx, rx) = mpsc::channel();
    if let Ok(mut m) = agents.pending.lock() {
        m.insert(ask.id, tx);
    }
    if let Ok(mut m) = agents.remote.lock() {
        m.insert(req.clone(), ask.id);
    }
    // "A card is coming": the hook keeps waiting for a click.
    crate::agent_remote::send_reply(&req, "ack");
    publish(app);
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("glowtune-remote-ask".into())
        .spawn(move || remote_wait(&app, ask.id, &req, &rx));
}

/// Waits for the click on a server's card, then tells the server. One short
/// thread per card (at most MAX_REMOTE_ASKS), gone with the card.
fn remote_wait(app: &AppHandle, ask_id: u64, req: &str, rx: &mpsc::Receiver<Reply>) {
    let Some(agents) = app.try_state::<Agents>() else {
        return;
    };
    let forget = || {
        if let Ok(mut m) = agents.remote.lock() {
            m.remove(req);
        }
    };
    // The notch must really show the card, as for a card on this PC.
    if !matches!(rx.recv_timeout(ACK_TIMEOUT), Ok(Reply::Ack)) {
        agents.uncard(ask_id);
        forget();
        publish(app);
        crate::agent_remote::send_reply(req, "pass");
        return;
    }
    let deadline = std::time::Instant::now() + REMOTE_BUDGET;
    let word = loop {
        match rx.recv_timeout(Duration::from_millis(250)) {
            Ok(Reply::Decision(w)) => break Some(w),
            Ok(Reply::Ack) => {}
            // Dealt with elsewhere (the hook says it was answered in the
            // terminal or timed out): nothing left to do here.
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                forget();
                return;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if std::time::Instant::now() >= deadline {
                    break None;
                }
            }
        }
    };
    forget();
    let reply = match word.as_deref() {
        Some("allow" | "always") => "allow",
        Some("deny") => "deny",
        _ => "pass",
    };
    match reply {
        "pass" => agents.uncard(ask_id),
        _ => agents.settle(ask_id, reply == "allow"),
    }
    publish(app);
    crate::agent_remote::send_reply(req, reply);
}

/// The server's hook gave up waiting: you answered in its terminal (the work
/// goes on), or nobody answered in time (the terminal asks).
pub(crate) fn take_remote_settled(app: &AppHandle, req: &str, terminal: bool) {
    let Some(agents) = app.try_state::<Agents>() else {
        return;
    };
    let id = agents.remote.lock().ok().and_then(|mut m| m.remove(req));
    let Some(id) = id else {
        return;
    };
    if terminal {
        agents.settle(id, true);
    } else {
        agents.uncard(id);
    }
    publish(app);
}

/// One relay connection: read its line, act on it, answer if it waits.
fn handle(app: &AppHandle, conn: &mut dyn Conn) {
    let Some(line) = conn.read_line() else {
        return;
    };
    let Ok(mut payload) = serde_json::from_slice::<Value>(&line) else {
        return;
    };
    let Some(agents) = app.try_state::<Agents>() else {
        return;
    };
    // Which window this session runs in (for "Open terminal"), once per session.
    if let Some(key) = session_key(&payload) {
        let pid = conn.client_pid();
        if pid != 0 {
            crate::session_window::note(&key, pid);
        }
    }
    // Antigravity's command or file write (the relay is waiting): a card if
    // the switch is on, else only a step, and the relay is let go at once.
    if payload.get("glowtune_agy_perm").and_then(Value::as_bool) == Some(true) {
        if crate::current_settings(app).agy_cards {
            payload["hook_event_name"] = json!("PermissionRequest");
            payload["glowtune_waits"] = json!(true);
        } else {
            agents.apply_event(&payload, now_ms());
            publish(app);
            conn.answer("");
            return;
        }
    }
    let (ask, finished) = agents.apply_event(&payload, now_ms());
    if finished {
        crate::notch::agent_finished(app);
    }
    if finished && crate::current_settings(app).agent_ding {
        let _ = app.emit("agent-done", text(&payload, "cwd"));
    }
    let Some(ask) = ask.filter(|a| a.card) else {
        publish(app);
        return;
    };
    // Only wait for a click if a card can really be seen.
    let s = crate::current_settings(app);
    let view = app
        .try_state::<crate::notch::NotchState>()
        .map(|st| crate::notch::current_view(&st));
    let away = view.as_ref().is_some_and(|v| v.away == Some("fullscreen"));
    if !s.notch_enabled || away {
        agents.uncard(ask.id);
        publish(app);
        conn.answer("");
        return;
    }
    let (tx, rx) = mpsc::channel();
    if let Ok(mut p) = agents.pending.lock() {
        p.insert(ask.id, tx);
    }
    publish(app);
    if !matches!(rx.recv_timeout(ACK_TIMEOUT), Ok(Reply::Ack)) {
        agents.uncard(ask.id);
        publish(app);
        conn.answer("");
        return;
    }
    let deadline = std::time::Instant::now() + DECISION_TIMEOUT;
    let word = loop {
        match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(Reply::Decision(w)) => break Some(w),
            Ok(Reply::Ack) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break None,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Answered in the terminal: Claude Code ended the relay.
                if conn.closed() {
                    agents.settle(ask.id, true);
                    publish(app);
                    return;
                }
                if std::time::Instant::now() >= deadline {
                    break None;
                }
            }
        }
    };
    agents.settle(ask.id, word.as_deref().is_some_and(|w| w != "deny"));
    publish(app);
    conn.answer(word.as_deref().unwrap_or(""));
}

/// What a relay connection can do.
trait Conn {
    fn read_line(&mut self) -> Option<Vec<u8>>;
    fn answer(&mut self, word: &str);
    /// The relay is gone.
    fn closed(&mut self) -> bool;
    /// The relay's process (0 if unknown).
    fn client_pid(&self) -> u32 {
        0
    }
}

/// The id a session goes by in the list (as `apply_event` makes it), or None
/// for a session on another machine (its window isn't on this PC).
fn session_key(p: &Value) -> Option<String> {
    let sid = text(p, "session_id");
    if sid.is_empty() || !text(p, "glowtune_host").is_empty() {
        return None;
    }
    Some(match text(p, "glowtune_agent") {
        a if a.is_empty() || a == "claude" => sid,
        a => format!("{a}:{sid}"),
    })
}

/// "Open terminal": brings forward the window this session runs in.
#[tauri::command]
pub fn agent_open(id: String, agents: tauri::State<'_, Agents>) -> bool {
    let folder = agents
        .view()
        .into_iter()
        .find(|s| s.id == id)
        .map(|s| s.project)
        .unwrap_or_default();
    let ok = crate::session_window::open(&id, &folder);
    tracing::info!(
        "agents: open terminal: {}",
        if ok { "found" } else { "no window" }
    );
    ok
}

#[tauri::command]
pub fn agents_get(agents: tauri::State<'_, Agents>) -> Vec<Session> {
    agents.view()
}

/// The notch shows the card for this ask.
#[tauri::command]
pub fn agent_ack(id: u64, agents: tauri::State<'_, Agents>) {
    if let Ok(p) = agents.pending.lock()
        && let Some(tx) = p.get(&id)
    {
        let _ = tx.send(Reply::Ack);
    }
}

/// A click on the card: "allow", "always" or "deny"; for a question
/// "answer" (with one answer per question: a label or a list of labels) or
/// "terminal" (let the terminal ask it).
#[tauri::command]
pub fn agent_answer(
    id: u64,
    decision: String,
    answers: Option<Vec<Value>>,
    agents: tauri::State<'_, Agents>,
) {
    let word = match decision.as_str() {
        "allow" | "always" | "deny" => decision,
        "terminal" => String::new(),
        "answer" => match answers.filter(|a| (1..=4).contains(&a.len())) {
            Some(a) => json!({ "answers": a }).to_string(),
            None => return,
        },
        _ => return,
    };
    if let Ok(p) = agents.pending.lock()
        && let Some(tx) = p.get(&id)
    {
        let _ = tx.send(Reply::Decision(word));
    }
}

/// Forgets finished sessions.
#[tauri::command]
pub fn agents_clear_done(app: AppHandle, agents: tauri::State<'_, Agents>) {
    if let Ok(mut l) = agents.sessions.lock() {
        l.retain(|s| s.state != "done");
    }
    publish(&app);
}

// ---------- the pipe (Windows) ----------

#[cfg(windows)]
mod server {
    use std::io::{Read, Write};
    use std::os::windows::io::{FromRawHandle, OwnedHandle};

    use windows::Win32::Foundation::{ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
        PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
        PIPE_WAIT, PeekNamedPipe,
    };
    use windows::core::HSTRING;

    use super::{Conn, MAX_LINE, handle};
    use tauri::AppHandle;

    /// A pipe instance only our own user (and the system) can open.
    pub(super) fn instance(name: &str, first: bool) -> Option<HANDLE> {
        let sid = crate::agent_hook::win::current_user_sid()?;
        let sddl = HSTRING::from(format!("D:P(A;;GA;;;SY)(A;;GA;;;{sid})"));
        let mut sd = PSECURITY_DESCRIPTOR::default();
        // SAFETY: the descriptor is freed below; the attributes only borrow it.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &sddl,
                SDDL_REVISION_1,
                &mut sd,
                None,
            )
            .ok()?;
            let sa = SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: sd.0,
                bInheritHandle: false.into(),
            };
            let mut open = PIPE_ACCESS_DUPLEX;
            if first {
                open |= FILE_FLAG_FIRST_PIPE_INSTANCE;
            }
            let h = CreateNamedPipeW(
                &HSTRING::from(name),
                open,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                4096,
                64 * 1024,
                0,
                Some(&sa),
            );
            let _ = LocalFree(Some(HLOCAL(sd.0)));
            (!h.is_invalid()).then_some(h)
        }
    }

    pub fn run(app: AppHandle) {
        let name = crate::agent_hook::pipe_name();
        let mut first = true;
        loop {
            let Some(h) = instance(&name, first) else {
                if first {
                    // Someone else holds our name (another Glowtune?): give up.
                    tracing::warn!("agents: could not open the agent pipe");
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
                continue;
            };
            first = false;
            // SAFETY: `h` is our pipe instance; blocks until a relay connects.
            let ok = match unsafe { ConnectNamedPipe(h, None) } {
                Ok(()) => true,
                Err(e) => e.code() == ERROR_PIPE_CONNECTED.to_hresult(),
            };
            // SAFETY: from here the handle is owned (and closed) by OwnedHandle.
            let owned = unsafe { OwnedHandle::from_raw_handle(h.0) };
            if !ok {
                continue;
            }
            let mut pid = 0u32;
            // SAFETY: a connected pipe instance.
            let _ = unsafe { GetNamedPipeClientProcessId(h, &mut pid) };
            if !crate::agent_hook::win::pid_is_same_user(pid) {
                tracing::warn!("agents: refused a connection from another user");
                continue;
            }
            let app = app.clone();
            let _ = std::thread::Builder::new()
                .name("glowtune-agent".into())
                .spawn(move || {
                    let mut conn = Pipe {
                        file: std::fs::File::from(owned),
                    };
                    handle(&app, &mut conn);
                    conn.done();
                });
        }
    }

    pub(super) struct Pipe {
        pub(super) file: std::fs::File,
    }

    impl Pipe {
        fn raw(&self) -> HANDLE {
            use std::os::windows::io::AsRawHandle;
            HANDLE(self.file.as_raw_handle())
        }
        fn done(&mut self) {
            let _ = self.file.flush();
            // SAFETY: our connected instance; closed when `file` drops.
            let _ = unsafe { DisconnectNamedPipe(self.raw()) };
        }
    }

    impl Conn for Pipe {
        fn read_line(&mut self) -> Option<Vec<u8>> {
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                match self.file.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        buf.extend_from_slice(&chunk[..n]);
                        if buf.contains(&b'\n') {
                            break;
                        }
                        if buf.len() > MAX_LINE {
                            return None;
                        }
                    }
                    Err(_) => break,
                }
            }
            let end = buf.iter().position(|b| *b == b'\n').unwrap_or(buf.len());
            buf.truncate(end);
            (!buf.is_empty()).then_some(buf)
        }
        fn answer(&mut self, word: &str) {
            let _ = self.file.write_all(format!("{word}\n").as_bytes());
            let _ = self.file.flush();
        }
        fn client_pid(&self) -> u32 {
            let mut pid = 0u32;
            // SAFETY: our connected instance.
            let _ = unsafe { GetNamedPipeClientProcessId(self.raw(), &mut pid) };
            pid
        }
        fn closed(&mut self) -> bool {
            let mut avail = 0u32;
            // SAFETY: a peek with no buffer; fails once the client is gone.
            unsafe { PeekNamedPipe(self.raw(), None, 0, None, Some(&mut avail), None) }.is_err()
        }
    }
}

// ---------- installing into Claude Code ----------

/// Claude Code's folder: CLAUDE_CONFIG_DIR if set, else ~/.claude.
pub fn claude_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d));
    }
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join(".claude"))
}

/// The program Claude Code runs. The Store copy goes through its stable
/// app alias (the package folder changes with every version).
pub(crate) fn hook_exe() -> Option<String> {
    if crate::update::packaged() {
        let local = std::env::var_os("LOCALAPPDATA")?;
        return Some(
            PathBuf::from(local)
                .join("Microsoft")
                .join("WindowsApps")
                .join("glowtune.exe")
                .to_string_lossy()
                .into_owned(),
        );
    }
    std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

fn is_ours(entry: &Value) -> bool {
    entry
        .get("hooks")
        .and_then(Value::as_array)
        .is_some_and(|hs| {
            hs.iter().any(|h| {
                h.get("args")
                    .and_then(Value::as_array)
                    .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(MARKER)))
            })
        })
}

fn unexpected(what: &str) -> String {
    format!("Claude Code's settings.json has an unusual {what}, so we left it alone.")
}

/// The settings with our hooks added (any old ones of ours replaced).
fn merged(existing: &Value, exe: &str) -> Result<Value, String> {
    let mut root = match existing {
        Value::Object(m) => m.clone(),
        Value::Null => Map::new(),
        _ => return Err(unexpected("shape")),
    };
    let mut hooks = match root.get("hooks") {
        None => Map::new(),
        Some(Value::Object(h)) => h.clone(),
        Some(_) => return Err(unexpected("\"hooks\"")),
    };
    for (event, timeout) in HOOK_EVENTS {
        let mut list = match hooks.get(*event) {
            None => Vec::new(),
            Some(Value::Array(l)) => l.clone(),
            Some(_) => return Err(unexpected(&format!("\"hooks.{event}\""))),
        };
        list.retain(|e| !is_ours(e));
        list.push(json!({
            "hooks": [{
                "type": "command",
                "command": exe,
                "args": [MARKER, event],
                "timeout": timeout,
            }]
        }));
        if *event != "PermissionRequest"
            && let Some(h) = list
                .last_mut()
                .and_then(|e| e.get_mut("hooks"))
                .and_then(|h| h.get_mut(0))
                .and_then(Value::as_object_mut)
        {
            h.insert("async".into(), Value::Bool(true));
        }
        if *event == "PreToolUse" {
            // Questions wait for the card (not async): answered from the notch.
            list.push(json!({
                "matcher": "AskUserQuestion",
                "hooks": [{
                    "type": "command",
                    "command": exe,
                    "args": [MARKER, event, "--ask"],
                    "timeout": 120,
                }]
            }));
        }
        hooks.insert((*event).to_string(), Value::Array(list));
    }
    root.insert("hooks".into(), Value::Object(hooks));
    Ok(Value::Object(root))
}

/// The settings with every entry of ours removed, nothing else touched.
fn without_ours(existing: &Value) -> Result<Value, String> {
    let mut root = match existing {
        Value::Object(m) => m.clone(),
        Value::Null => return Ok(Value::Null),
        _ => return Err(unexpected("shape")),
    };
    let hooks = match root.get("hooks") {
        None => return Ok(Value::Object(root)),
        Some(Value::Object(h)) => h.clone(),
        Some(_) => return Err(unexpected("\"hooks\"")),
    };
    let mut out = Map::new();
    for (event, v) in hooks {
        match v.as_array() {
            Some(l) => {
                let kept: Vec<Value> = l.iter().filter(|e| !is_ours(e)).cloned().collect();
                if !kept.is_empty() {
                    out.insert(event, Value::Array(kept));
                }
            }
            None => {
                out.insert(event, v);
            }
        }
    }
    if out.is_empty() {
        root.remove("hooks");
    } else {
        root.insert("hooks".into(), Value::Object(out));
    }
    Ok(Value::Object(root))
}

fn installed_in(v: &Value) -> bool {
    v.get("hooks").and_then(Value::as_object).is_some_and(|h| {
        h.values()
            .filter_map(Value::as_array)
            .any(|l| l.iter().any(is_ours))
    })
}

fn read_settings(path: &Path) -> Result<Value, String> {
    match std::fs::read(path) {
        Ok(b) if b.iter().all(u8::is_ascii_whitespace) => Ok(Value::Null),
        Ok(b) => {
            let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b);
            serde_json::from_slice(b).map_err(|_| {
                "Claude Code's settings.json isn't plain JSON, so we left it alone.".to_string()
            })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Value::Null),
        Err(e) => Err(format!("Couldn't read Claude Code's settings: {e}")),
    }
}

/// Writes `v` to `path`, after a dated copy of what was there.
fn write_settings(path: &Path, v: &Value, stamp: &str) -> Result<Option<PathBuf>, String> {
    let backup = if path.exists() {
        let b = path.with_file_name(format!("settings.json.glowtune-backup-{stamp}"));
        std::fs::copy(path, &b).map_err(|e| format!("Couldn't back up settings.json: {e}"))?;
        Some(b)
    } else {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        None
    };
    let mut text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    text.push('\n');
    let tmp = path.with_extension("json.glowtune-tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("Couldn't write settings.json: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("Couldn't write settings.json: {e}"))?;
    Ok(backup)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HookStatus {
    pub installed: bool,
    pub settings_path: String,
    /// Claude Code seems to be on this PC (its folder exists).
    pub found: bool,
    /// Ours are there but point at another copy of Glowtune (moved, a test
    /// build) or are from an older setup: Reconnect fixes it.
    pub stale: bool,
}

fn status_in(dir: &Path, exe: Option<&str>) -> HookStatus {
    let path = dir.join("settings.json");
    let current = read_settings(&path).ok();
    let installed = current.as_ref().is_some_and(installed_in);
    HookStatus {
        installed,
        settings_path: path.to_string_lossy().into_owned(),
        found: dir.exists(),
        stale: installed
            && current
                .zip(exe)
                .is_some_and(|(v, exe)| merged(&v, exe).is_ok_and(|m| m != v)),
    }
}

pub(crate) fn stamp() -> String {
    let s = now_ms() / 1000;
    let (d, t) = (s / 86_400, s % 86_400);
    // Days since 1970 → y-m-d (civil from days, Howard Hinnant).
    let z = d as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        t / 3600,
        t % 3600 / 60,
        t % 60
    )
}

fn install_in(dir: &Path, exe: &str, on: bool) -> Result<HookStatus, String> {
    let path = dir.join("settings.json");
    let current = read_settings(&path)?;
    let next = if on {
        merged(&current, exe)?
    } else {
        without_ours(&current)?
    };
    if next != current && !(next.is_null() && current.is_null()) {
        write_settings(&path, &next, &stamp())?;
    }
    Ok(status_in(dir, on.then_some(exe)))
}

#[tauri::command]
pub fn agents_hook_status() -> Option<HookStatus> {
    claude_dir().map(|d| status_in(&d, hook_exe().as_deref()))
}

/// Adds (true) or removes (false) our hooks in Claude Code's settings.json.
/// Only ever called from a click in Settings.
#[tauri::command]
pub fn agents_hook_install(app: AppHandle, on: bool) -> Result<HookStatus, String> {
    let dir = claude_dir().ok_or("Couldn't find your user folder")?;
    let exe = hook_exe().ok_or("Couldn't find Glowtune's own program file")?;
    let r = install_in(&dir, &exe, on);
    match &r {
        Ok(_) => tracing::info!(
            "agents: Claude Code hooks {}",
            if on { "added" } else { "removed" }
        ),
        Err(e) => tracing::warn!("agents: hooks not changed: {e}"),
    }
    if let Ok(s) = &r {
        let _ = app.emit("agents-hook", s);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real Win32 path: our pipe instance, the relay connecting and
    /// checking it's us, one line each way.
    #[cfg(windows)]
    #[test]
    fn relay_and_pipe_talk() {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        use windows::Win32::System::Pipes::ConnectNamedPipe;
        let name = format!(
            "{}-test-{}",
            crate::agent_hook::pipe_name(),
            std::process::id()
        );
        let h = server::instance(&name, true).expect("pipe");
        let raw = h.0 as usize;
        let srv = std::thread::spawn(move || {
            let h = windows::Win32::Foundation::HANDLE(raw as *mut _);
            // SAFETY: our instance; blocks until the relay connects.
            let _ = unsafe { ConnectNamedPipe(h, None) };
            // SAFETY: owned from here on.
            let owned = unsafe { OwnedHandle::from_raw_handle(h.0) };
            let mut c = server::Pipe {
                file: std::fs::File::from(owned),
            };
            let line = c.read_line().unwrap();
            assert_eq!(line, br#"{"hook_event_name":"PermissionRequest"}"#);
            assert!(!c.closed());
            c.answer("allow");
        });
        let mut f = crate::agent_hook::win::connect(&name).expect("connect");
        let got = crate::agent_hook::talk_to(
            &mut f,
            "{\"hook_event_name\":\"PermissionRequest\"}\n",
            true,
        );
        srv.join().unwrap();
        assert_eq!(got.as_deref(), Some("allow"));
        // Nobody serving: the relay gives up at once.
        let t = std::time::Instant::now();
        assert!(crate::agent_hook::win::connect(&format!("{name}-none")).is_none());
        assert!(t.elapsed() < std::time::Duration::from_millis(100));
    }

    fn ev(event: &str, extra: Value) -> Value {
        let mut v =
            json!({ "session_id": "s1", "cwd": "C:\\code\\glowtune", "hook_event_name": event });
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    }

    #[test]
    fn each_session_keeps_its_colour_and_tools_dont_mix() {
        let a = Agents::default();
        a.apply(&ev("SessionStart", json!({ "session_id": "a" })), 1);
        a.apply(&ev("SessionStart", json!({ "session_id": "b" })), 2);
        a.apply(
            &ev(
                "SessionStart",
                json!({ "session_id": "a", "glowtune_agent": "codex" }),
            ),
            3,
        );
        let v = a.view();
        assert_eq!(v.iter().map(|s| s.color).collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(v[0].agent, "claude");
        assert_eq!(
            (v[2].agent.as_str(), v[2].id.as_str()),
            ("codex", "codex:a")
        );
        // The first one goes; a new one takes the free colour, the others keep theirs.
        a.apply(&ev("SessionEnd", json!({ "session_id": "a" })), 4);
        a.apply(&ev("SessionStart", json!({ "session_id": "c" })), 5);
        let v = a.view();
        assert_eq!(
            v.iter()
                .map(|s| (s.id.as_str(), s.color))
                .collect::<Vec<_>>(),
            [("b", 1), ("codex:a", 2), ("c", 0)]
        );
    }

    #[test]
    fn a_session_works_asks_and_finishes() {
        let a = Agents::default();
        a.apply(&ev("SessionStart", json!({})), 1);
        assert_eq!(a.view()[0].project, "glowtune");
        a.apply(&ev("PreToolUse", json!({ "tool_name": "Read", "tool_input": { "file_path": "C:\\code\\glowtune\\HANDOFF.md" } })), 2);
        a.apply(
            &ev(
                "PreToolUse",
                json!({ "tool_name": "Bash", "tool_input": { "command": "cargo test\n--quiet" } }),
            ),
            3,
        );
        let s = &a.view()[0];
        assert_eq!(s.state, "working");
        assert_eq!(
            s.steps[0],
            Step {
                verb: "Run".into(),
                what: "cargo test…".into()
            }
        );
        assert_eq!(s.steps[1].what, "HANDOFF.md");
        let ask = a
            .apply(&ev("PermissionRequest", json!({ "tool_name": "Bash", "tool_input": { "command": "rm -rf target" }, "permission_suggestions": [{}], "glowtune_waits": true })), 4)
            .unwrap();
        assert!(ask.card && ask.always);
        assert_eq!(ask.what, "rm -rf target");
        assert!(a.any_card());
        a.settle(ask.id, true);
        assert_eq!(a.view()[0].state, "working");
        assert!(!a.any_card());
        a.apply(&ev("Stop", json!({})), 5);
        assert_eq!(a.view()[0].state, "done");
        a.apply(&ev("SessionEnd", json!({})), 6);
        assert!(a.view().is_empty());
    }

    #[test]
    fn a_question_for_the_card_and_the_ding() {
        let a = Agents::default();
        a.apply(&ev("UserPromptSubmit", json!({})), 1);
        let q = json!({ "tool_name": "AskUserQuestion", "tool_input": { "questions": [{ "question": "Which colour?", "header": "Colour", "options": [{ "label": "Red", "description": "warm" }, { "label": "Blue" }] }] } });
        let mut with_ask = q.clone();
        with_ask["glowtune_ask"] = json!(true);
        let ask = a.apply(&ev("PreToolUse", with_ask), 2).unwrap();
        assert!(ask.card);
        assert_eq!(ask.questions[0].options[0].label, "Red");
        assert_eq!(ask.questions[0].options[0].description, "warm");
        // The plain async PreToolUse for the same question changes nothing.
        assert!(a.apply(&ev("PreToolUse", q), 3).is_none());
        assert_eq!(a.view()[0].state, "ask");
        a.settle(ask.id, true);
        assert!(a.apply_event(&ev("Stop", json!({})), 4).1);
        // A Stop with no work before it (or a second one): no ding.
        assert!(!a.apply_event(&ev("Stop", json!({})), 5).1);
    }

    #[test]
    fn a_late_async_event_does_not_wipe_a_newer_ask() {
        let a = Agents::default();
        let ask = a
            .apply(&ev("PermissionRequest", json!({ "tool_name": "Bash", "tool_input": { "command": "ls" }, "glowtune_waits": true, "glowtune_at": 20 })), 2)
            .unwrap();
        // Its own PreToolUse left Claude Code first but got here second.
        a.apply(&ev("PreToolUse", json!({ "tool_name": "Bash", "tool_input": { "command": "ls" }, "glowtune_at": 10 })), 3);
        let s = &a.view()[0];
        assert_eq!(s.state, "ask");
        assert_eq!(s.ask.as_ref().map(|x| x.id), Some(ask.id));
        assert_eq!(s.steps[0].what, "ls");
        // A Stop that is older than the last step doesn't end it either.
        a.settle(ask.id, true);
        a.apply(&ev("PreToolUse", json!({ "tool_name": "Read", "tool_input": { "file_path": "a.md" }, "glowtune_at": 40 })), 4);
        a.apply(&ev("Stop", json!({ "glowtune_at": 30 })), 5);
        assert_eq!(a.view()[0].state, "working");
    }

    #[test]
    fn a_question_is_shown_without_a_card() {
        let a = Agents::default();
        let ask = a
            .apply(&ev("PermissionRequest", json!({ "tool_name": "AskUserQuestion", "tool_input": { "questions": [{ "question": "Which look?" }] }, "glowtune_waits": false })), 1)
            .unwrap();
        assert!(!ask.card);
        assert_eq!(ask.question.as_deref(), Some("Which look?"));
        assert!(!a.any_card());
    }

    #[test]
    fn the_light_follows_agents_but_not_a_chat_on_this_pc() {
        let a = Agents::default();
        let ev = |id: &str, agent: &str, event: &str| json!({"session_id": id, "glowtune_agent": agent, "hook_event_name": event, "tool_name": "Bash"});
        a.apply(&ev("1", "ollama", "UserPromptSubmit"), 1);
        assert_eq!(light_of(&a.view()), None);
        a.apply(&ev("2", "claude", "UserPromptSubmit"), 2);
        assert_eq!(light_of(&a.view()), Some(overlay::LightTone::Work));
        a.apply(&ev("3", "codex", "PermissionRequest"), 3);
        assert_eq!(light_of(&a.view()), Some(overlay::LightTone::Ask));
    }

    #[test]
    fn finished_and_forgotten_sessions_go() {
        let a = Agents::default();
        a.apply(&ev("Stop", json!({})), 1);
        let mut other = ev("SessionStart", json!({}));
        other["session_id"] = "s2".into();
        a.apply(&other, 1 + DONE_KEEP_MS + 1);
        assert_eq!(a.view().len(), 1);
        assert_eq!(a.view()[0].id, "s2");
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "glowtune-agents-test-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn install_keeps_everything_else_and_uninstall_removes_only_ours() {
        let dir = scratch("merge");
        let path = dir.join("settings.json");
        let theirs = json!({
            "model": "opus",
            "hooks": { "PreToolUse": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "my-check" }] }] }
        });
        std::fs::write(&path, serde_json::to_string(&theirs).unwrap()).unwrap();
        let st = install_in(&dir, "C:\\Apps\\glowtune.exe", true).unwrap();
        assert!(st.installed);
        let v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(v["model"], "opus");
        let pre = v["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(pre.len(), 3);
        assert_eq!(pre[0]["hooks"][0]["command"], "my-check");
        assert_eq!(
            pre[1]["hooks"][0]["args"],
            json!(["--agent-hook", "PreToolUse"])
        );
        assert_eq!(
            v["hooks"]["PermissionRequest"][0]["hooks"][0]["timeout"],
            120
        );
        // Only the permission ask and questions make Claude Code wait.
        assert_eq!(pre[1]["hooks"][0]["async"], true);
        assert_eq!(pre[2]["matcher"], "AskUserQuestion");
        assert_eq!(
            pre[2]["hooks"][0]["args"],
            json!(["--agent-hook", "PreToolUse", "--ask"])
        );
        assert!(pre[2]["hooks"][0].get("async").is_none());
        assert!(
            v["hooks"]["PermissionRequest"][0]["hooks"][0]
                .get("async")
                .is_none()
        );
        // Same copy: fine. Another copy (moved, a test build): stale.
        assert!(!status_in(&dir, Some("C:\\Apps\\glowtune.exe")).stale);
        assert!(status_in(&dir, Some("D:\\Other\\glowtune.exe")).stale);
        // A backup of the old file sits next to it.
        let backups = std::fs::read_dir(&dir)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .contains("glowtune-backup")
            })
            .count();
        assert_eq!(backups, 1);
        // Installing twice doesn't add twice.
        install_in(&dir, "C:\\Apps\\glowtune.exe", true).unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(v["hooks"]["PreToolUse"].as_array().unwrap().len(), 3);
        // Uninstall: back to theirs exactly.
        let st = install_in(&dir, "", false).unwrap();
        assert!(!st.installed);
        let v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(v, theirs);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn odd_settings_are_left_alone() {
        let dir = scratch("odd");
        let path = dir.join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        assert!(install_in(&dir, "x", true).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
        std::fs::write(&path, r#"{"hooks":[]}"#).unwrap();
        assert!(install_in(&dir, "x", true).is_err());
        // No settings yet: made fresh, no backup.
        let dir2 = scratch("fresh");
        assert!(install_in(&dir2, "x", true).unwrap().installed);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }

    #[test]
    fn stamp_is_a_date() {
        let s = stamp();
        assert_eq!(s.len(), 15);
        assert!(s.starts_with("20"));
    }
}
