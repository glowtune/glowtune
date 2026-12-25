// What a file is, from its name: shared by dropping one on Glow and the Files tab.

export type Kind = "pdf" | "doc" | "txt" | "link" | "img" | "code" | "zip" | "folder" | "other";

export const KIND_COLOR: Record<Kind, string> = {
  pdf: "#e5484d",
  doc: "#3e7bfa",
  txt: "#6b6f80",
  link: "#4a63c9",
  img: "#2f9e7a",
  code: "#c06b2c",
  zip: "#a37a1d",
  folder: "#a37a1d",
  other: "#565a6b",
};

export const ext = (n: string) => (n.includes(".") ? n.split(".").pop()!.toLowerCase() : "");

export function kindOf(name: string, folder: boolean): Kind {
  if (folder) return "folder";
  const e = ext(name);
  if (e === "pdf") return "pdf";
  if (/^(docx?|odt|rtf|pptx?|xlsx?)$/.test(e)) return "doc";
  if (/^(png|jpe?g|webp|gif|bmp|heic|avif)$/.test(e)) return "img";
  if (/^(rs|py|js|ts|svelte|jsx|tsx|c|h|cpp|hpp|cs|java|go|kt|swift|rb|php|html|css|sh|ps1|lua|sql)$/.test(e)) return "code";
  if (/^(zip|7z|rar|tar|gz)$/.test(e)) return "zip";
  if (/^(txt|md|csv|json|log|ini|toml|ya?ml|xml|srt)$/.test(e)) return "txt";
  return "other";
}

/** The little label on its sheet: PDF, DIR, FILE… */
export const tagOf = (f: { name: string; folder: boolean }) => (f.folder ? "DIR" : (ext(f.name) || "FILE").toUpperCase().slice(0, 4));

export const sizeOf = (b: number) => (b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1e3))} KB`);
