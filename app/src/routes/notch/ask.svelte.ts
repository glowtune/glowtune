// Asking an AI about things in the Files tab: which are picked, who answers,
// and the answer. It outlives the tab, so closing the notch loses nothing.
// The AI is one already on this PC (drop_ask.rs).

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { kindOf, type Kind } from "./files";
import { planner } from "./planner.svelte";
import { shelf, type Kept } from "./shelf.svelte";

export type Answerer = { id: string; name: string; goes: string; text_only: boolean };
type Answer = { id: number; text: string; done: boolean; error: string | null; by: string; who: string; prompt: string };

/** What to ask about each kind. */
const ACTS: Record<Kind, string[]> = {
  pdf: ["Summarize", "Explain it simply", "Make a to-do list", "Quiz me"],
  doc: ["Summarize", "Explain it simply", "Make a to-do list", "Quiz me"],
  txt: ["Summarize", "Explain it simply", "Make a to-do list"],
  link: ["Summarize", "Explain it simply", "Make a to-do list"],
  img: ["What is this?", "Describe it", "Pull out the text"],
  code: ["Explain this code", "Find bugs"],
  zip: [],
  folder: ["What's inside?", "Summarize"],
  other: [],
};
const PROMPTS: Record<string, string> = {
  Summarize: "Summarize it in a few short points.",
  "Explain it simply": "Explain it simply, as if to a friend.",
  "Make a to-do list": "Make a to-do list from it.",
  "Quiz me": "Quiz me on it: three short questions, with the answers at the end.",
  "What is this?": "Say what this is.",
  "Describe it": "Describe what this image shows.",
  "Pull out the text": "Pull out all the text in this image.",
  "Explain this code": "Explain what this code does.",
  "Find bugs": "Find bugs or risky spots in this code.",
  "What's inside?": "Say what's inside it, briefly.",
  "Sum them up": "Summarize them together in a few short points.",
  "Compare them": "Compare them: what's the same and what differs.",
  "Which one should I pick?": "Help me pick one of these: say which one you'd take and why, and what speaks for the others.",
};

export const kindOfKept = (f: Kept): Kind => (f.link ? "link" : f.text != null ? "txt" : kindOf(f.name, f.folder));

class Ask {
  /** The question box is open. */
  on = $state(false);
  picked = $state<string[]>([]);
  answerers = $state<Answerer[] | null>(null);
  who = $state(localStorage.getItem("glowtune.dropWho") ?? "claude");
  question = $state("");
  answer = $state<Answer | null>(null);
  added = $state(false);
  note = $state("");
  #id = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;

  things = $derived(shelf.files.filter((f) => !f.gone && this.picked.includes(f.path)));
  one = $derived(this.things.length === 1 ? this.things[0] : null);
  kind = $derived(this.one ? kindOfKept(this.one) : null);
  acts = $derived(this.things.length > 1 ? ["Compare them", "Which one should I pick?", "Sum them up"] : this.kind ? ACTS[this.kind] : []);
  /** Nothing in it an AI could read. */
  cant = $derived(this.kind === "other" || this.kind === "zip");
  chosen = $derived(this.answerers?.find((a) => a.id === this.who) ?? this.answerers?.[0] ?? null);
  wordsOnly = $derived(Boolean(this.chosen?.text_only) && this.things.some((f) => !["txt", "code", "link"].includes(kindOfKept(f))));
  links = $derived(this.things.filter((f) => f.link).length);
  busy = $derived(this.answer !== null && !this.answer.done);
  todos = $derived(
    this.answer?.done && !this.answer.error
      ? this.answer.text
          .split("\n")
          .map((l) => l.match(/^\s*(?:[-*•]|\d+[.)])\s+(.+)/)?.[1]?.trim())
          .filter((l): l is string => Boolean(l))
          .slice(0, 12)
      : [],
  );

  start(): () => void {
    const off = listen<{ id: number; text: string; done: boolean; error: string | null }>("drop-answer", (e) => {
      const p = e.payload;
      if (this.answer?.id !== p.id) return;
      this.answer = { ...this.answer, text: p.text || this.answer.text, done: p.done, error: p.error };
    });
    return () => {
      this.stop();
      off.then((f) => f());
    };
  }

  /** The answer was about other things: it goes. */
  #fresh() {
    this.stop();
    this.answer = null;
    this.added = false;
  }
  #pick(paths: string[]) {
    this.picked = paths;
    this.#fresh();
    if (!paths.length) this.on = false;
  }
  toggle = (path: string) => this.#pick(this.picked.includes(path) ? this.picked.filter((p) => p !== path) : [...this.picked, path]);
  clear = () => this.#pick([]);
  /** What isn't on the list any more can't be picked. */
  tidy(there: string[]) {
    const left = this.picked.filter((p) => there.includes(p));
    if (left.length !== this.picked.length) this.#pick(left);
  }
  /** Just dropped: with a question open, it joins it. */
  join(paths: string[]) {
    const more = paths.filter((p) => !this.picked.includes(p));
    if (this.on && more.length) this.#pick([...this.picked, ...more]);
  }

  open() {
    this.on = true;
    // Who's there can change: a model started, a tool installed.
    invoke<Answerer[]>("drop_answerers")
      .then((a) => (this.answerers = a))
      .catch(() => (this.answerers = []));
  }
  close() {
    this.#fresh();
    this.on = false;
  }

  async ask(label: string, custom = false) {
    const a = this.chosen;
    if (!a || !this.things.length || this.wordsOnly) return;
    this.#fresh();
    const prompt = custom ? label : (PROMPTS[label] ?? label);
    const id = ++this.#id;
    this.answer = { id, text: "", done: false, error: null, by: a.name, who: a.id, prompt };
    try {
      await invoke("drop_ask", { id, who: a.id, prompt, paths: this.things.map((f) => f.path) });
    } catch (e) {
      if (this.answer?.id === id) this.answer = { ...this.answer, done: true, error: String(e) };
    }
  }
  stop() {
    if (this.answer && !this.answer.done) invoke("drop_ask_stop", { id: this.answer.id }).catch(() => {});
  }
  again = () => this.#fresh();
  /** Carry on in the tool's own terminal: a new chat that starts with the
   *  things, the question and this answer. True once it's open. */
  async carryOn(): Promise<boolean> {
    const a = this.answer;
    if (!a) return false;
    try {
      await invoke("drop_continue", { who: a.who, prompt: a.prompt, paths: this.things.map((f) => f.path), answer: a.text });
      return true;
    } catch (e) {
      this.say(String(e), 3000);
      return false;
    }
  }
  pickWho(id: string) {
    this.who = id;
    localStorage.setItem("glowtune.dropWho", id);
  }
  async addTodos() {
    for (const t of this.todos) await planner.addTodo(t).catch(() => {});
    this.added = true;
  }
  async copyAnswer() {
    if (!this.answer) return;
    await invoke("copy_text", { text: this.answer.text }).catch(() => {});
    this.say("Copied");
  }
  say(text: string, ms = 1500) {
    this.note = text;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => (this.note = ""), ms);
  }
}

export const ask = new Ask();
