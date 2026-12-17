// Adapted from Coucou (c) 2026 Louis Raillé, MIT License.
//! AI coding tools other than Claude Code on the notch: Codex, Gemini CLI,
//! Antigravity, Cursor and Copilot CLI.
//!
//! Three jobs, all small:
//! * **normalize**: each tool names its events and fields its own way; the
//!   relay turns them into Claude Code's shape, so agents.rs reads one format.
//! * **reply**: what each tool expects on stdout. The one rule: nothing that
//!   allows anything is printed without a click (tests below). Some tools need
//!   a neutral answer every time: Gemini, Antigravity and Copilot read `{}`
//!   as "no opinion", and Antigravity reads `{}` on PreToolUse as a *denial*,
//!   so it gets `{"decision":"ask"}` (its own rules and prompt decide).
//! * **install**: our entries in each tool's own config file, only on a
//!   click, after a dated backup, never touching anyone else's entries.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value, json};

/// Every entry of ours runs the relay: `glowtune.exe --agent-hook ...`.
const MARKER: &str = "--agent-hook";
/// Codex shows this while the notch waits for a click.
const CODEX_WAITING: &str = "Waiting for your answer on the Glowtune notch";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Codex,
    Gemini,
    Antigravity,
    Cursor,
    Copilot,
}

impl Tool {
    pub const ALL: &'static [Tool] = &[
        Tool::Codex,
        Tool::Gemini,
        Tool::Antigravity,
        Tool::Cursor,
        Tool::Copilot,
    ];

    /// The `--agent` name, and the session's `agent` on the notch.
    pub fn id(self) -> &'static str {
        match self {
            Tool::Codex => "codex",
            Tool::Gemini => "gemini",
            Tool::Antigravity => "antigravity",
            Tool::Cursor => "cursor",
            Tool::Copilot => "copilot",
        }
    }

    pub fn from_id(id: &str) -> Option<Tool> {
        Self::ALL.iter().copied().find(|t| t.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::Codex => "Codex",
            Tool::Gemini => "Gemini CLI",
            Tool::Antigravity => "Antigravity",
            Tool::Cursor => "Cursor",
            Tool::Copilot => "Copilot CLI",
        }
    }

    /// The config file we add our entries to.
    fn file(self, home: &Path) -> PathBuf {
        match self {
            Tool::Codex => codex_home(home).join("hooks.json"),
            Tool::Gemini => home.join(".gemini").join("settings.json"),
            Tool::Antigravity => home.join(".gemini").join("config").join("hooks.json"),
            Tool::Cursor => home.join(".cursor").join("hooks.json"),
            // A file of our own in Copilot's hooks folder.
            Tool::Copilot => home.join(".copilot").join("hooks").join("glowtune.json"),
        }
    }

    /// The tool seems to be on this PC (its folder or its program).
    fn found(self, home: &Path) -> bool {
        match self {
            Tool::Codex => codex_home(home).exists() || on_path("codex"),
            Tool::Gemini => on_path("gemini"),
            Tool::Antigravity => {
                home.join(".gemini").join("antigravity").exists() || on_path("agy")
            }
            Tool::Cursor => home.join(".cursor").exists(),
            Tool::Copilot => home.join(".copilot").exists() || on_path("copilot"),
        }
    }

    /// Said after connecting.
    fn note(self) -> &'static str {
        match self {
            Tool::Codex => {
                "One more step: Codex only runs new hooks once you trust them. In the Codex app, open Settings → Hooks (or Review hooks in the chat box); in the terminal, type /hooks. Then start a new chat."
            }
            Tool::Gemini => "Start a new Gemini CLI session to pick it up.",
            Tool::Antigravity => "Start a new Antigravity conversation to pick it up.",
            Tool::Cursor => "Restart Cursor to pick it up.",
            Tool::Copilot => "Start a new Copilot CLI session to pick it up.",
        }
    }
}

/// CODEX_HOME if set, else ~/.codex.
/// Tests never look at the real CODEX_HOME.
fn codex_home(home: &Path) -> PathBuf {
    std::env::var_os("CODEX_HOME")
        .filter(|_| !cfg!(test))
        .filter(|d| !d.is_empty())
        .map_or_else(|| home.join(".codex"), PathBuf::from)
}

/// `name` (or name.exe / .cmd) is in a PATH folder.
fn on_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| {
        std::env::split_paths(&p).any(|d| {
            ["", ".exe", ".cmd", ".ps1"]
                .iter()
                .any(|ext| d.join(format!("{name}{ext}")).is_file())
        })
    })
}

// ---------- the relay's command line, per shell ----------

#[derive(Clone, Copy)]
enum Shell {
    /// `cmd /C`, or started directly (Codex, Cursor, Antigravity).
    Cmd,
    /// `powershell -Command` (Gemini CLI, Copilot's `powershell` field).
    Pwsh,
    /// Git Bash / sh (Copilot's `bash` field).
    Sh,
}

fn command(exe: &str, shell: Shell, args: &str) -> String {
    let exe = match shell {
        // A quoted string alone is an expression in PowerShell: `&` runs it.
        Shell::Pwsh => format!("& '{}'", exe.replace('\'', "''")),
        Shell::Sh => format!("\"{}\"", exe.replace('\\', "/")),
        // A plain path goes unquoted, so it works whichever shell runs it.
        Shell::Cmd if is_plain(exe) => exe.to_string(),
        Shell::Cmd => format!("\"{exe}\""),
    };
    format!("{exe} {args}")
}

fn is_plain(path: &str) -> bool {
    path.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '\\' | ':' | '.' | '_' | '-'))
}

// ---------- normalize: every tool's event into Claude Code's shape ----------

/// A tool's own event name as Claude Code's.
pub fn event(name: &str) -> &str {
    match name {
        // Gemini CLI
        "BeforeTool" | "BeforeToolSelection" => "PreToolUse",
        "AfterTool" | "AfterModel" => "PostToolUse",
        "BeforeAgent" => "UserPromptSubmit",
        "AfterAgent" => "Stop",
        // Antigravity
        "PreInvocation" => "UserPromptSubmit",
        "PostInvocation" => "PostToolUse",
        // camelCase (Copilot CLI, Cursor) and snake_case
        "sessionStart" | "session_start" | "startup" => "SessionStart",
        "sessionEnd" | "session_end" | "exit" => "SessionEnd",
        "userPromptSubmitted" | "beforeSubmitPrompt" | "user_prompt_submit" => "UserPromptSubmit",
        "preToolUse" | "pre_tool_use" => "PreToolUse",
        "postToolUse" | "post_tool_use" => "PostToolUse",
        "permissionRequest" => "PermissionRequest",
        "agentStop" | "stop" => "Stop",
        other => other,
    }
}

/// Antigravity's tool arguments are PascalCase.
const ARG_ALIASES: &[(&str, &str)] = &[
    ("CommandLine", "command"),
    ("FilePath", "file_path"),
    ("TargetFile", "file_path"),
    ("AbsolutePath", "file_path"),
    ("Path", "path"),
    ("Url", "url"),
    ("Query", "query"),
    ("Pattern", "pattern"),
];

fn non_empty<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

/// Fills Claude Code's fields (tool_name, tool_input, session_id, cwd) from a
/// tool's own ones. What the payload already says is never overwritten.
pub fn fields(map: &mut Map<String, Value>, env: &dyn Fn(&str) -> Option<String>) {
    let call = map.get("toolCall").and_then(Value::as_object).cloned();
    if !map.contains_key("tool_name")
        && let Some(name) = non_empty(map, "toolName")
            .or_else(|| call.as_ref().and_then(|t| non_empty(t, "name")))
            .or_else(|| non_empty(map, "tool"))
            .map(str::to_string)
    {
        map.insert("tool_name".into(), Value::String(name));
    }
    if !map.contains_key("tool_input") {
        let args = match map.get("toolArgs") {
            Some(Value::Object(o)) => Some(o.clone()),
            Some(Value::String(s)) => serde_json::from_str::<Value>(s)
                .ok()
                .and_then(|v| v.as_object().cloned()),
            _ => None,
        };
        let input = args.or_else(|| {
            let mut flat = call.as_ref()?.get("args")?.as_object()?.clone();
            for (from, to) in ARG_ALIASES {
                if let Some(v) = flat.get(*from).cloned() {
                    flat.entry(*to).or_insert(v);
                }
            }
            Some(flat)
        });
        if let Some(input) = input {
            map.insert("tool_input".into(), Value::Object(input));
        }
    }
    if non_empty(map, "session_id").is_none()
        && let Some(sid) = ["conversationId", "conversation_id", "sessionId"]
            .iter()
            .find_map(|k| non_empty(map, k))
            .map(str::to_string)
            .or_else(|| env("GEMINI_SESSION_ID").filter(|s| !s.is_empty()))
    {
        map.insert("session_id".into(), Value::String(sid));
    }
    if non_empty(map, "cwd").is_none()
        && let Some(cwd) = non_empty(map, "workdir").map(str::to_string).or_else(|| {
            ["workspacePaths", "workspace_roots"].iter().find_map(|k| {
                map.get(*k)?
                    .as_array()?
                    .first()?
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
        })
    {
        map.insert("cwd".into(), Value::String(cwd));
    }
}

// ---------- reply: what each tool reads on stdout ----------

/// Tools whose permission requests the notch can answer (Claude Code is "").
pub fn takes_decisions(agent: &str) -> bool {
    matches!(agent, "" | "claude" | "codex")
}

/// The answer when nobody decided anything: silence, `{}`, or Antigravity's
/// "ask". Never an allow.
pub fn neutral(agent: &str, event: &str) -> Option<String> {
    match agent {
        "antigravity" if event == "PreToolUse" => Some(r#"{"decision":"ask"}"#.into()),
        "copilot" if event == "PermissionRequest" => {
            Some(json!({ "permissionDecision": "ask" }).to_string())
        }
        "gemini" | "antigravity" | "copilot" => Some("{}".into()),
        _ => None,
    }
}

/// Antigravity's tools that change things (run a command, write or edit a
/// file): the ones a card can ask about. Names from its hooks documentation.
pub fn agy_asks(tool: &str) -> bool {
    matches!(tool, "run_command" | "write_file" | "edit_file")
}

/// A clicked decision for Codex's PermissionRequest (Claude Code's own shape;
/// Codex takes no updatedPermissions, so "Always" is a plain allow).
pub fn decided(agent: &str, event: &str, decision: &str) -> Option<String> {
    // Antigravity's PreToolUse: "auto_approve" skips its own prompt only
    // (its own rules still win); "deny" stops the call.
    if agent == "antigravity" && event == "PreToolUse" {
        return match decision.trim() {
            "allow" | "always" => Some(r#"{"decision":"auto_approve"}"#.into()),
            "deny" => Some(
                json!({ "decision": "deny", "reason": "Denied from the Glowtune notch" })
                    .to_string(),
            ),
            _ => None,
        };
    }
    if agent != "codex" || event != "PermissionRequest" {
        return None;
    }
    let d = match decision.trim() {
        "allow" | "always" => json!({ "behavior": "allow" }),
        "deny" => json!({ "behavior": "deny", "message": "Denied from the Glowtune notch" }),
        _ => return None,
    };
    Some(
        json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": d } })
            .to_string(),
    )
}

// ---------- install: our entries in each tool's config ----------

fn unexpected(tool: Tool, what: &str) -> String {
    format!(
        "{}'s settings have an unusual {what}, so we left them alone.",
        tool.name()
    )
}

/// A command line of ours for `agent`.
fn is_our_command(c: Option<&Value>, agent: &str) -> bool {
    c.and_then(Value::as_str)
        .is_some_and(|c| c.contains(MARKER) && c.contains(&format!("--agent {agent}")))
}

fn object_at(
    tool: Tool,
    root: &Map<String, Value>,
    key: &str,
) -> Result<Map<String, Value>, String> {
    match root.get(key) {
        None => Ok(Map::new()),
        Some(Value::Object(m)) => Ok(m.clone()),
        Some(_) => Err(unexpected(tool, &format!("\"{key}\""))),
    }
}

/// Claude-style groups (`{"matcher"?, "hooks": [{"command"}]}`, or a flat
/// `{"command"}`) without ours; a group left empty goes.
fn without_ours_in(groups: &[Value], agent: &str) -> Vec<Value> {
    groups
        .iter()
        .filter_map(|g| {
            if is_our_command(g.get("command"), agent) {
                return None;
            }
            let Some(inner) = g.get("hooks").and_then(Value::as_array) else {
                return Some(g.clone());
            };
            let kept: Vec<Value> = inner
                .iter()
                .filter(|h| !is_our_command(h.get("command"), agent))
                .cloned()
                .collect();
            if kept.len() == inner.len() {
                return Some(g.clone());
            }
            if kept.is_empty() {
                return None;
            }
            let mut g = g.clone();
            g["hooks"] = Value::Array(kept);
            Some(g)
        })
        .collect()
}

fn groups_install(
    tool: Tool,
    root: &Value,
    events: Vec<(String, Value)>,
) -> Result<Map<String, Value>, String> {
    let mut root = root.as_object().cloned().unwrap_or_default();
    let mut hooks = object_at(tool, &root, "hooks")?;
    for (ev, group) in events {
        let list = match hooks.get(&ev) {
            None => Vec::new(),
            Some(Value::Array(l)) => l.clone(),
            Some(_) => return Err(unexpected(tool, &format!("\"hooks.{ev}\""))),
        };
        let mut list = without_ours_in(&list, tool.id());
        list.push(group);
        hooks.insert(ev, Value::Array(list));
    }
    root.insert("hooks".into(), Value::Object(hooks));
    Ok(root)
}

fn groups_uninstall(tool: Tool, root: &Value) -> Result<Value, String> {
    let mut root = root.as_object().cloned().unwrap_or_default();
    if !root.contains_key("hooks") {
        return Ok(Value::Object(root));
    }
    let hooks = object_at(tool, &root, "hooks")?;
    let mut out = Map::new();
    for (ev, v) in hooks {
        match v.as_array() {
            Some(l) => {
                let kept = without_ours_in(l, tool.id());
                if !kept.is_empty() {
                    out.insert(ev, Value::Array(kept));
                }
            }
            None => {
                out.insert(ev, v);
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

fn groups_have_ours(root: &Value, agent: &str) -> bool {
    let ours = |g: &Value| {
        is_our_command(g.get("command"), agent)
            || g.get("hooks")
                .and_then(Value::as_array)
                .is_some_and(|i| i.iter().any(|h| is_our_command(h.get("command"), agent)))
    };
    root.get("hooks")
        .and_then(Value::as_object)
        .is_some_and(|h| h.values().filter_map(Value::as_array).flatten().any(ours))
}

/// Codex: Claude-style groups, timeouts in seconds, the event in the payload.
/// Everything but the permission request runs async (Codex doesn't wait).
const CODEX_EVENTS: &[(&str, u64)] = &[
    ("SessionStart", 10),
    ("UserPromptSubmit", 10),
    ("PreToolUse", 10),
    ("PermissionRequest", 120),
    ("Stop", 10),
    ("SessionEnd", 3),
];

/// Gemini CLI: `*` matcher groups, timeouts in ms; the event goes on the
/// command line too. AfterModel is left out (it fires on every chunk).
const GEMINI_EVENTS: &[(&str, &str)] = &[
    ("SessionStart", "SessionStart"),
    ("SessionEnd", "SessionEnd"),
    ("BeforeAgent", "UserPromptSubmit"),
    ("BeforeTool", "PreToolUse"),
    ("AfterAgent", "Stop"),
];

/// Antigravity: a named group of our own at the top level.
const ANTIGRAVITY_GROUP: &str = "glowtune";

/// Cursor: camelCase events, `{"command"}` entries.
const CURSOR_EVENTS: &[&str] = &[
    "sessionStart",
    "sessionEnd",
    "beforeSubmitPrompt",
    "preToolUse",
    "stop",
];

/// Copilot CLI: camelCase events; no permissionRequest (Copilot waits on it
/// and must get an answer; the terminal asks as usual).
const COPILOT_EVENTS: &[&str] = &[
    "sessionStart",
    "userPromptSubmitted",
    "preToolUse",
    "agentStop",
    "sessionEnd",
];

/// The tool's config with our entries added (`on`) or removed. `Ok(None)`:
/// the file was ours alone and goes.
fn changed(tool: Tool, root: &Value, exe: &str, on: bool) -> Result<Option<Value>, String> {
    if !matches!(root, Value::Object(_) | Value::Null) {
        return Err(unexpected(tool, "shape"));
    }
    let id = tool.id();
    match (tool, on) {
        (Tool::Codex, true) => {
            let cmd = command(exe, Shell::Cmd, &format!("{MARKER} --agent {id}"));
            let events = CODEX_EVENTS
                .iter()
                .map(|(ev, t)| {
                    let mut h = json!({ "type": "command", "command": cmd, "timeout": t });
                    match *ev {
                        "PermissionRequest" => h["statusMessage"] = json!(CODEX_WAITING),
                        "SessionEnd" => {}
                        _ => h["async"] = json!(true),
                    }
                    (ev.to_string(), json!({ "hooks": [h] }))
                })
                .collect();
            groups_install(tool, root, events).map(|m| Some(Value::Object(m)))
        }
        (Tool::Gemini, true) => {
            let events = GEMINI_EVENTS
                .iter()
                .map(|(ev, said)| {
                    let cmd = command(exe, Shell::Pwsh, &format!("{MARKER} {said} --agent {id}"));
                    (
                        ev.to_string(),
                        json!({ "matcher": "*", "hooks": [{ "type": "command", "command": cmd, "timeout": 5000 }] }),
                    )
                })
                .collect();
            groups_install(tool, root, events).map(|m| Some(Value::Object(m)))
        }
        (Tool::Antigravity, true) => {
            let mut root = root.as_object().cloned().unwrap_or_default();
            if root
                .get(ANTIGRAVITY_GROUP)
                .is_some_and(|g| !antigravity_is_ours(g))
            {
                return Err(unexpected(tool, "hook group named \"glowtune\""));
            }
            // Seconds. Only ask_question waits (for the card), the rest return at once.
            let h = |ev: &str, t: u64| json!({ "type": "command", "command": command(exe, Shell::Cmd, &format!("{MARKER} {ev} --agent {id}")), "timeout": t });
            root.insert(
                ANTIGRAVITY_GROUP.into(),
                json!({
                    "PreToolUse": [{ "matcher": "*", "hooks": [h("PreToolUse", 120)] }],
                    "PreInvocation": [h("PreInvocation", 10)],
                    "Stop": [h("Stop", 10)],
                }),
            );
            Ok(Some(Value::Object(root)))
        }
        (Tool::Cursor, true) => {
            let cmd = command(exe, Shell::Cmd, &format!("{MARKER} --agent {id}"));
            let events = CURSOR_EVENTS
                .iter()
                .map(|ev| (ev.to_string(), json!({ "command": cmd })))
                .collect();
            let mut m = groups_install(tool, root, events)?;
            m.entry("version").or_insert(json!(1));
            Ok(Some(Value::Object(m)))
        }
        (Tool::Copilot, true) => {
            let mut hooks = Map::new();
            for ev in COPILOT_EVENTS {
                let args = format!("{MARKER} {ev} --agent {id}");
                hooks.insert(
                    ev.to_string(),
                    json!([{ "type": "command", "bash": command(exe, Shell::Sh, &args), "powershell": command(exe, Shell::Pwsh, &args), "timeoutSec": 10 }]),
                );
            }
            Ok(Some(json!({ "version": 1, "hooks": hooks })))
        }
        (Tool::Antigravity, false) => {
            let mut root = root.as_object().cloned().unwrap_or_default();
            if root.get(ANTIGRAVITY_GROUP).is_some_and(antigravity_is_ours) {
                root.remove(ANTIGRAVITY_GROUP);
            }
            Ok(Some(Value::Object(root)))
        }
        // Our own file: it goes.
        (Tool::Copilot, false) => Ok(None),
        (_, false) => groups_uninstall(tool, root).map(Some),
    }
}

fn antigravity_is_ours(g: &Value) -> bool {
    let t = g.to_string();
    t.contains(MARKER) && t.contains("--agent antigravity")
}

fn installed_in(tool: Tool, v: &Value) -> bool {
    match tool {
        Tool::Antigravity => v.get(ANTIGRAVITY_GROUP).is_some_and(antigravity_is_ours),
        Tool::Copilot => v.to_string().contains(MARKER),
        _ => groups_have_ours(v, tool.id()),
    }
}

fn read(tool: Tool, path: &Path) -> Result<Value, String> {
    match std::fs::read(path) {
        Ok(b) if b.iter().all(u8::is_ascii_whitespace) => Ok(Value::Null),
        Ok(b) => {
            let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b);
            serde_json::from_slice(b).map_err(|_| {
                format!(
                    "{}'s settings file isn't plain JSON, so we left it alone.",
                    tool.name()
                )
            })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Value::Null),
        Err(e) => Err(format!("Couldn't read {}'s settings: {e}", tool.name())),
    }
}

/// Writes `v` (or removes the file for None), after a dated copy of what was there.
fn write(path: &Path, v: Option<&Value>, stamp: &str) -> Result<(), String> {
    if path.exists() {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let b = path.with_file_name(format!("{name}.glowtune-backup-{stamp}"));
        std::fs::copy(path, &b).map_err(|e| format!("Couldn't back up {name}: {e}"))?;
    }
    let Some(v) = v else {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    };
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    text.push('\n');
    let tmp = path.with_extension("json.glowtune-tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub id: &'static str,
    pub name: &'static str,
    /// The tool seems to be on this PC.
    pub found: bool,
    pub installed: bool,
    /// Ours point at another copy of Glowtune (or an older setup).
    pub stale: bool,
    /// The notch can answer its permission requests.
    pub approvals: bool,
    pub path: String,
    pub note: &'static str,
}

pub fn status_of(tool: Tool, home: &Path, exe: Option<&str>) -> ToolStatus {
    let path = tool.file(home);
    let current = read(tool, &path).ok();
    let installed = current.as_ref().is_some_and(|v| installed_in(tool, v));
    ToolStatus {
        id: tool.id(),
        name: tool.name(),
        found: tool.found(home) || installed,
        installed,
        stale: installed
            && current.zip(exe).is_some_and(|(v, exe)| {
                changed(tool, &v, exe, true).is_ok_and(|n| n.as_ref() != Some(&v))
            }),
        approvals: takes_decisions(tool.id()),
        path: path.to_string_lossy().into_owned(),
        note: tool.note(),
    }
}

/// Adds (`on`) or removes our entries for `tool` under `home`.
pub fn install_in(
    tool: Tool,
    home: &Path,
    exe: &str,
    on: bool,
    stamp: &str,
) -> Result<ToolStatus, String> {
    let path = tool.file(home);
    let current = read(tool, &path)?;
    let next = changed(tool, &current, exe, on)?;
    let same = match &next {
        Some(n) => *n == current || (n.as_object().is_some_and(Map::is_empty) && current.is_null()),
        None => current.is_null(),
    };
    if !same {
        write(&path, next.as_ref(), stamp)?;
    }
    Ok(status_of(tool, home, on.then_some(exe)))
}

fn home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

/// Each tool: found on this PC, connected, pointing at this copy.
#[tauri::command]
pub fn agent_tools_status() -> Vec<ToolStatus> {
    let Some(home) = home() else {
        return Vec::new();
    };
    let exe = crate::agents::hook_exe();
    Tool::ALL
        .iter()
        .map(|t| status_of(*t, &home, exe.as_deref()))
        .collect()
}

/// Connects (true) or disconnects (false) one tool. Only ever called from a
/// click in Settings.
#[tauri::command]
pub fn agent_tool_install(id: String, on: bool) -> Result<ToolStatus, String> {
    let tool = Tool::from_id(&id).ok_or("Unknown tool")?;
    let home = home().ok_or("Couldn't find your user folder")?;
    let exe = crate::agents::hook_exe().ok_or("Couldn't find Glowtune's own program file")?;
    let r = install_in(tool, &home, &exe, on, &crate::agents::stamp());
    match &r {
        Ok(_) => tracing::info!(
            "agents: {} hooks {}",
            tool.name(),
            if on { "added" } else { "removed" }
        ),
        Err(e) => tracing::warn!("agents: {} hooks not changed: {e}", tool.name()),
    }
    r
}

/// The line your own AI runs to tell the notch what it's doing.
#[tauri::command]
pub fn agent_own_command(name: String) -> String {
    let exe = if crate::update::packaged() {
        // The Store copy's app alias is on PATH.
        "glowtune.exe".to_string()
    } else {
        crate::agents::hook_exe().map_or_else(|| "glowtune.exe".into(), |e| format!("\"{e}\""))
    };
    let name: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
        .take(32)
        .collect();
    let name = name.trim();
    let name = if name.contains(' ') {
        format!("\"{name}\"")
    } else {
        name.to_string()
    };
    format!("{exe} --agent {name} --event working --what \"Reading data.csv\"")
}

/// The most one copy can hold (the server setup commands are about 6,000).
const MAX_COPY: usize = 64 * 1024;

/// Puts text on the clipboard. The notch never takes focus, so the page's own
/// clipboard can't be used from a click there.
#[tauri::command]
pub fn copy_text(text: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
        use windows::Win32::System::DataExchange::{
            CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
        };
        use windows::Win32::System::Memory::{
            GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
        };
        use windows::Win32::System::Ole::CF_UNICODETEXT;
        let wide: Vec<u16> = text
            .chars()
            .take(MAX_COPY)
            .collect::<String>()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        // SAFETY: the clipboard is opened and closed here; the memory block is
        // sized for `wide` and handed to the clipboard (or freed on failure).
        unsafe {
            OpenClipboard(None).map_err(|e| e.to_string())?;
            let done = (|| -> windows::core::Result<()> {
                EmptyClipboard()?;
                let mem: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)?;
                let p = GlobalLock(mem).cast::<u16>();
                if p.is_null() {
                    let _ = GlobalFree(Some(mem));
                    return Err(windows::core::Error::from_thread());
                }
                std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                let _ = GlobalUnlock(mem);
                if let Err(e) = SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(mem.0))) {
                    let _ = GlobalFree(Some(mem));
                    return Err(e);
                }
                Ok(())
            })();
            let _ = CloseClipboard();
            done.map_err(|e| e.to_string())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = text;
        Err("Not on this system".into())
    }
}

/// A local model server and what it has loaded.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LocalAi {
    pub name: &'static str,
    pub running: bool,
    pub models: Vec<String>,
}

/// Ollama and LM Studio on this PC (127.0.0.1 only), asked only while the
/// notch's "your own AI" panel is open.
#[tauri::command]
pub async fn local_ai_status() -> Vec<LocalAi> {
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_millis(700))
        .no_proxy()
        .build()
    else {
        return Vec::new();
    };
    let get = |url: &'static str| {
        let c = client.clone();
        async move {
            let r = c.get(url).send().await.ok()?;
            if !r.status().is_success() {
                return None;
            }
            r.json::<Value>().await.ok()
        }
    };
    let names = |v: &Value, list: &str, key: &str| -> Vec<String> {
        v.get(list)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|m| m.get(key).and_then(Value::as_str))
                    .take(8)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let (ollama, lms) = tokio::join!(
        get("http://127.0.0.1:11434/api/ps"),
        get("http://127.0.0.1:1234/v1/models")
    );
    vec![
        LocalAi {
            name: "Ollama",
            running: ollama.is_some(),
            models: ollama
                .map(|v| names(&v, "models", "name"))
                .unwrap_or_default(),
        },
        LocalAi {
            name: "LM Studio",
            running: lms.is_some(),
            models: lms.map(|v| names(&v, "data", "id")).unwrap_or_default(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("glowtune-tools-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const EXE: &str = r"C:\Program Files\Glowtune\glowtune.exe";

    #[test]
    fn nothing_is_ever_allowed_without_a_click() {
        let agents = [
            "",
            "claude",
            "codex",
            "gemini",
            "antigravity",
            "cursor",
            "copilot",
            "my-tool",
        ];
        let events = [
            "SessionStart",
            "UserPromptSubmit",
            "PreToolUse",
            "PermissionRequest",
            "Stop",
            "SessionEnd",
            "",
        ];
        for a in agents {
            for e in events {
                if let Some(out) = neutral(a, e) {
                    let v: Value = serde_json::from_str(&out).expect("json");
                    assert!(!out.contains("allow"), "{a} {e}: {out}");
                    assert!(
                        v.get("decision").is_none_or(|d| d == "ask"),
                        "{a} {e}: {out}"
                    );
                }
                for not_one in ["", "ask", "maybe", "{\"answers\":[]}"] {
                    assert!(decided(a, e, not_one).is_none(), "{a} {e} {not_one}");
                }
            }
        }
        assert!(
            decided("codex", "PermissionRequest", "allow")
                .unwrap()
                .contains("\"allow\"")
        );
        assert!(decided("gemini", "PermissionRequest", "allow").is_none());
        assert_eq!(
            neutral("antigravity", "PreToolUse").as_deref(),
            Some(r#"{"decision":"ask"}"#)
        );
    }

    #[test]
    fn tool_events_and_fields_become_claude_codes() {
        assert_eq!(event("BeforeTool"), "PreToolUse");
        assert_eq!(event("AfterAgent"), "Stop");
        assert_eq!(event("agentStop"), "Stop");
        assert_eq!(event("PreToolUse"), "PreToolUse");
        let mut m = json!({
            "conversationId": "c1",
            "workspacePaths": ["C:\\code\\game"],
            "toolCall": { "name": "run_command", "args": { "CommandLine": "cargo check" } }
        })
        .as_object()
        .unwrap()
        .clone();
        fields(&mut m, &|_| None);
        assert_eq!(m["tool_name"], "run_command");
        assert_eq!(m["tool_input"]["command"], "cargo check");
        assert_eq!(
            (m["session_id"].as_str(), m["cwd"].as_str()),
            (Some("c1"), Some("C:\\code\\game"))
        );
        let mut m = json!({ "toolName": "bash", "toolArgs": "{\"command\":\"npm test\"}", "sessionId": "s9", "session_id": "keep" })
            .as_object()
            .unwrap()
            .clone();
        fields(&mut m, &|_| Some("env".into()));
        assert_eq!(m["tool_input"]["command"], "npm test");
        assert_eq!(m["session_id"], "keep");
    }

    #[test]
    fn install_keeps_everyone_elses_entries_and_uninstall_removes_only_ours() {
        let home = scratch("install");
        // Someone else's Codex hook stays.
        let codex = home.join(".codex");
        std::fs::create_dir_all(&codex).unwrap();
        let theirs = json!({ "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "other.exe" }] }] }, "x": 1 });
        std::fs::write(codex.join("hooks.json"), theirs.to_string()).unwrap();
        for tool in Tool::ALL {
            let s = install_in(*tool, &home, EXE, true, "20261213-000000").unwrap();
            assert!(s.installed && !s.stale, "{tool:?}");
            // Twice is the same as once.
            let before = std::fs::read(tool.file(&home)).unwrap();
            install_in(*tool, &home, EXE, true, "20261213-000001").unwrap();
            assert_eq!(before, std::fs::read(tool.file(&home)).unwrap(), "{tool:?}");
            // Another copy of Glowtune: stale.
            assert!(
                status_of(*tool, &home, Some(r"D:\other\glowtune.exe")).stale,
                "{tool:?}"
            );
        }
        let v: Value =
            serde_json::from_slice(&std::fs::read(codex.join("hooks.json")).unwrap()).unwrap();
        assert_eq!(v["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(
            v["hooks"]["PermissionRequest"][0]["hooks"][0]["timeout"],
            120
        );
        assert!(
            v["hooks"]["PermissionRequest"][0]["hooks"][0]
                .get("async")
                .is_none()
        );
        assert_eq!(v["hooks"]["PreToolUse"][0]["hooks"][0]["async"], true);
        let g: Value =
            serde_json::from_slice(&std::fs::read(Tool::Gemini.file(&home)).unwrap()).unwrap();
        assert!(
            g["hooks"]["BeforeTool"][0]["hooks"][0]["command"]
                .as_str()
                .unwrap()
                .starts_with("& 'C:\\Program Files")
        );
        for tool in Tool::ALL {
            let s = install_in(*tool, &home, EXE, false, "20261213-000002").unwrap();
            assert!(!s.installed, "{tool:?}");
        }
        let v: Value =
            serde_json::from_slice(&std::fs::read(codex.join("hooks.json")).unwrap()).unwrap();
        assert_eq!(v, theirs);
        assert!(!Tool::Copilot.file(&home).exists());
        // A backup was taken before each change.
        assert!(
            std::fs::read_dir(&codex)
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().contains("glowtune-backup-"))
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn antigravity_clicks_become_its_own_decisions() {
        assert_eq!(
            decided("antigravity", "PreToolUse", "allow").as_deref(),
            Some(r#"{"decision":"auto_approve"}"#)
        );
        let deny: Value =
            serde_json::from_str(&decided("antigravity", "PreToolUse", "deny").unwrap()).unwrap();
        assert_eq!(deny["decision"], "deny");
        // No click, or anything else: nothing is decided here.
        assert_eq!(decided("antigravity", "PreToolUse", ""), None);
        assert_eq!(decided("antigravity", "PreToolUse", "terminal"), None);
        assert!(agy_asks("run_command") && agy_asks("write_file") && agy_asks("edit_file"));
        assert!(!agy_asks("read_file") && !agy_asks("ask_question"));
    }

    #[test]
    fn antigravity_waits_only_where_a_question_can_be() {
        let home = scratch("agy-timeout");
        install_in(Tool::Antigravity, &home, EXE, true, "s").unwrap();
        let v: Value =
            serde_json::from_slice(&std::fs::read(Tool::Antigravity.file(&home)).unwrap()).unwrap();
        let g = &v[ANTIGRAVITY_GROUP];
        assert_eq!(g["PreToolUse"][0]["hooks"][0]["timeout"], 120);
        assert_eq!(g["PreInvocation"][0]["timeout"], 10);
        assert_eq!(g["Stop"][0]["timeout"], 10);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_group_named_like_ours_but_not_ours_is_left_alone() {
        let home = scratch("agy");
        let f = Tool::Antigravity.file(&home);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, r#"{"glowtune":{"Stop":[{"command":"mine.exe"}]}}"#).unwrap();
        assert!(install_in(Tool::Antigravity, &home, EXE, true, "s").is_err());
        let _ = std::fs::remove_dir_all(&home);
    }
}
