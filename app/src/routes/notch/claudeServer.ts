// Run once on a server where Claude Code works: writes the small helper (see
// serverHelper.ts) and adds our hooks to Claude Code's settings there. Your
// other settings and hooks are kept (a copy is saved first, still private to
// you), and an older Glowtune hook of ours is replaced. Glowtune never runs
// this itself; you paste it into your own server.
import { SERVER_HELPER } from "./serverHelper";

export const CLAUDE_SERVER_SETUP = `python3 - <<'GLOWTUNE'
import json, os, shutil
HELPER = r'''${SERVER_HELPER}'''
home = os.path.expanduser("~")
cfg = os.path.join(home, ".claude", "settings.json")
root = {}
if os.path.exists(cfg):
    try:
        with open(cfg) as f:
            root = json.load(f)
    except Exception:
        raise SystemExit("settings.json can't be read, left alone")
    if not isinstance(root, dict):
        raise SystemExit("settings.json looks unusual, left alone")
hooks = root.get("hooks", {})
if not isinstance(hooks, dict):
    raise SystemExit("the hooks in settings.json look unusual, left alone")
gd = os.path.join(home, ".glowtune")
hook = os.path.join(gd, "agent-hook.py")
def ours(g):
    if not isinstance(g, dict):
        return False
    inner = g.get("hooks") if isinstance(g.get("hooks"), list) else [g]
    return any(isinstance(x, dict) and ".glowtune" in str(x.get("command", "")) for x in inner)
for ev, t in (("UserPromptSubmit", 10), ("PreToolUse", 10), ("PermissionRequest", 120), ("Notification", 10), ("Stop", 10)):
    groups = hooks.get(ev, [])
    if not isinstance(groups, list):
        raise SystemExit("the " + ev + " hooks look unusual, left alone")
    groups = [g for g in groups if not ours(g)]
    groups.append({"hooks": [{"type": "command", "command": "python3 " + hook + " claude", "timeout": t}]})
    hooks[ev] = groups
root["hooks"] = hooks
os.makedirs(gd, exist_ok=True)
os.makedirs(os.path.dirname(cfg), exist_ok=True)
with open(hook, "w") as f:
    f.write(HELPER)
if os.path.exists(cfg):
    shutil.copy2(cfg, cfg + ".glowtune-backup")
tmp = cfg + ".glowtune-new"
with open(tmp, "w") as f:
    json.dump(root, f, indent=2)
if os.path.exists(cfg):
    shutil.copymode(cfg, tmp)
else:
    os.chmod(tmp, 0o600)
os.replace(tmp, cfg)
print("Done. Start a new claude session on this server to pick it up.")
GLOWTUNE
`;
