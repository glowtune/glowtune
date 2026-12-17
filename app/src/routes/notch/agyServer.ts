// Run once on a server where Antigravity works: writes the small helper (see
// serverHelper.ts) and a "glowtune" entry in Antigravity's hooks file there.
// Glowtune never runs this itself; you paste it into your own server.
import { SERVER_HELPER } from "./serverHelper";

export const AGY_SERVER_SETUP = `python3 - <<'GLOWTUNE'
import json, os
HELPER = r'''${SERVER_HELPER}'''
home = os.path.expanduser("~")
cfgdir = os.path.join(home, ".gemini", "config")
cfg = os.path.join(cfgdir, "hooks.json")
root = {}
if os.path.exists(cfg):
    try:
        with open(cfg) as f:
            root = json.load(f)
    except Exception:
        raise SystemExit("hooks.json can't be read, left alone")
    if not isinstance(root, dict):
        raise SystemExit("hooks.json looks unusual, left alone")
if "glowtune" in root and ".glowtune" not in json.dumps(root["glowtune"]):
    raise SystemExit("a different glowtune entry is already there, left alone")
gd = os.path.join(home, ".glowtune")
os.makedirs(gd, exist_ok=True)
os.makedirs(cfgdir, exist_ok=True)
hook = os.path.join(gd, "agent-hook.py")
with open(hook, "w") as f:
    f.write(HELPER)
if os.path.exists(cfg):
    with open(cfg + ".glowtune-backup", "w") as f:
        json.dump(root, f, indent=2)
def h(ev, t):
    return {"type": "command", "command": "python3 " + hook + " agy " + ev, "timeout": t}
root["glowtune"] = {"PreToolUse": [{"matcher": "*", "hooks": [h("PreToolUse", 120)]}], "PreInvocation": [h("PreInvocation", 10)], "Stop": [h("Stop", 10)]}
with open(cfg, "w") as f:
    json.dump(root, f, indent=2)
print("Done. Start a new Antigravity conversation on this server to pick it up.")
GLOWTUNE
`;
