// The small helper the setup commands write on a server (~/.glowtune/agent-hook.py).
// Claude Code and Antigravity run it from their hooks. Per step it adds one
// short line to ~/.glowtune/events.jsonl (only the command or file name, cut
// short). For a permission request it also waits a moment for the notch's
// answer: only if Glowtune is watching right now, and never longer than the
// agent's own hook allows; with no answer the agent asks in its own terminal.
// Only the words allow and deny are ever read back. Glowtune never runs this
// itself; you paste the setup command into your own server.
// (No backslashes, no triple single quotes: the setup writes it out with python.)
export const SERVER_HELPER = `import json, os, signal, sys, time
G = os.path.expanduser("~/.glowtune")
who = sys.argv[1] if len(sys.argv) > 1 else ""
try:
    d = json.load(sys.stdin)
except Exception:
    d = {}
if not isinstance(d, dict):
    d = {}

def put(line):
    try:
        with open(G + "/events.jsonl", "a") as f:
            f.write(json.dumps(line) + chr(10))
    except Exception:
        pass

def cut(v):
    return v[:300] if isinstance(v, str) else None

if who == "agy":
    ev = d.get("hookEventName") or (sys.argv[2] if len(sys.argv) > 2 else "")
    tc = d.get("toolCall") if isinstance(d.get("toolCall"), dict) else {}
    args = tc.get("args") if isinstance(tc.get("args"), dict) else {}
    names = ("CommandLine", "Path", "TargetFile", "AbsolutePath", "FilePath", "Url", "Query", "Pattern")
    paths = d.get("workspacePaths") if isinstance(d.get("workspacePaths"), list) else []
    line = {"agent": "antigravity", "hookEventName": ev, "conversationId": d.get("conversationId"), "workspacePaths": paths[:1], "toolCall": {"name": tc.get("name"), "args": {k: v[:300] for k, v in args.items() if k in names and isinstance(v, str)}}}
    asks = ev == "PreToolUse" and tc.get("name") in ("run_command", "write_file", "edit_file")
    neutral = '{"decision":"allow"}' if ev == "PreToolUse" else "{}"
    answers = {"allow": '{"decision":"auto_approve"}', "deny": '{"decision":"deny","reason":"Denied from the Glowtune notch"}'}
else:
    ev = d.get("hook_event_name") or ""
    ti = d.get("tool_input") if isinstance(d.get("tool_input"), dict) else {}
    names = ("command", "file_path", "path", "pattern", "description", "url", "query")
    line = {"hook_event_name": ev, "session_id": d.get("session_id"), "cwd": cut(d.get("cwd")), "tool_name": cut(d.get("tool_name")), "tool_input": {k: v[:300] for k, v in ti.items() if k in names and isinstance(v, str)}}
    asks = ev == "PermissionRequest" and d.get("tool_name") not in ("AskUserQuestion", "ExitPlanMode")
    neutral = ""
    def verdict(b):
        x = {"behavior": b}
        if b == "deny":
            x["message"] = "Denied from the Glowtune notch"
        return json.dumps({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": x}})
    answers = {"allow": verdict("allow"), "deny": verdict("deny")}

def say(text):
    if text:
        print(text)
    sys.exit(0)

def watching():
    try:
        os.kill(int(open(G + "/watcher.pid").read().strip()), 0)
        return True
    except Exception:
        return False

# Nothing to ask, or nobody is watching right now: no waiting at all.
if not asks or not watching():
    put(line)
    say(neutral)

rid = os.urandom(16).hex()
line["glowtune_req"] = rid
A = G + "/answers"
try:
    os.makedirs(A, exist_ok=True)
    for n in os.listdir(A):
        p = os.path.join(A, n)
        if time.time() - os.path.getmtime(p) > 600:
            os.remove(p)
except Exception:
    pass

def settle(by):
    put({"glowtune_settled": rid, "by": by})

def gone(*_):
    settle("terminal")
    sys.exit(0)

signal.signal(signal.SIGTERM, gone)
signal.signal(signal.SIGHUP, gone)

def look(kind):
    p = A + "/" + rid + "." + kind
    if not os.path.exists(p):
        return None
    try:
        w = open(p).read().strip()
        os.remove(p)
    except Exception:
        w = ""
    return w or "pass"

def wait(kinds, seconds):
    end = time.time() + seconds
    while time.time() < end:
        for k in kinds:
            w = look(k)
            if w is not None:
                return k, w
        time.sleep(0.1)
    return None, None

put(line)
k, w = wait(("reply", "ack"), 3)
if k == "ack":
    k, w = wait(("reply",), 105)
if k == "reply" and w in answers:
    say(answers[w])
if k is None:
    settle("timeout")
say(neutral)
`;
