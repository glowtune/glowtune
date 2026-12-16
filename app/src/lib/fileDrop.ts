// Files dragged onto a window that WebView2 handles itself.
// Adapted from Coucou (c) 2026 Louis Raillé, MIT License.
//
// Tauri's drag-drop never hears drags from the classic Explorer folder view,
// because the windows under the cursor belong to the browser process. So the
// page takes the HTML5 drag itself (enter/over/leave, no file names yet) and, on
// drop, hands the File objects to Rust, which answers with their real paths as a
// "file-drag" drop event (src-tauri/src/file_drop.rs).

import { getCurrentWebview } from "@tauri-apps/api/webview";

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
  const hasFiles = (e: DragEvent) => e.dataTransfer?.types.includes("Files") ?? false;
  const count = (e: DragEvent) => Math.max(1, e.dataTransfer?.items?.length ?? 1);
  const at = (e: DragEvent) => {
    const d = window.devicePixelRatio || 1;
    return { x: e.clientX * d, y: e.clientY * d };
  };
  let last = { x: 0, y: 0 };
  // dragenter/dragleave fire for every element crossed; only the outermost pair counts.
  let depth = 0;

  const onEnter = (e: DragEvent) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    last = at(e);
    if (depth++ === 0) handler({ type: "enter", paths: [], count: count(e), position: last });
  };
  const onOver = (e: DragEvent) => {
    if (!hasFiles(e)) return;
    // Without this WebView2 refuses the drop (or opens the file).
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
    last = at(e);
    handler({ type: "over", paths: [], count: 0, position: last });
  };
  const onLeave = (e: DragEvent) => {
    if (!hasFiles(e) || depth === 0) return;
    if (--depth === 0) handler({ type: "leave", paths: [], count: 0 });
  };
  const onDrop = (e: DragEvent) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    depth = 0;
    last = at(e);
    const files = e.dataTransfer?.files;
    if (files && files.length && bridge) bridge.postMessageWithAdditionalObjects("file-drop", files);
  };

  window.addEventListener("dragenter", onEnter);
  window.addEventListener("dragover", onOver);
  window.addEventListener("dragleave", onLeave);
  window.addEventListener("drop", onDrop);
  // The real paths, from Rust, after the drop.
  const unlisten = await getCurrentWebview().listen<{ paths: string[] }>("file-drag", (e) =>
    handler({ type: "drop", paths: e.payload.paths ?? [], count: e.payload.paths?.length ?? 0, position: last }),
  );
  return () => {
    window.removeEventListener("dragenter", onEnter);
    window.removeEventListener("dragover", onOver);
    window.removeEventListener("dragleave", onLeave);
    window.removeEventListener("drop", onDrop);
    unlisten();
  };
}
