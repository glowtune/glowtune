// Files dragged onto a window that WebView2 handles itself.
// Adapted from Coucou (c) 2026 Louis Raillé, MIT License.
//
// Tauri's drag-drop never hears drags from the classic Explorer folder view,
// because the windows under the cursor belong to the browser process. So the
// page takes the HTML5 drag itself (enter/over/leave, no file names yet) and, on
// drop, hands the File objects to Rust, which answers with their real paths as a
// "file-drag" drop event (src-tauri/src/file_drop.rs).
//
// A picture, a link or text out of a browser has no path: Rust saves it (and
// puts it on the Files tab's list) and answers with the path of that. Whatever
// was dropped, exactly one "drop" follows; with no paths if nothing came of it.

import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { planDrop, type Plan } from "./dropPlan";

export interface FileDrag {
  type: "enter" | "over" | "leave" | "drop";
  paths: string[];
  /** How many files the drag carries (known before the drop; their names are not). */
  count: number;
  /** Physical pixels of the webview. */
  position?: { x: number; y: number };
}

interface WebView2Bridge {
  postMessageWithAdditionalObjects(message: unknown, objects: ArrayLike<unknown>): void;
}

export async function onFileDrag(handler: (e: FileDrag) => void): Promise<() => void> {
  const bridge = (window as unknown as { chrome?: { webview?: WebView2Bridge } }).chrome?.webview;
  // Something dragged inside this window itself is none of our business.
  let own = false;
  const onStart = (e: DragEvent) => {
    own = !e.defaultPrevented;
  };
  const onEnd = () => {
    own = false;
  };
  const wanted = (e: DragEvent) => {
    const types = e.dataTransfer?.types ?? [];
    if (types.includes("Files")) return true;
    // Text dropped on a text box belongs in it.
    if (own || (e.target as Element | null)?.closest?.("input, textarea")) return false;
    return types.includes("text/uri-list") || types.includes("text/plain");
  };
  // A picture dragged out of a browser also carries its link, HTML and text:
  // only the items that are files count.
  const count = (e: DragEvent) =>
    Math.max(1, Array.from(e.dataTransfer?.items ?? []).filter((i) => i.kind === "file").length);
  const at = (e: DragEvent) => {
    const d = window.devicePixelRatio || 1;
    return { x: e.clientX * d, y: e.clientY * d };
  };
  let last = { x: 0, y: 0 };
  // dragenter/dragleave fire for every element crossed; only the outermost pair counts.
  let depth = 0;

  const onEnter = (e: DragEvent) => {
    if (!wanted(e)) return;
    e.preventDefault();
    last = at(e);
    if (depth++ === 0) handler({ type: "enter", paths: [], count: count(e), position: last });
  };
  const onOver = (e: DragEvent) => {
    if (!wanted(e)) return;
    // Without this WebView2 refuses the drop (or opens the file).
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
    last = at(e);
    handler({ type: "over", paths: [], count: 0, position: last });
  };
  const onLeave = (e: DragEvent) => {
    if (depth === 0) return;
    if (--depth === 0) handler({ type: "leave", paths: [], count: 0 });
  };
  const onDrop = (e: DragEvent) => {
    if (!wanted(e)) {
      if (depth > 0) handler({ type: "leave", paths: [], count: 0 });
      depth = 0;
      return;
    }
    e.preventDefault();
    depth = 0;
    last = at(e);
    const d = e.dataTransfer;
    if (!d) return;
    // All of it now: the drag's contents are gone once this returns.
    const files = Array.from(d.files);
    const plan = planDrop({ files, uri: d.getData("text/uri-list"), html: d.getData("text/html"), text: d.getData("text/plain") });
    if (plan.kind === "files") {
      if (bridge) bridge.postMessageWithAdditionalObjects("file-drop", d.files);
      else dropped([]);
      return;
    }
    keep(plan, files).then(
      (path) => dropped(path ? [path] : []),
      () => dropped([]),
    );
  };
  const dropped = (paths: string[]) => handler({ type: "drop", paths, count: paths.length, position: last });

  window.addEventListener("dragstart", onStart);
  window.addEventListener("dragend", onEnd);
  window.addEventListener("dragenter", onEnter);
  window.addEventListener("dragover", onOver);
  window.addEventListener("dragleave", onLeave);
  window.addEventListener("drop", onDrop);
  // The real paths, from Rust, after the drop.
  const unlisten = await getCurrentWebview().listen<{ paths: string[] }>("file-drag", (e) => dropped(e.payload.paths ?? []));
  return () => {
    window.removeEventListener("dragstart", onStart);
    window.removeEventListener("dragend", onEnd);
    window.removeEventListener("dragenter", onEnter);
    window.removeEventListener("dragover", onOver);
    window.removeEventListener("dragleave", onLeave);
    window.removeEventListener("drop", onDrop);
    unlisten();
  };
}

/** Has Rust save what isn't a file yet; its path. */
async function keep(plan: Plan, files: File[]): Promise<string | null> {
  if (plan.kind === "picture") {
    const f = files[plan.index];
    try {
      return await invoke<string>("shelf_keep_picture", new Uint8Array(await f.arrayBuffer()), { headers: { name: encodeURIComponent(f.name) } });
    } catch {
      // Not a picture we know, or too big: its address is better than nothing.
      return plan.url ? invoke<string>("shelf_keep_link", { url: plan.url, title: f.name }) : null;
    }
  }
  if (plan.kind === "link") return invoke<string>("shelf_keep_link", { url: plan.url, title: plan.title });
  if (plan.kind === "text") return invoke<string>("shelf_keep_text", { text: plan.text });
  return null;
}
