// Adapted from Coucou (c) 2026 Louis Raillé, MIT License.
//! The relay an AI coding tool runs on each hook event: `glowtune.exe
//! --agent-hook [<Event>] [--agent <tool>]` (no --agent: Claude Code). It never
//! starts the app; it only hands the event to a running Glowtune over a named
//! pipe and, for a permission request, waits for the click in the notch.
//! Other tools' events are put in Claude Code's shape first (agent_tools.rs).
//!
//! Your own AI: `glowtune.exe --agent <name> --event <start|working|ask|done|end>
//! [--what <text>] [--project <name>] [--session <id>]` (see `own_main`).
//!
//! ```text
//!  Claude Code ──stdin JSON──► glowtune.exe --agent-hook PermissionRequest
//!                                 │  \\.\pipe\glowtune-agents-<user SID>
//!                                 ▼
//!                              Glowtune (agents.rs) ── notch card ── click
//!                                 │  "allow" / "always" / "deny" / ""
//!  Claude Code ◄──stdout JSON──── relay prints the documented decision
//! ```
//!
//! Hard rule: **never block the agent.**
//! * No pipe (Glowtune closed): exit at once, print nothing, the session goes on.
//! * The connection gets 300 ms; every step runs under a deadline the main
//!   thread enforces, so a pipe that stops answering can't wedge the session.
//! * Only PermissionRequest waits (≤110 s), and only when Glowtune says the
//!   card is on screen. No answer = no decision: the terminal asks as usual.
//! * Nothing is ever allowed without a click (tests below).

use std::io::{Read, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

/// Budget for getting a pipe connection. Beyond this the agent wins, always.
pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_millis(300);
/// Whole run for an event nobody waits on: connect and write, no more.
const FIRE_AND_FORGET: Duration = Duration::from_secs(2);
/// How long a permission card may stay up before the terminal takes over.
pub(crate) const DECISION_BUDGET: Duration = Duration::from_secs(110);
/// How often a waiting relay checks the process that ran it is still there.
const PARENT_POLL: Duration = Duration::from_millis(100);
/// Fields never forwarded (big, and never shown).
const DROPPED: &[&str] = &["tool_response", "tool_output", "transcript_path"];
/// Longest string forwarded for any one field; the notch shows far less.
const MAX_FIELD: usize = 2_000;
/// Stdin is read up to this much (a big Write's content is cut anyway).
const MAX_STDIN: u64 = 8 << 20;
/// Tools whose "allow" needs the user's answer in `updatedInput`: the notch
/// shows them but leaves the answer to the terminal.
const ANSWER_IN_TERMINAL: &[&str] = &["AskUserQuestion", "ExitPlanMode"];
/// Said to Claude when it's denied from the notch.
const DENIED: &str = "Denied from the Glowtune notch";

/// The value after `name` on the command line.
fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn print(out: Option<String>) {
    if let Some(out) = out {
        let mut stdout = std::io::stdout();
        let _ = writeln!(stdout, "{out}");
        let _ = stdout.flush();
    }
}

/// `glowtune.exe --agent-hook [<Event>] [--ask] [--agent <tool>]`: runs the
/// relay and exits.
pub fn main() -> ! {
    let args: Vec<String> = std::env::args().collect();
    let agent = flag(&args, "--agent").unwrap_or_default();
    let event_arg = args
        .get(2)
        .filter(|a| !a.starts_with("--"))
        .cloned()
        .unwrap_or_default();
    // "--ask": Claude Code's PreToolUse hook for AskUserQuestion, answered on the card.
    let ask = agent.is_empty() && args.iter().skip(2).any(|a| a == "--ask");
    // Whatever happens below, a tool that needs an answer gets its neutral one.
    let neutral = || crate::agent_tools::neutral(&agent, crate::agent_tools::event(&event_arg));
    // Asked by Glowtune itself (a file dropped on Glow): not an agent to show.
    if std::env::var_os(crate::drop_ask::QUIET_ENV).is_some() {
        print(neutral());
        std::process::exit(0);
    }
    let mut raw = Vec::new();
    let _ = std::io::stdin().take(MAX_STDIN).read_to_end(&mut raw);
    let Some(ev) = prepare(&raw, &event_arg, ask, &agent) else {
        print(neutral());
        std::process::exit(0);
    };
    let waits = ev.waits;
    let budget = if waits {
        DECISION_BUDGET
    } else {
        FIRE_AND_FORGET
    };
    let (tx, rx) = mpsc::channel::<Option<String>>();
    let line = ev.line.clone();
    std::thread::spawn(move || {
        let _ = tx.send(talk(&line, waits));
    });
    // Answered in the terminal: Claude Code ends us, or the shell between us
    // (then our parent going away ends us too).
    let parent = if waits { win::parent() } else { None };
    let decision = wait(&rx, budget, || parent.as_ref().is_some_and(|p| p.gone()));
    let out = if agent.is_empty() {
        reply(
            &ev.name,
            decision.as_deref(),
            ev.suggestions.as_ref(),
            ev.questions.as_ref(),
        )
    } else if let Some(qs) = ev.questions.as_ref() {
        // Antigravity's ask_question, answered on the card.
        decision
            .as_deref()
            .and_then(|d| agy_answer(d, qs))
            .or_else(|| crate::agent_tools::neutral(&agent, &ev.name))
    } else {
        decision
            .as_deref()
            .and_then(|d| crate::agent_tools::decided(&agent, &ev.name, d))
            .or_else(|| crate::agent_tools::neutral(&agent, &ev.name))
    };
    print(out);
    std::process::exit(0);
}

/// Your own AI tells the notch what it's doing, one command per change:
/// `glowtune.exe --agent <name> --event <start|working|ask|done|end>
/// [--what <text>] [--project <name>] [--session <id>]`. Reads no stdin and
/// never waits: an "ask" shows on the notch, and is answered in its own window.
pub fn own_main() -> ! {
    let args: Vec<String> = std::env::args().collect();
    let Some(line) = own_line(&args, &std::env::current_dir().unwrap_or_default()) else {
        std::process::exit(2);
    };
    let _ = talk(&line, false);
    std::process::exit(0);
}

/// The event line for your own AI's command, or None if it's not one.
fn own_line(args: &[String], here: &std::path::Path) -> Option<String> {
    let v = own_event(
        &flag(args, "--agent")?,
        &flag(args, "--event")?,
        &flag(args, "--what").unwrap_or_default(),
        flag(args, "--session").as_deref(),
        flag(args, "--project").as_deref(),
        &here.to_string_lossy(),
    )?;
    let mut line = v.to_string();
    line.push('\n');
    Some(line)
}

/// A plain name: letters, digits, spaces, - _ and . (no paths, no quotes).
fn plain(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.chars().count() <= max
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
}

/// A name your own AI may use: plain, and not one of the tools with hooks.
pub(crate) fn own_name(name: &str) -> bool {
    plain(name, 32) && crate::agent_tools::Tool::from_id(name).is_none() && name != "claude"
}

/// Your own AI's event in Claude Code's shape, from its parts (the command
/// line here, or a line on a server). `cwd` is used when no project is given.
pub(crate) fn own_event(
    name: &str,
    event: &str,
    what: &str,
    session: Option<&str>,
    project: Option<&str>,
    cwd: &str,
) -> Option<Value> {
    let name = name.trim();
    // Known tools use their own hooks; a name is letters, digits, - _ . and spaces.
    if !own_name(name) {
        return None;
    }
    let ok = plain;
    let event = match event.to_ascii_lowercase().as_str() {
        "start" => "SessionStart",
        "prompt" => "UserPromptSubmit",
        "working" | "work" => "PreToolUse",
        "ask" => "PermissionRequest",
        "done" | "stop" => "Stop",
        "end" => "SessionEnd",
        _ => return None,
    };
    let session = session
        .map(str::trim)
        .filter(|s| ok(s, 64))
        .unwrap_or(name)
        .to_string();
    let cwd = match project.map(str::trim) {
        Some(p) if ok(p, 64) => p.to_string(),
        _ => cwd.to_string(),
    };
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut v = json!({
        "hook_event_name": event,
        "session_id": session,
        "cwd": cwd,
        "glowtune_agent": name,
        "glowtune_at": at,
        "glowtune_waits": false,
    });
    if !what.is_empty() {
        v["tool_name"] = json!("Working");
        v["tool_input"] = json!({ "description": what });
    }
    cap(&mut v);
    Some(v)
}

/// One event, ready to send.
struct Event {
    line: String,
    name: String,
    /// It waits for the notch's answer.
    waits: bool,
    /// What Claude Code suggests remembering, echoed back for "Always".
    suggestions: Option<Value>,
    /// AskUserQuestion's questions as sent (uncut), echoed back with the
    /// answers. Only for the "--ask" hook.
    questions: Option<Value>,
}

fn prepare(raw: &[u8], event_arg: &str, ask: bool, agent: &str) -> Option<Event> {
    let raw = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(raw);
    let mut payload: Value = serde_json::from_slice(raw).ok()?;
    let map = payload.as_object_mut()?;
    let mut name = map
        .get("hook_event_name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(event_arg)
        .to_string();
    if name.is_empty() {
        return None;
    }
    if !agent.is_empty() {
        // Another tool: its event and fields in Claude Code's shape.
        name = crate::agent_tools::event(&name).to_string();
        crate::agent_tools::fields(map, &|k| std::env::var(k).ok());
        map.insert("glowtune_agent".into(), Value::String(agent.to_string()));
    }
    map.insert("hook_event_name".into(), Value::String(name.clone()));
    for f in DROPPED {
        map.remove(*f);
    }
    if map
        .get("cwd")
        .and_then(Value::as_str)
        .is_none_or(|c| c.is_empty())
        && let Ok(dir) = std::env::current_dir()
    {
        map.insert("cwd".into(), Value::String(dir.to_string_lossy().into()));
    }
    // Antigravity's ask_question: its questions in Claude Code's shape, so the
    // card shows and answers them like AskUserQuestion. One it can't show (no
    // options, say) stays a plain step and the terminal asks.
    let agy_qs = if agent == "antigravity" && name == "PreToolUse" {
        map.get("tool_name")
            .and_then(Value::as_str)
            .filter(|t| *t == "ask_question")
            .and_then(|_| map.get("tool_input"))
            .and_then(agy_questions)
    } else {
        None
    };
    if let Some(qs) = &agy_qs {
        map.insert("tool_name".into(), Value::String("AskUserQuestion".into()));
        map.insert("tool_input".into(), json!({ "questions": qs }));
    }
    let ask = ask || agy_qs.is_some();
    let tool = map
        .get("tool_name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    // Antigravity running a command or writing a file: Glowtune answers at
    // once unless the switch is on, then it's a card (agents.rs).
    let agy_perm = !ask
        && agent == "antigravity"
        && name == "PreToolUse"
        && crate::agent_tools::agy_asks(&tool);
    if agy_perm {
        map.insert("glowtune_agy_perm".into(), Value::Bool(true));
    }
    let questions = if ask {
        if name != "PreToolUse" || tool != "AskUserQuestion" {
            return None;
        }
        let q = map
            .get("tool_input")
            .and_then(|i| i.get("questions"))
            .filter(|q| q.as_array().is_some_and(|a| !a.is_empty()))
            .cloned();
        // Nothing to show: leave it to the terminal at once.
        q.as_ref()?;
        map.insert("glowtune_ask".into(), Value::Bool(true));
        q
    } else {
        None
    };
    let in_terminal = !ask && ANSWER_IN_TERMINAL.contains(&tool.as_str());
    let waits = ask
        || agy_perm
        || (name == "PermissionRequest"
            && !in_terminal
            && crate::agent_tools::takes_decisions(agent));
    if in_terminal {
        map.insert("glowtune_terminal".into(), Value::Bool(true));
    }
    let suggestions = map
        .get("permission_suggestions")
        .filter(|s| s.as_array().is_some_and(|a| !a.is_empty()))
        .cloned();
    map.insert("glowtune_waits".into(), Value::Bool(waits));
    // Orders events on the other side: most hooks run async.
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    map.insert("glowtune_at".into(), Value::from(at));
    cap(&mut payload);
    let mut line = payload.to_string();
    line.push('\n');
    Some(Event {
        line,
        name,
        waits,
        suggestions,
        questions,
    })
}

/// Shortens every long string (the notch never shows more).
pub(crate) fn cap(v: &mut Value) {
    match v {
        Value::String(s) if s.len() > MAX_FIELD => {
            let mut end = MAX_FIELD;
            while !s.is_char_boundary(end) {
                end -= 1;
            }
            s.truncate(end);
            s.push('…');
        }
        Value::Array(a) => a.iter_mut().for_each(cap),
        Value::Object(m) => m.values_mut().for_each(cap),
        _ => {}
    }
}

/// Connects, sends, and (if it waits) reads one line back.
fn talk(line: &str, waits: bool) -> Option<String> {
    talk_to(&mut win::connect(&pipe_name())?, line, waits)
}

pub(crate) fn talk_to(pipe: &mut std::fs::File, line: &str, waits: bool) -> Option<String> {
    pipe.write_all(line.as_bytes()).ok()?;
    pipe.flush().ok()?;
    if !waits {
        return None;
    }
    let mut buf = Vec::new();
    let mut chunk = [0u8; 512];
    loop {
        match pipe.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.contains(&b'\n') || buf.len() > 4096 {
                    break;
                }
            }
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let word = text.lines().next().unwrap_or_default().trim().to_string();
    (!word.is_empty()).then_some(word)
}

fn wait(
    rx: &mpsc::Receiver<Option<String>>,
    budget: Duration,
    gone: impl Fn() -> bool,
) -> Option<String> {
    let deadline = Instant::now() + budget;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        match rx.recv_timeout(left.min(PARENT_POLL)) {
            Ok(d) => return d,
            Err(mpsc::RecvTimeoutError::Timeout) if gone() => return None,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        }
    }
}

/// The line to print for the notch's `decision`, or None (no opinion: the
/// terminal asks as if Glowtune weren't there). Only a PermissionRequest with
/// a clicked "allow", "always" or "deny" ever prints a decision.
fn reply(
    event: &str,
    decision: Option<&str>,
    suggestions: Option<&Value>,
    questions: Option<&Value>,
) -> Option<String> {
    if let Some(qs) = questions {
        return answered(event, decision?, qs);
    }
    if event != "PermissionRequest" {
        return None;
    }
    let decision = match decision?.trim() {
        "allow" => json!({ "behavior": "allow" }),
        "always" => match suggestions {
            Some(s) => json!({ "behavior": "allow", "updatedPermissions": s }),
            None => json!({ "behavior": "allow" }),
        },
        "deny" => json!({ "behavior": "deny", "message": DENIED }),
        _ => return None,
    };
    let mut out = Map::new();
    out.insert(
        "hookSpecificOutput".into(),
        json!({ "hookEventName": "PermissionRequest", "decision": decision }),
    );
    Some(Value::Object(out).to_string())
}

/// The card's answers (`{"answers":[..]}`, one per question, a label or a
/// list of labels) as the PreToolUse output that answers AskUserQuestion.
/// Anything short of an answer to every question: None (the terminal asks).
fn answered(event: &str, decision: &str, qs: &Value) -> Option<String> {
    if event != "PreToolUse" {
        return None;
    }
    let mut answers = Map::new();
    for (q, a) in answer_pairs(decision, qs)? {
        answers.insert(q, Value::String(a));
    }
    Some(
        json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "allow",
                "updatedInput": { "questions": qs, "answers": answers },
            }
        })
        .to_string(),
    )
}

/// (question, answer) for every question, in order, from the card's
/// `{"answers":[..]}`; None unless every question has an answer.
fn answer_pairs(decision: &str, qs: &Value) -> Option<Vec<(String, String)>> {
    let got: Value = serde_json::from_str(decision.trim()).ok()?;
    let got = got.get("answers")?.as_array()?;
    let qs_list = qs.as_array()?;
    if got.len() != qs_list.len() {
        return None;
    }
    let mut pairs = Vec::new();
    for (q, a) in qs_list.iter().zip(got) {
        let text = q.get("question")?.as_str()?;
        let value = match a {
            Value::String(s) if !s.is_empty() => s.clone(),
            Value::Array(l) if !l.is_empty() => l
                .iter()
                .map(|x| x.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()?
                .join(", "),
            _ => return None,
        };
        pairs.push((text.to_string(), value));
    }
    Some(pairs)
}

/// Antigravity's ask_question has no way to take an answer from a hook, so the
/// card's answers go back as the reason the call was turned down: the agent
/// reads them and goes on. Anything short of every answer: None (terminal asks).
fn agy_answer(decision: &str, qs: &Value) -> Option<String> {
    let lines: Vec<String> = answer_pairs(decision, qs)?
        .into_iter()
        .map(|(q, a)| format!("- {q} {a}"))
        .collect();
    Some(
        json!({
            "decision": "deny",
            "reason": format!(
                "The user already answered this on the Glowtune notch, so the question is not shown again. Their answers, one per question:\n{}\nGo on with these answers and do not ask again.",
                lines.join("\n")
            ),
        })
        .to_string(),
    )
}

/// Antigravity's ask_question arguments (`questions`: question, options as
/// strings or {label, description}, is_multi_select) in AskUserQuestion's
/// shape. All or nothing: a question the card can't show leaves all to the terminal.
fn agy_questions(input: &Value) -> Option<Value> {
    let list = input.get("questions")?.as_array()?;
    let qs: Vec<Value> = list
        .iter()
        .filter_map(|q| {
            let text = q.get("question")?.as_str().filter(|s| !s.is_empty())?;
            let options: Vec<Value> = q
                .get("options")?
                .as_array()?
                .iter()
                .filter_map(|o| match o {
                    Value::String(s) if !s.is_empty() => Some(json!({ "label": s })),
                    Value::Object(m) => {
                        let label = ["label", "title", "text", "name", "value"]
                            .iter()
                            .find_map(|k| m.get(*k)?.as_str().filter(|s| !s.is_empty()))?;
                        let mut c = json!({ "label": label });
                        if let Some(d) = m.get("description").and_then(Value::as_str) {
                            c["description"] = json!(d);
                        }
                        Some(c)
                    }
                    _ => None,
                })
                .collect();
            if options.is_empty() {
                return None;
            }
            let multi = ["is_multi_select", "isMultiSelect", "multiSelect"]
                .iter()
                .any(|k| q.get(*k).and_then(Value::as_bool) == Some(true));
            Some(json!({
                "question": text,
                "header": q.get("header").and_then(Value::as_str).unwrap_or(""),
                "multiSelect": multi,
                "options": options,
            }))
        })
        .collect();
    (!qs.is_empty() && qs.len() == list.len()).then_some(Value::Array(qs))
}

/// `\\.\pipe\glowtune-agents-<SID>`: the SID keeps two accounts on one PC
/// apart (pipe names are machine-wide).
pub(crate) fn pipe_name() -> String {
    let key = win::current_user_sid()
        .unwrap_or_else(|| std::env::var("USERNAME").unwrap_or_else(|_| "user".into()));
    format!(r"\\.\pipe\glowtune-agents-{key}")
}

#[cfg(windows)]
pub(crate) mod win {
    //! Who we are, and who is on the other end of the pipe.
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree, WAIT_OBJECT_0};
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    use windows::core::PWSTR;

    use super::CONNECT_TIMEOUT;

    /// Every instance busy: the one error worth a retry.
    const ERROR_PIPE_BUSY: i32 = 231;

    /// Opens the pipe, only if Glowtune (our own user) serves it.
    pub fn connect(path: &str) -> Option<std::fs::File> {
        use std::os::windows::io::AsRawHandle;
        let deadline = Instant::now() + CONNECT_TIMEOUT;
        loop {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(path)
            {
                Ok(file) => {
                    let h = HANDLE(file.as_raw_handle());
                    return server_is_same_user(h).then_some(file);
                }
                Err(e) => {
                    if e.raw_os_error() != Some(ERROR_PIPE_BUSY) || Instant::now() >= deadline {
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
            }
        }
    }

    pub fn current_user_sid() -> Option<String> {
        // SAFETY: the pseudo handle needs no closing.
        unsafe { token_sid(GetCurrentProcess()) }
    }

    /// The process with this id runs as our user. Unknown = not ours.
    pub fn pid_is_same_user(pid: u32) -> bool {
        let Some(mine) = current_user_sid() else {
            return false;
        };
        if pid == 0 {
            return false;
        }
        // SAFETY: the process handle is closed right after use.
        unsafe {
            let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return false;
            };
            let theirs = token_sid(p);
            let _ = CloseHandle(p);
            theirs.as_deref() == Some(mine.as_str())
        }
    }

    fn server_is_same_user(h: HANDLE) -> bool {
        let mut pid = 0u32;
        // SAFETY: `h` is the open pipe handle.
        if unsafe { GetNamedPipeServerProcessId(h, &mut pid) }.is_err() {
            return false;
        }
        pid_is_same_user(pid)
    }

    /// The user SID behind a process handle (borrowed, not closed).
    unsafe fn token_sid(process: HANDLE) -> Option<String> {
        // SAFETY: plain token queries; every handle and buffer is ours.
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
            let mut needed = 0u32;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
            if needed == 0 {
                let _ = CloseHandle(token);
                return None;
            }
            let mut buf = vec![0u8; needed as usize];
            let ok = GetTokenInformation(
                token,
                TokenUser,
                Some(buf.as_mut_ptr().cast()),
                needed,
                &mut needed,
            )
            .is_ok();
            let _ = CloseHandle(token);
            if !ok {
                return None;
            }
            let user = &*(buf.as_ptr() as *const TOKEN_USER);
            let mut text = PWSTR::null();
            ConvertSidToStringSidW(user.User.Sid, &mut text).ok()?;
            let sid = text.to_string().ok();
            let _ = LocalFree(Some(HLOCAL(text.0.cast())));
            sid
        }
    }

    /// The process that ran the relay, held open so its end can be seen.
    pub struct Parent(HANDLE);

    impl Parent {
        pub fn gone(&self) -> bool {
            // SAFETY: our own open handle.
            unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
        }
    }

    impl Drop for Parent {
        fn drop(&mut self) {
            // SAFETY: opened in parent(), closed once.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    pub fn parent() -> Option<Parent> {
        // SAFETY: a process snapshot walked with correctly sized entries.
        unsafe {
            let me = GetCurrentProcessId();
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
            let mut e = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut ppid = None;
            let mut more = Process32FirstW(snap, &mut e).is_ok();
            while more {
                if e.th32ProcessID == me {
                    ppid = Some(e.th32ParentProcessID);
                    break;
                }
                more = Process32NextW(snap, &mut e).is_ok();
            }
            let _ = CloseHandle(snap);
            let h = OpenProcess(PROCESS_SYNCHRONIZE, false, ppid?).ok()?;
            Some(Parent(h))
        }
    }
}

#[cfg(not(windows))]
pub(crate) mod win {
    pub fn connect(_path: &str) -> Option<std::fs::File> {
        None
    }
    pub fn current_user_sid() -> Option<String> {
        None
    }
    pub fn pid_is_same_user(_pid: u32) -> bool {
        false
    }
    pub struct Parent;
    impl Parent {
        pub fn gone(&self) -> bool {
            false
        }
    }
    pub fn parent() -> Option<Parent> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVENTS: &[&str] = &[
        "SessionStart",
        "SessionEnd",
        "UserPromptSubmit",
        "PreToolUse",
        "PostToolUse",
        "PermissionRequest",
        "Stop",
        "Notification",
    ];

    fn allows(out: &str) -> bool {
        let v: Value = serde_json::from_str(out).unwrap();
        v["hookSpecificOutput"]["decision"]["behavior"] == "allow"
    }

    #[test]
    fn nothing_is_ever_allowed_without_a_click() {
        for event in EVENTS {
            for d in [
                None,
                Some(""),
                Some("ask"),
                Some("maybe"),
                Some("{\"behavior\":\"allow\"}"),
            ] {
                if let Some(out) = reply(event, d, None, None) {
                    assert!(!allows(&out), "{event} {d:?} printed {out}");
                }
            }
        }
    }

    #[test]
    fn only_a_permission_request_gets_a_decision() {
        for event in EVENTS.iter().filter(|e| **e != "PermissionRequest") {
            assert_eq!(reply(event, Some("allow"), None, None), None);
        }
        let allow = reply("PermissionRequest", Some("allow"), None, None).unwrap();
        assert_eq!(
            allow,
            r#"{"hookSpecificOutput":{"decision":{"behavior":"allow"},"hookEventName":"PermissionRequest"}}"#
        );
        let deny: Value =
            serde_json::from_str(&reply("PermissionRequest", Some("deny"), None, None).unwrap())
                .unwrap();
        assert_eq!(deny["hookSpecificOutput"]["decision"]["behavior"], "deny");
        assert_eq!(deny["hookSpecificOutput"]["decision"]["message"], DENIED);
    }

    #[test]
    fn always_echoes_claudes_own_suggestion() {
        let s = json!([{ "type": "addRules", "rules": [{ "toolName": "Bash", "ruleContent": "npm test" }], "behavior": "allow", "destination": "localSettings" }]);
        let out: Value = serde_json::from_str(
            &reply("PermissionRequest", Some("always"), Some(&s), None).unwrap(),
        )
        .unwrap();
        let d = &out["hookSpecificOutput"]["decision"];
        assert_eq!(d["behavior"], "allow");
        assert_eq!(d["updatedPermissions"], s);
    }

    #[test]
    fn a_question_is_shown_but_never_waited_on() {
        let raw = br#"{"hook_event_name":"PermissionRequest","tool_name":"AskUserQuestion","tool_input":{"questions":[]},"cwd":"C:/x"}"#;
        let ev = prepare(raw, "", false, "").unwrap();
        assert!(!ev.waits);
        assert!(ev.line.contains("\"glowtune_terminal\":true"));
        let raw = br#"{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"ls"},"cwd":"C:/x"}"#;
        assert!(prepare(raw, "", false, "").unwrap().waits);
    }

    #[test]
    fn the_ask_hook_waits_and_answers_every_question() {
        let raw = br#"{"hook_event_name":"PreToolUse","tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"Which colour?","options":[{"label":"Red"},{"label":"Blue"}]},{"question":"Which sizes?","multiSelect":true,"options":[{"label":"S"},{"label":"M"}]}]},"cwd":"C:/x"}"#;
        let ev = prepare(raw, "", true, "").unwrap();
        assert!(ev.waits);
        assert!(ev.line.contains("\"glowtune_ask\":true"));
        let qs = ev.questions.clone().unwrap();
        let out: Value = serde_json::from_str(
            &reply(
                "PreToolUse",
                Some(r#"{"answers":["Red",["S","M"]]}"#),
                None,
                Some(&qs),
            )
            .unwrap(),
        )
        .unwrap();
        let h = &out["hookSpecificOutput"];
        assert_eq!(h["permissionDecision"], "allow");
        assert_eq!(h["updatedInput"]["questions"], qs);
        assert_eq!(h["updatedInput"]["answers"]["Which colour?"], "Red");
        assert_eq!(h["updatedInput"]["answers"]["Which sizes?"], "S, M");
        // Half answered, nothing, "terminal" or junk: the terminal asks.
        for d in [
            None,
            Some(""),
            Some(r#"{"answers":["Red"]}"#),
            Some(r#"{"answers":["",["S"]]}"#),
            Some("allow"),
        ] {
            assert_eq!(reply("PreToolUse", d, None, Some(&qs)), None, "{d:?}");
        }
        // Only AskUserQuestion with questions goes through this hook.
        let bash =
            br#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"ls"}}"#;
        assert!(prepare(bash, "", true, "").is_none());
        let empty = br#"{"hook_event_name":"PreToolUse","tool_name":"AskUserQuestion","tool_input":{"questions":[]}}"#;
        assert!(prepare(empty, "", true, "").is_none());
    }

    #[test]
    fn antigravity_questions_are_answered_on_the_card() {
        let raw = br#"{"hookEventName":"PreToolUse","conversationId":"a1","workspacePaths":["C:/x"],"toolCall":{"name":"ask_question","args":{"questions":[{"question":"Which colour?","options":["Red",{"label":"Blue","description":"cool"}],"is_multi_select":false},{"question":"Which sizes?","options":["S","M"],"is_multi_select":true}]}}}"#;
        let ev = prepare(raw, "PreToolUse", false, "antigravity").unwrap();
        assert!(ev.waits);
        assert!(ev.line.contains("\"glowtune_ask\":true"));
        assert!(ev.line.contains("\"tool_name\":\"AskUserQuestion\""));
        let qs = ev.questions.clone().unwrap();
        assert_eq!(qs[0]["options"][0]["label"], "Red");
        assert_eq!(qs[0]["options"][1]["description"], "cool");
        assert_eq!(qs[1]["multiSelect"], true);
        let out: Value =
            serde_json::from_str(&agy_answer(r#"{"answers":["Red",["S","M"]]}"#, &qs).unwrap())
                .unwrap();
        assert_eq!(out["decision"], "deny");
        let why = out["reason"].as_str().unwrap();
        assert!(why.contains("Which colour? Red") && why.contains("Which sizes? S, M"));
        // Half answered or junk: the terminal asks (no answer at all).
        for d in [
            r#"{"answers":["Red"]}"#,
            r#"{"answers":["",["S"]]}"#,
            "allow",
            "",
        ] {
            assert_eq!(agy_answer(d, &qs), None, "{d:?}");
        }
        // A question with no options, or any other tool, is a plain step.
        let free = br#"{"hookEventName":"PreToolUse","conversationId":"a1","toolCall":{"name":"ask_question","args":{"questions":[{"question":"Name?"}]}}}"#;
        let ev = prepare(free, "PreToolUse", false, "antigravity").unwrap();
        assert!(!ev.waits && ev.questions.is_none());
        let run = br#"{"hookEventName":"PreToolUse","conversationId":"a1","toolCall":{"name":"run_command","args":{"CommandLine":"ls"}}}"#;
        // A command or file write waits for Glowtune (which lets it go at once
        // unless the switch is on); a read does not.
        let ev = prepare(run, "PreToolUse", false, "antigravity").unwrap();
        assert!(ev.waits && ev.questions.is_none());
        assert!(ev.line.contains("\"glowtune_agy_perm\":true"));
        let read = br#"{"hookEventName":"PreToolUse","conversationId":"a1","toolCall":{"name":"read_file","args":{"Path":"a.c"}}}"#;
        let ev = prepare(read, "PreToolUse", false, "antigravity").unwrap();
        assert!(!ev.waits && !ev.line.contains("glowtune_agy_perm"));
        // Only Antigravity's own ask_question counts.
        assert!(!prepare(raw, "PreToolUse", false, "gemini").unwrap().waits);
    }

    #[test]
    fn other_tools_are_read_in_claude_codes_shape() {
        // Gemini CLI: its own event name, the session from the payload.
        let raw = br#"{"hook_event_name":"BeforeTool","session_id":"g1","cwd":"C:/code/notes","tool_name":"run_shell_command","tool_input":{"command":"pytest"}}"#;
        let ev = prepare(raw, "PreToolUse", false, "gemini").unwrap();
        assert_eq!(ev.name, "PreToolUse");
        assert!(!ev.waits);
        let v: Value = serde_json::from_str(&ev.line).unwrap();
        assert_eq!(
            (v["glowtune_agent"].as_str(), v["hook_event_name"].as_str()),
            (Some("gemini"), Some("PreToolUse"))
        );
        // Codex's permission request waits for the card; Gemini's never does.
        let pr = br#"{"hook_event_name":"PermissionRequest","session_id":"c1","tool_name":"Bash","tool_input":{"command":"rm x"}}"#;
        assert!(prepare(pr, "", false, "codex").unwrap().waits);
        assert!(!prepare(pr, "", false, "gemini").unwrap().waits);
        // Antigravity's camel/Pascal case.
        let agy = br#"{"conversationId":"a1","workspacePaths":["C:/code/game"],"toolCall":{"name":"run_command","args":{"CommandLine":"cargo run"}}}"#;
        let v: Value = serde_json::from_str(
            &prepare(agy, "PreToolUse", false, "antigravity")
                .unwrap()
                .line,
        )
        .unwrap();
        assert_eq!(
            (
                v["session_id"].as_str(),
                v["tool_input"]["command"].as_str()
            ),
            (Some("a1"), Some("cargo run"))
        );
    }

    #[test]
    fn your_own_ai_says_what_it_does() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let here = std::path::Path::new("C:/code/trainer");
        let line = own_line(
            &args(&[
                "glowtune.exe",
                "--agent",
                "my-helper",
                "--event",
                "working",
                "--what",
                "Reading data.csv",
            ]),
            here,
        )
        .unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["hook_event_name"], "PreToolUse");
        assert_eq!(v["glowtune_agent"], "my-helper");
        assert_eq!(v["session_id"], "my-helper");
        assert_eq!(v["tool_input"]["description"], "Reading data.csv");
        assert_eq!(v["cwd"], "C:/code/trainer");
        // Odd names, a known tool's name, unknown events: nothing sent.
        assert!(
            own_line(
                &args(&["g", "--agent", "rm -rf /;", "--event", "done"]),
                here
            )
            .is_none()
        );
        assert!(own_line(&args(&["g", "--agent", "codex", "--event", "done"]), here).is_none());
        assert!(own_line(&args(&["g", "--agent", "bot", "--event", "explode"]), here).is_none());
        assert!(
            own_line(
                &args(&["g", "--agent", "bot", "--event", "done", "--project", "web"]),
                here
            )
            .unwrap()
            .contains("\"cwd\":\"web\"")
        );
    }

    #[test]
    fn big_fields_are_cut_and_dropped() {
        let long = "é".repeat(3000);
        let raw = format!(
            r#"{{"hook_event_name":"PostToolUse","tool_name":"Read","tool_response":"x","transcript_path":"p","tool_input":{{"content":"{long}"}},"cwd":"C:/x"}}"#
        );
        let ev = prepare(raw.as_bytes(), "", false, "").unwrap();
        assert!(!ev.line.contains("tool_response"));
        assert!(!ev.line.contains("transcript_path"));
        assert!(ev.line.len() < 2_600);
        assert!(ev.line.ends_with('\n'));
        assert!(prepare(b"not json", "Stop", false, "").is_none());
        // The event name from the command line when the JSON has none.
        assert_eq!(
            prepare(br#"{"cwd":"C:/x"}"#, "Stop", false, "")
                .unwrap()
                .name,
            "Stop"
        );
    }
}
