// What a drop is. One drag is one thing, though a browser describes it many
// times over: a picture also carries its address, its HTML and some text.

export type Plan =
  | { kind: "files" }
  /** `index` of the picture among the files; `url` if that fails. */
  | { kind: "picture"; index: number; url: string }
  | { kind: "link"; url: string; title: string }
  | { kind: "text"; text: string }
  | { kind: "none" };

export interface Carried {
  files: { name: string; type: string }[];
  /** The drag's text/uri-list, text/html and text/plain. */
  uri: string;
  html: string;
  text: string;
}

/** A web address, if that's all this is. */
export function webLink(s: string): string {
  const t = s.trim();
  if (!/^https?:\/\/\S+$/i.test(t)) return "";
  try {
    return new URL(t).href;
  } catch {
    return "";
  }
}

const ENTITY: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', "#39": "'", nbsp: " " };

/** The words of a dragged link (its address if it has none). */
function titleOf(html: string, text: string): string {
  const inside = /<a\b[^>]*>([\s\S]*?)<\/a>/i.exec(html)?.[1] ?? "";
  const words = inside
    .replace(/<[^>]*>/g, " ")
    .replace(/&(amp|lt|gt|quot|#39|nbsp);/g, (_, n: string) => ENTITY[n])
    .replace(/\s+/g, " ")
    .trim();
  if (words) return words;
  const t = text.trim();
  return t.includes("\n") || webLink(t) ? "" : t;
}

export function planDrop(d: Carried): Plan {
  const listed = d.uri.split(/\r?\n/).find((l) => l && !l.startsWith("#")) ?? "";
  const url = webLink(listed) || webLink(d.text);
  const picture = d.files.findIndex((f) => f.type.startsWith("image/"));
  // Out of a web page: the file is only made for the drag, so its bytes count.
  if (picture >= 0 && (url || /<img\b/i.test(d.html))) return { kind: "picture", index: picture, url };
  if (d.files.length) {
    // A link can come with a shortcut file of itself.
    const shortcut = d.files.length === 1 && /\.url$/i.test(d.files[0].name);
    if (!shortcut || !url) return { kind: "files" };
    return { kind: "link", url, title: titleOf(d.html, d.text) || d.files[0].name.replace(/\.url$/i, "") };
  }
  if (url) return { kind: "link", url, title: titleOf(d.html, d.text) };
  return d.text.trim() ? { kind: "text", text: d.text } : { kind: "none" };
}
