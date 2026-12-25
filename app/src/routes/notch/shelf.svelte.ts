// What's kept in the notch's Files tab (shelf.rs has the list). Everything is a
// file: a link or text you dropped is a small one of ours.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Kept = {
  name: string;
  path: string;
  size: number;
  folder: boolean;
  gone: boolean;
  /** A dropped link's address. */
  link: string | null;
  /** How a dropped text starts. */
  text: string | null;
};

class Shelf {
  files = $state<Kept[]>([]);

  start(): () => void {
    const off = listen<Kept[]>("shelf", (e) => (this.files = e.payload));
    this.look();
    return () => {
      off.then((f) => f());
    };
  }

  /** Looks again which files are still there. */
  look = () =>
    invoke<Kept[]>("shelf_list")
      .then((f) => (this.files = f ?? []))
      .catch(() => {});
  add = (paths: string[]) => invoke<number>("shelf_add", { paths });
  /** Takes things off the list (all without `paths`); your files stay where they are. */
  remove = (paths?: string[]) => invoke("shelf_remove", { paths });
  open = (path: string, folder = false) => invoke("shelf_open", { path, folder });
  copy = (paths: string[]) => invoke("shelf_copy", { paths });
  /** Once they're dropped: whether anything took them. */
  drag = (paths: string[]) => invoke<boolean>("shelf_drag", { paths });

  /** Windows' preview of a file, drawn into `cv`; false if it has none. */
  async picture(path: string, cv: HTMLCanvasElement): Promise<boolean> {
    const raw = await invoke<ArrayBuffer>("shelf_picture", { path }).catch(() => null);
    if (!raw || raw.byteLength < 12) return false;
    const v = new DataView(raw);
    const [w, h] = [v.getUint32(0, true), v.getUint32(4, true)];
    if (raw.byteLength !== 8 + w * h * 4) return false;
    cv.width = w;
    cv.height = h;
    cv.getContext("2d")?.putImageData(new ImageData(new Uint8ClampedArray(raw, 8), w, h), 0, 0);
    return true;
  }
}

export const shelf = new Shelf();
