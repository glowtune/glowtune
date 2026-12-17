// AI agents (Claude Code and other tools' sessions) as Rust sees them (agents.rs). "agents"
// events carry the whole list; commands and file names never leave memory.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Step = { verb: string; what: string };
export type Choice = { label: string; description: string };
export type Question = { question: string; header: string; multi: boolean; options: Choice[] };
export type Ask = {
  id: number;
  tool: string;
  what: string;
  question: string | null;
  /** Claude's questions, when the card answers them (else the terminal does). */
  questions: Question[];
  always: boolean;
  card: boolean;
};
export type Session = {
  id: string;
  /** "claude", "codex", "gemini", ... or the name of your own AI. */
  agent: string;
  /** Index into COLORS, fixed for the session's life. */
  color: number;
  project: string;
  state: "idle" | "working" | "ask" | "done";
  steps: Step[];
  ask: Ask | null;
  atMs: number;
};

/** One colour per session: its moon, its dot, its tile's corner. */
export const COLORS = ["#e8a07a", "#a9b8ff", "#7fe0c4", "#f3c86b", "#d9a7ff", "#ff9fb2"];
export const colorOf = (s: Session) => COLORS[s.color % COLORS.length];

/** The tools Glowtune knows by name; anything else is your own AI. */
export const TOOLS: Record<string, string> = {
  claude: "Claude Code",
  codex: "Codex",
  gemini: "Gemini CLI",
  antigravity: "Antigravity",
  cursor: "Cursor",
  copilot: "Copilot CLI",
  // A model server on this PC, seen working (local_models.rs).
  ollama: "Ollama",
  llamacpp: "llama.cpp",
};
export const toolName = (agent: string) => TOOLS[agent] ?? agent;

/** Needs you first, then at work, then waiting, then done. */
const ORDER: Record<Session["state"], number> = { ask: 0, working: 1, idle: 2, done: 3 };

/** "editing", "running" ... for the closed notch's line. */
export const VERB: Record<string, string> = {
  Read: "reading",
  Edit: "editing",
  Run: "running",
  Search: "searching",
  Agent: "planning",
  Use: "using",
  // Your own AI: just what it said.
  Working: "",
};

class Agents {
  list = $state<Session[]>([]);

  /** The ask the notch shows as a card (one at a time). */
  get card(): (Ask & { session: Session }) | null {
    for (const s of this.list) if (s.ask?.card) return { ...s.ask, session: s };
    return null;
  }
  /** Sessions at work with something to say, for the closed notch. */
  get working(): Session[] {
    return this.list.filter((s) => s.state === "working" && s.steps.length);
  }
  /** A session at work, for the closed notch. */
  get busy(): Session | null {
    return this.working[0] ?? null;
  }
  /** Asking in its own terminal (no card on the notch). */
  get waiting(): Session | null {
    return this.list.find((s) => s.state === "ask" && !s.ask?.card) ?? null;
  }
  /** The list in the Agents tab's order; ties keep the order they came in. */
  get sorted(): Session[] {
    return this.list
      .map((s, i) => [s, i] as const)
      .sort((a, b) => ORDER[a[0].state] - ORDER[b[0].state] || a[1] - b[1])
      .map(([s]) => s);
  }
  get needsYou(): boolean {
    return this.list.some((s) => s.state === "ask");
  }

  start(): () => void {
    const off = listen<Session[]>("agents", (e) => (this.list = e.payload));
    invoke<Session[]>("agents_get")
      .then((l) => (this.list = l))
      .catch(() => {});
    return () => {
      off.then((f) => f());
    };
  }

  ack = (id: number) => invoke("agent_ack", { id }).catch(() => {});
  answer = (id: number, decision: "allow" | "always" | "deny" | "terminal") => invoke("agent_answer", { id, decision }).catch(() => {});
  /** One answer per question: a label, or the labels picked. */
  answerQuestions = (id: number, answers: (string | string[])[]) =>
    invoke("agent_answer", { id, decision: "answer", answers }).catch(() => {});
  clearDone = () => invoke("agents_clear_done").catch(() => {});
}

export const agents = new Agents();
