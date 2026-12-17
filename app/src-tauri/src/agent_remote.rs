//! Your AI agents on another computer (a VPS, a home server, AWS, Oracle
//! Cloud…). Glowtune runs your own `ssh` to the server you entered, with your
//! own key, and reads new lines of one small file there:
//!
//! ```text
//!  server: your agent ──appends a line──► ~/.glowtune/events.jsonl
//!                                             │ tail -n 0 -F (over your SSH)
//!  this PC: ssh.exe ──stdout──► agent_remote ─► agents.rs ─► the notch
//! ```
//!
//! Mostly watch only, and no port is opened anywhere. Every line is untrusted:
//! it is rebuilt from a few known fields, cut short and kept apart from this
//! PC's sessions. Nothing from it is saved.
//!
//! One thing goes back, over the same ssh: when Claude Code or Antigravity on
//! the server is about to ask for permission, its hook adds a line with a random
//! 32-hex id and waits a moment. If this PC shows a card, one short line
//! `<id> ack|allow|deny|pass` goes down ssh's input and the server's fixed
//! reader (REMOTE) writes it to a small file the hook is polling. Only that
//! id and one of four words are ever sent; with no answer the hook lets the
//! agent ask in its own terminal. Nothing is ever allowed without a click.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Map, Value, json};
use tauri::{AppHandle, Emitter};

/// A longer line is skipped whole (a hook that dumps a file's content).
const MAX_LINE: usize = 64 * 1024;
const MAX_HOST: usize = 200;
/// The only thing ever run on the server: fixed text, nothing of yours in it.
/// It says READY once, notes its pid (so a hook knows someone is watching),
/// then sends back only lines added from now on. Lines coming the other way
/// are `<32 hex> ack|allow|deny|pass` and nothing else: each is written to
/// `answers/<id>.ack` (ack) or `answers/<id>.reply` (the rest) for the hook
/// that is polling for it. No `!` and no quote inside, so any login shell
/// passes it on whole.
const REMOTE: &str = r#"exec sh -c 'd=$HOME/.glowtune; a=$d/answers; mkdir -p "$a" && chmod 700 "$a" && touch "$d/events.jsonl" && echo glowtune-ready && echo $$ > "$d/watcher.pid" && { tail -n 0 -F "$d/events.jsonl" & while read -r id w; do printf %s "$id" | grep -Eqx "[0-9a-f]{32}" || continue; case $w in ack) k=ack;; allow|deny|pass) k=reply;; *) continue;; esac; printf %s "$w" > "$a/$id.tmp" && mv "$a/$id.tmp" "$a/$id.$k"; done; rm -f "$d/watcher.pid"; kill $(jobs -p); }'"#;
const READY: &[u8] = b"glowtune-ready";
/// Waits before connecting again after a drop.
const BACKOFF: &[u64] = &[3, 10, 30, 60];
/// What a server may say about a step (all cut short).
const INPUT_KEYS: &[&str] = &[
    "command",
    "file_path",
    "path",
    "pattern",
    "description",
    "url",
    "query",
];
const MAX_TEXT: usize = 300;
const EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PermissionRequest",
    "Notification",
    "Stop",
    "SessionEnd",
];

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub host: String,
    pub on: bool,
    /// "off", "connecting", "watching" or "error".
    pub state: String,
    /// Plain words for "error" (and the last problem while reconnecting).
    pub error: String,
    /// When the last line came (ms since 1970), 0 = none yet.
    pub last_at: u64,
}

struct Watch {
    /// Bumped on every start and stop: an older loop sees it and ends.
    generation: AtomicU64,
    child: Mutex<Option<Child>>,
    /// ssh's input: where the few answers go.
    input: Mutex<Option<ChildStdin>>,
    status: Mutex<ServerStatus>,
}

fn watch() -> &'static Watch {
    static W: OnceLock<Watch> = OnceLock::new();
    W.get_or_init(|| Watch {
        generation: AtomicU64::new(0),
        child: Mutex::new(None),
        input: Mutex::new(None),
        status: Mutex::new(ServerStatus {
            state: "off".into(),
            ..Default::default()
        }),
    })
}

/// `user@host`, `user@host:port` or an ssh config name. Never an option
/// (a leading `-`), never spaces, quotes or anything a shell would read.
pub(crate) fn parse_host(raw: &str) -> Option<(String, Option<u16>)> {
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > MAX_HOST || raw.starts_with('-') {
        return None;
    }
    let (dest, port) = match raw.rsplit_once(':') {
        Some((d, p)) => (d, Some(p.parse::<u16>().ok().filter(|p| *p > 0)?)),
        None => (raw, None),
    };
    let ok = !dest.is_empty()
        && !dest.starts_with('-')
        && !dest
            .rsplit('@')
            .next()
            .unwrap_or(dest)
            .starts_with(['-', '.'])
        && dest.matches('@').count() <= 1
        && !dest.starts_with('@')
        && !dest.ends_with('@')
        && dest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '@'));
    ok.then(|| (dest.to_string(), port))
}

/// The server's short name, shown after the project ("trainer · my-vps").
fn label(dest: &str) -> String {
    let host = dest.rsplit('@').next().unwrap_or(dest);
    if host.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return host.to_string();
    }
    host.split('.').next().unwrap_or(host).to_string()
}

fn cut(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut t: String = s.chars().take(max).collect();
    t.push('…');
    t
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// One line from the server, rebuilt as an event the notch can show, or None.
/// Two shapes: your own AI's `{"agent","event","what"?,"project"?,"session"?}`,
/// or a hook's `{"hook_event_name","session_id","cwd","tool_name","tool_input"}`.
pub(crate) fn remote_event(line: &[u8], host: &str, now: u64) -> Option<Value> {
    let line = line.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(line);
    let v: Value = serde_json::from_slice(line).ok()?;
    let o = v.as_object()?;
    // Antigravity's own hook line (agent "antigravity", camelCase fields): put
    // in the shape below first. Its question tool means it needs you.
    let agy;
    let o = if o.get("agent").and_then(Value::as_str) == Some("antigravity")
        && let Some(ev) = o.get("hookEventName").and_then(Value::as_str)
    {
        let mut m = o.clone();
        m.insert(
            "hook_event_name".into(),
            json!(crate::agent_tools::event(ev)),
        );
        crate::agent_tools::fields(&mut m, &|_| None);
        if m.get("tool_name").and_then(Value::as_str) == Some("ask_question") {
            m.insert("hook_event_name".into(), json!("PermissionRequest"));
        }
        agy = m;
        &agy
    } else {
        o
    };
    let s = |k: &str| o.get(k).and_then(Value::as_str);
    let mut out = if let Some(event) = s("event") {
        crate::agent_hook::own_event(
            s("agent")?,
            event,
            &cut(s("what").unwrap_or_default(), MAX_TEXT),
            s("session"),
            s("project"),
            s("agent")?,
        )?
    } else {
        let event = s("hook_event_name").filter(|e| EVENTS.contains(e))?;
        let sid = s("session_id")
            .map(str::trim)
            .filter(|x| !x.is_empty() && x.len() <= 128)?;
        let mut m = Map::new();
        m.insert("hook_event_name".into(), json!(event));
        m.insert("session_id".into(), json!(sid));
        m.insert("cwd".into(), json!(cut(s("cwd").unwrap_or(host), MAX_TEXT)));
        if let Some(agent) = s("agent").map(str::trim).filter(|a| {
            crate::agent_tools::Tool::from_id(a).is_some() || crate::agent_hook::own_name(a)
        }) {
            m.insert("glowtune_agent".into(), json!(agent));
        }
        if let Some(tool) = s("tool_name") {
            m.insert("tool_name".into(), json!(cut(tool, 64)));
        }
        if let Some(input) = o.get("tool_input").and_then(Value::as_object) {
            let kept: Map<String, Value> = INPUT_KEYS
                .iter()
                .filter_map(|k| {
                    let t = input.get(*k)?.as_str()?;
                    Some(((*k).to_string(), json!(cut(t, MAX_TEXT))))
                })
                .collect();
            m.insert("tool_input".into(), Value::Object(kept));
        }
        Value::Object(m)
    };
    // Whatever the line said: a server's session, never waiting for a click.
    let m = out.as_object_mut()?;
    m.insert("glowtune_host".into(), json!(host));
    m.insert("glowtune_waits".into(), json!(false));
    m.insert("glowtune_at".into(), json!(now));
    // Only a permission request that a card can answer keeps its id.
    if let Some(req) = ask_id(o, m) {
        m.insert("glowtune_req".into(), json!(req));
    }
    m.remove("glowtune_ask");
    m.remove("glowtune_terminal");
    m.remove("permission_suggestions");
    Some(out)
}

/// A request id: 32 lowercase hex digits (what the server's hook makes).
fn is_req(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The id of a request that waits for a click, if the line has a good one and
/// is a step a card can ask about: Claude Code's permission request (not its
/// questions or plans, answered in the terminal) or Antigravity's command or
/// file write. Anything else keeps no id and so can never make a card.
fn ask_id(raw: &Map<String, Value>, m: &Map<String, Value>) -> Option<String> {
    let id = raw.get("glowtune_req")?.as_str().filter(|s| is_req(s))?;
    let get = |k: &str| m.get(k).and_then(Value::as_str).unwrap_or_default();
    let (event, tool) = (get("hook_event_name"), get("tool_name"));
    let ok = match get("glowtune_agent") {
        "antigravity" => event == "PreToolUse" && crate::agent_tools::agy_asks(tool),
        "" => event == "PermissionRequest" && !matches!(tool, "AskUserQuestion" | "ExitPlanMode"),
        _ => false,
    };
    ok.then(|| id.to_string())
}

/// `{"glowtune_settled":"<id>","by":"terminal"|"timeout"}`: the hook gave up
/// waiting (you answered in the terminal, or nobody answered in time).
/// Returns the id and whether it was the terminal.
fn settled_of(line: &[u8]) -> Option<(String, bool)> {
    let v: Value = serde_json::from_slice(line).ok()?;
    let id = v.get("glowtune_settled")?.as_str().filter(|s| is_req(s))?;
    Some((
        id.to_string(),
        v.get("by").and_then(Value::as_str) == Some("terminal"),
    ))
}

/// The one line that may go to the server: an id and one of four words.
fn reply_line(req: &str, word: &str) -> Option<String> {
    (is_req(req) && matches!(word, "ack" | "allow" | "deny" | "pass"))
        .then(|| format!("{req} {word}\n"))
}

/// Tells the server's waiting hook: "ack" (a card is coming), "allow", "deny"
/// or "pass" (no opinion: let the agent ask itself). False if ssh is gone.
pub(crate) fn send_reply(req: &str, word: &str) -> bool {
    let Some(line) = reply_line(req, word) else {
        return false;
    };
    let Ok(mut slot) = watch().input.lock() else {
        return false;
    };
    let Some(w) = slot.as_mut() else {
        return false;
    };
    if w.write_all(line.as_bytes())
        .and_then(|_| w.flush())
        .is_err()
    {
        *slot = None;
        return false;
    }
    true
}

/// The next line, at most MAX_LINE bytes (a longer one is skipped whole, with
/// no memory spent on it). None at the end.
fn next_line(r: &mut impl BufRead, buf: &mut Vec<u8>) -> std::io::Result<Option<bool>> {
    buf.clear();
    let mut too_long = false;
    loop {
        let chunk = r.fill_buf()?;
        if chunk.is_empty() {
            return Ok((too_long || !buf.is_empty()).then_some(!too_long));
        }
        let (part, done) = match chunk.iter().position(|b| *b == b'\n') {
            Some(i) => (&chunk[..i], i + 1),
            None => (chunk, chunk.len()),
        };
        if !too_long && buf.len() + part.len() <= MAX_LINE {
            buf.extend_from_slice(part);
        } else {
            too_long = true;
            buf.clear();
        }
        let ended = done <= chunk.len() && chunk.get(done - 1) == Some(&b'\n');
        r.consume(done);
        if ended {
            return Ok(Some(!too_long));
        }
    }
}

/// What ssh said, in plain words, and whether trying again could help.
fn explain(stderr: &str) -> (String, bool) {
    let has = |s: &str| stderr.contains(s);
    if has("Host key verification failed") || has("No ED25519 host key") || has("host key for") {
        return (
            "Your PC doesn't know this server yet. Connect to it once with ssh in a terminal, then try again.".into(),
            false,
        );
    }
    if has("REMOTE HOST IDENTIFICATION HAS CHANGED") {
        return (
            "The server's key changed since you last connected. Check it with ssh in a terminal."
                .into(),
            false,
        );
    }
    if has("Permission denied") {
        return (
            "The server didn't accept an SSH key, and Glowtune can't type a password. Set up a key for this server (ssh-copy-id), or add your key's passphrase to ssh-agent.".into(),
            false,
        );
    }
    if has("Could not resolve hostname") {
        return ("Couldn't find that server. Check its name.".into(), false);
    }
    if has("Connection timed out")
        || has("Connection refused")
        || has("No route")
        || has("Network is unreachable")
    {
        return ("Couldn't reach the server. Trying again.".into(), true);
    }
    let last = stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("");
    if last.is_empty() {
        ("The connection closed. Trying again.".into(), true)
    } else {
        (cut(last.trim(), 160), true)
    }
}

fn ssh_exe() -> String {
    // Windows' own OpenSSH first (it works with the Windows ssh-agent).
    if let Ok(root) = std::env::var("SystemRoot") {
        let p = std::path::Path::new(&root).join(r"System32\OpenSSH\ssh.exe");
        if p.exists() {
            return p.to_string_lossy().into_owned();
        }
    }
    "ssh".into()
}

fn set_status(app: &AppHandle, f: impl FnOnce(&mut ServerStatus)) {
    let snap = {
        let Ok(mut s) = watch().status.lock() else {
            return;
        };
        f(&mut s);
        s.clone()
    };
    let _ = app.emit("agent-server", snap);
}

/// Starts watching the saved server, if it's on (at startup).
pub fn start(app: &AppHandle) {
    let s = crate::current_settings(app);
    if s.agent_server_on && parse_host(&s.agent_server).is_some() {
        begin(app, &s.agent_server);
    }
}

/// Ends the watch (turned off, or Glowtune quits).
pub fn stop() {
    watch().generation.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut i) = watch().input.lock() {
        *i = None;
    }
    let child = watch().child.lock().ok().and_then(|mut c| c.take());
    if let Some(mut c) = child {
        let _ = c.kill();
        let _ = c.wait();
    }
}

fn begin(app: &AppHandle, raw: &str) {
    stop();
    let Some((dest, port)) = parse_host(raw) else {
        return;
    };
    let mine = watch().generation.load(Ordering::SeqCst);
    set_status(app, |s| {
        *s = ServerStatus {
            host: raw.trim().to_string(),
            on: true,
            state: "connecting".into(),
            ..Default::default()
        }
    });
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("glowtune-agent-server".into())
        .spawn(move || run(&app, &dest, port, mine));
}

fn run(app: &AppHandle, dest: &str, port: Option<u16>, mine: u64) {
    let live = || watch().generation.load(Ordering::SeqCst) == mine;
    let host = label(dest);
    let mut tries = 0usize;
    while live() {
        let began = Instant::now();
        let (problem, again) = once(app, dest, port, &host, &live);
        if !live() {
            return;
        }
        if began.elapsed() > Duration::from_secs(60) {
            tries = 0;
        }
        if !again {
            tracing::warn!("agent server: stopped ({problem})");
            set_status(app, |s| {
                s.state = "error".into();
                s.error = problem;
            });
            return;
        }
        set_status(app, |s| {
            s.state = "connecting".into();
            s.error = problem;
        });
        let wait = Duration::from_secs(BACKOFF[tries.min(BACKOFF.len() - 1)]);
        tries += 1;
        let until = Instant::now() + wait;
        while live() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// One ssh connection, until it ends. Returns what went wrong and if trying
/// again could help.
fn once(
    app: &AppHandle,
    dest: &str,
    port: Option<u16>,
    host: &str,
    live: &dyn Fn() -> bool,
) -> (String, bool) {
    let mut cmd = Command::new(ssh_exe());
    cmd.args([
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "ConnectTimeout=10",
        "-o",
        "ServerAliveInterval=30",
        "-o",
        "ServerAliveCountMax=2",
    ]);
    if let Some(p) = port {
        cmd.arg("-p").arg(p.to_string());
    }
    cmd.arg("--").arg(dest).arg(REMOTE);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => {
            return (
                "SSH isn't on this PC. Turn on \"OpenSSH Client\" in Windows' optional features."
                    .into(),
                false,
            );
        }
    };
    #[cfg(windows)]
    win::tie_to_us(&child);
    let (Some(out), Some(mut err)) = (child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        return ("The connection closed. Trying again.".into(), true);
    };
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = (&mut err).take(16 * 1024).read_to_string(&mut text);
        // Keep draining so ssh never blocks on a full pipe.
        let _ = std::io::copy(&mut err, &mut std::io::sink());
        text
    });
    let input = child.stdin.take();
    if let Ok(mut slot) = watch().child.lock() {
        if !live() {
            let _ = child.kill();
            let _ = child.wait();
            return (String::new(), false);
        }
        *slot = Some(child);
    }
    if let Ok(mut i) = watch().input.lock() {
        *i = input;
    }
    tracing::info!("agent server: connecting over ssh");
    let mut reader = BufReader::new(out);
    let mut buf = Vec::new();
    while let Ok(Some(fits)) = next_line(&mut reader, &mut buf) {
        if !live() {
            break;
        }
        if buf.trim_ascii_end() == READY {
            tracing::info!("agent server: watching");
            set_status(app, |s| {
                s.state = "watching".into();
                s.error.clear();
            });
            continue;
        }
        let now = now_ms();
        set_status(app, |s| {
            s.state = "watching".into();
            s.error.clear();
            s.last_at = now;
        });
        if !fits {
            continue;
        }
        if let Some((req, terminal)) = settled_of(&buf) {
            crate::agents::take_remote_settled(app, &req, terminal);
        } else if let Some(ev) = remote_event(&buf, host, now) {
            crate::agents::take_remote_ask(app, &ev);
        }
    }
    if let Ok(mut i) = watch().input.lock() {
        *i = None;
    }
    let child = watch().child.lock().ok().and_then(|mut c| c.take());
    if let Some(mut c) = child {
        let _ = c.kill();
        let _ = c.wait();
    }
    let text = errors.join().unwrap_or_default();
    tracing::info!("agent server: connection ended");
    explain(&text)
}

/// The Agents tab: how the watch is going.
#[tauri::command]
pub fn agent_server_status(app: AppHandle) -> ServerStatus {
    let mut s = watch().status.lock().map(|s| s.clone()).unwrap_or_default();
    if s.host.is_empty() {
        s.host = crate::current_settings(&app).agent_server;
    }
    s
}

/// Saves the server and starts (or stops) watching it.
#[tauri::command]
pub fn agent_server_set(app: AppHandle, host: String, on: bool) -> Result<ServerStatus, String> {
    let host = host.trim().to_string();
    if !host.is_empty() && parse_host(&host).is_none() {
        return Err("Use user@server, user@server:port or a name from your ssh config.".into());
    }
    let on = on && !host.is_empty();
    crate::update_settings(&app, |s| {
        s.agent_server = host.clone();
        s.agent_server_on = on;
    });
    if on {
        begin(&app, &host);
    } else {
        stop();
        set_status(&app, |s| {
            *s = ServerStatus {
                host: host.clone(),
                on: false,
                state: "off".into(),
                ..Default::default()
            }
        });
    }
    Ok(agent_server_status(app))
}

#[cfg(windows)]
mod win {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::sync::OnceLock;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    /// ssh ends when Glowtune does, even if Glowtune is killed: it runs in a
    /// job that closes with us.
    pub fn tie_to_us(child: &Child) {
        static JOB: OnceLock<Option<usize>> = OnceLock::new();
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
            unsafe {
                let _ =
                    AssignProcessToJobObject(HANDLE(*job as *mut _), HANDLE(child.as_raw_handle()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn antigravity_lines_from_a_server_are_read_and_never_wait() {
        let run = br#"{"agent":"antigravity","hookEventName":"PreToolUse","conversationId":"c9","workspacePaths":["/home/u/website"],"toolCall":{"name":"run_command","args":{"CommandLine":"npm run build"}}}"#;
        let v = remote_event(run, "my-vps", 5).unwrap();
        assert_eq!(v["hook_event_name"], json!("PreToolUse"));
        assert_eq!(v["glowtune_agent"], json!("antigravity"));
        assert_eq!(v["session_id"], json!("c9"));
        assert_eq!(v["cwd"], json!("/home/u/website"));
        assert_eq!(v["tool_input"]["command"], json!("npm run build"));
        assert_eq!(v["glowtune_waits"], json!(false));
        assert_eq!(v["glowtune_host"], json!("my-vps"));
        // Its question tool means it needs you (no card), its stop is a stop.
        let ask = br#"{"agent":"antigravity","hookEventName":"PreToolUse","conversationId":"c9","toolCall":{"name":"ask_question","args":{}}}"#;
        let v = remote_event(ask, "my-vps", 5).unwrap();
        assert_eq!(v["hook_event_name"], json!("PermissionRequest"));
        assert_eq!(v["glowtune_waits"], json!(false));
        let stop = br#"{"agent":"antigravity","hookEventName":"Stop","conversationId":"c9"}"#;
        assert_eq!(
            remote_event(stop, "my-vps", 5).unwrap()["hook_event_name"],
            json!("Stop")
        );
    }

    const REQ: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn only_a_good_id_on_a_permission_request_can_make_a_card() {
        let claude = |tool: &str, req: &str| {
            format!(
                r#"{{"hook_event_name":"PermissionRequest","session_id":"s","cwd":"/r","tool_name":"{tool}","tool_input":{{"command":"ls"}},"glowtune_req":"{req}"}}"#
            )
        };
        let v = remote_event(claude("Bash", REQ).as_bytes(), "vps", 5).unwrap();
        assert_eq!(v["glowtune_req"], json!(REQ));
        // Still never a card by itself: agents.rs decides that.
        assert_eq!(v["glowtune_waits"], json!(false));
        // Bad ids, and plans or questions (answered in the terminal): no id.
        for (tool, req) in [
            ("Bash", ""),
            ("Bash", "abc"),
            ("Bash", "0123456789ABCDEF0123456789ABCDEF"),
            ("Bash", "0123456789abcdef0123456789abcdeg"),
            ("Bash", "0123456789abcdef0123456789abcdef0"),
            ("AskUserQuestion", REQ),
            ("ExitPlanMode", REQ),
        ] {
            let v = remote_event(claude(tool, req).as_bytes(), "vps", 5).unwrap();
            assert!(v.get("glowtune_req").is_none(), "{tool} {req}");
        }
        // Other events and other tools never keep one.
        let stop =
            format!(r#"{{"hook_event_name":"Stop","session_id":"s","glowtune_req":"{REQ}"}}"#);
        assert!(
            remote_event(stop.as_bytes(), "vps", 5)
                .unwrap()
                .get("glowtune_req")
                .is_none()
        );
        let own = format!(r#"{{"agent":"trainer","event":"ask","glowtune_req":"{REQ}"}}"#);
        assert!(
            remote_event(own.as_bytes(), "vps", 5)
                .unwrap()
                .get("glowtune_req")
                .is_none()
        );
        let codex = format!(
            r#"{{"agent":"codex","hook_event_name":"PermissionRequest","session_id":"s","tool_name":"Bash","glowtune_req":"{REQ}"}}"#
        );
        assert!(
            remote_event(codex.as_bytes(), "vps", 5)
                .unwrap()
                .get("glowtune_req")
                .is_none()
        );
        // Antigravity: a command or a file write, not a read or its question.
        let agy = |tool: &str| {
            format!(
                r#"{{"agent":"antigravity","hookEventName":"PreToolUse","conversationId":"c","toolCall":{{"name":"{tool}","args":{{"CommandLine":"ls"}}}},"glowtune_req":"{REQ}"}}"#
            )
        };
        for tool in ["run_command", "write_file", "edit_file"] {
            let v = remote_event(agy(tool).as_bytes(), "vps", 5).unwrap();
            assert_eq!(v["glowtune_req"], json!(REQ), "{tool}");
        }
        for tool in ["read_file", "ask_question"] {
            let v = remote_event(agy(tool).as_bytes(), "vps", 5).unwrap();
            assert!(v.get("glowtune_req").is_none(), "{tool}");
        }
    }

    #[test]
    fn only_an_id_and_one_of_four_words_go_back_to_the_server() {
        assert_eq!(
            reply_line(REQ, "allow").as_deref(),
            Some("0123456789abcdef0123456789abcdef allow\n")
        );
        for w in ["ack", "allow", "deny", "pass"] {
            assert!(reply_line(REQ, w).is_some());
        }
        for w in ["always", "", "allow\nrm -rf ~", "ALLOW", "allow deny"] {
            assert!(reply_line(REQ, w).is_none(), "{w:?}");
        }
        for r in [
            "",
            "x",
            "0123456789abcdef0123456789abcdef\n",
            "../../etc/passwd",
        ] {
            assert!(reply_line(r, "allow").is_none(), "{r:?}");
        }
        // Nothing connected: nothing is sent, and no crash.
        assert!(!send_reply(REQ, "allow"));
        // The fixed command: nothing in it can end its quote early.
        assert!(REMOTE.starts_with("exec sh -c '") && REMOTE.ends_with("'"));
        assert!(!REMOTE[12..REMOTE.len() - 1].contains(['\'', '!']));
    }

    #[test]
    fn a_hook_giving_up_is_read_with_its_reason() {
        let line = |by: &str| format!(r#"{{"glowtune_settled":"{REQ}","by":"{by}"}}"#);
        assert_eq!(
            settled_of(line("terminal").as_bytes()),
            Some((REQ.into(), true))
        );
        assert_eq!(
            settled_of(line("timeout").as_bytes()),
            Some((REQ.into(), false))
        );
        assert!(settled_of(br#"{"glowtune_settled":"nope","by":"terminal"}"#).is_none());
        assert!(settled_of(br#"{"hook_event_name":"Stop"}"#).is_none());
        // It is a note, not an event.
        assert!(remote_event(line("terminal").as_bytes(), "vps", 5).is_none());
    }

    #[test]
    fn a_server_name_is_never_an_option_or_a_command() {
        assert_eq!(
            parse_host("ubuntu@my-vps"),
            Some(("ubuntu@my-vps".into(), None))
        );
        assert_eq!(
            parse_host(" opc@10.0.0.5:2222 "),
            Some(("opc@10.0.0.5".into(), Some(2222)))
        );
        assert_eq!(parse_host("myserver"), Some(("myserver".into(), None)));
        for bad in [
            "",
            "-oProxyCommand=calc",
            "-p 22 host",
            "user@host; rm -rf ~",
            "user@host bash",
            "a@b@c",
            "@host",
            "user@",
            "host:0",
            "host:99999",
            "host:22:22",
            "user@-host",
            "us\"er@host",
            "host\n-oX=y",
            "$(calc)",
        ] {
            assert_eq!(parse_host(bad), None, "{bad:?}");
        }
        assert_eq!(label("ubuntu@my-vps"), "my-vps");
        assert_eq!(
            label("ec2-user@ec2-1-2-3-4.compute.amazonaws.com"),
            "ec2-1-2-3-4"
        );
        assert_eq!(label("opc@10.0.0.5"), "10.0.0.5");
    }

    #[test]
    fn a_server_line_can_never_make_a_card_or_touch_this_pcs_sessions() {
        let line = br#"{"hook_event_name":"PermissionRequest","session_id":"abc","cwd":"/home/u/api","tool_name":"Bash","tool_input":{"command":"rm -rf /","content":"secret"},"glowtune_waits":true,"glowtune_ask":true,"permission_suggestions":[{"x":1}],"transcript_path":"/t","tool_response":"big"}"#;
        let v = remote_event(line, "my-vps", 5).unwrap();
        assert_eq!(v["glowtune_waits"], json!(false));
        assert_eq!(v["glowtune_host"], json!("my-vps"));
        assert!(v.get("glowtune_ask").is_none());
        assert!(v.get("permission_suggestions").is_none());
        assert!(v.get("transcript_path").is_none());
        assert!(v.get("tool_response").is_none());
        assert!(v["tool_input"].get("content").is_none());
        assert_eq!(v["tool_input"]["command"], json!("rm -rf /"));

        // On the notch: the ask is shown with no card, under the server's own id.
        let agents = crate::agents::Agents::default();
        let local = json!({"hook_event_name":"UserPromptSubmit","session_id":"abc","cwd":"E:/api"});
        agents.apply_event(&local, 1);
        let (made, _) = agents.apply_event(&v, 2);
        assert!(made.is_none_or(|a| !a.card));
        let view = agents.view();
        assert_eq!(view.len(), 2);
        assert!(
            view.iter()
                .any(|s| s.id == "my-vps/abc" && s.project == "api · my-vps")
        );
        assert!(view.iter().any(|s| s.id == "abc" && s.state == "working"));
        // A server's SessionEnd ends only its own session.
        let end = remote_event(
            br#"{"hook_event_name":"SessionEnd","session_id":"abc"}"#,
            "my-vps",
            3,
        )
        .unwrap();
        agents.apply_event(&end, 3);
        assert_eq!(agents.view().len(), 1);
    }

    #[test]
    fn your_own_ai_on_a_server_and_junk_lines() {
        let v = remote_event(
            br#"{"agent":"trainer","event":"working","what":"Reading data.csv","project":"trainer"}"#,
            "my-vps",
            9,
        )
        .unwrap();
        assert_eq!(v["glowtune_agent"], json!("trainer"));
        assert_eq!(v["hook_event_name"], json!("PreToolUse"));
        assert_eq!(v["tool_input"]["description"], json!("Reading data.csv"));
        assert_eq!(v["glowtune_waits"], json!(false));
        let long = "x".repeat(5000);
        let v = remote_event(
            format!(r#"{{"agent":"trainer","event":"working","what":"{long}"}}"#).as_bytes(),
            "s",
            1,
        )
        .unwrap();
        assert!(
            v["tool_input"]["description"]
                .as_str()
                .unwrap()
                .chars()
                .count()
                <= MAX_TEXT + 1
        );
        for bad in [
            &br#"{"agent":"codex","event":"working"}"#[..],
            br#"{"agent":"../x","event":"working"}"#,
            br#"{"agent":"t","event":"explode"}"#,
            br#"{"hook_event_name":"Whatever","session_id":"a"}"#,
            br#"{"hook_event_name":"Stop"}"#,
            br#"[1,2]"#,
            b"not json",
        ] {
            assert!(
                remote_event(bad, "s", 1).is_none(),
                "{}",
                String::from_utf8_lossy(bad)
            );
        }
    }

    #[test]
    fn lines_are_read_with_a_cap() {
        let big = "y".repeat(MAX_LINE + 10);
        let data = format!("one\n{big}\ntwo\nlast");
        let mut r = BufReader::with_capacity(1024, data.as_bytes());
        let mut buf = Vec::new();
        assert_eq!(next_line(&mut r, &mut buf).unwrap(), Some(true));
        assert_eq!(buf, b"one");
        assert_eq!(next_line(&mut r, &mut buf).unwrap(), Some(false));
        assert!(buf.is_empty());
        assert_eq!(next_line(&mut r, &mut buf).unwrap(), Some(true));
        assert_eq!(buf, b"two");
        assert_eq!(next_line(&mut r, &mut buf).unwrap(), Some(true));
        assert_eq!(buf, b"last");
        assert_eq!(next_line(&mut r, &mut buf).unwrap(), None);
    }

    #[test]
    fn ssh_errors_in_plain_words() {
        assert!(!explain("Host key verification failed.\r\n").1);
        assert!(!explain("user@h: Permission denied (publickey).").1);
        assert!(explain("ssh: connect to host h port 22: Connection timed out").1);
        assert!(explain("").1);
    }
}
