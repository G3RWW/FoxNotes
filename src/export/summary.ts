import type { Exported, Imported } from "../vault";

/** A file size for people, counted in 1024s like Windows does: "512 B", "1.4 MB", "36 MB". */
export function sizeText(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  // By the rounded value, so it never says "1024 KB".
  while (Math.round(value) >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  const digits = unit > 0 && value < 10 ? 1 : 0;
  return `${value.toFixed(digits)} ${units[unit]}`;
}

const count = (n: number, what: string) => `${n} ${what}${n === 1 ? "" : "s"}`;

/** The line shown when an export is done. */
export function savedText(done: Exported): string {
  const parts = [`Saved ${done.name}`, count(done.files, "file"), sizeText(done.size)];
  if (done.links) parts.push(`${count(done.links, "link")} skipped`);
  return parts.join(" · ");
}

/** The line shown when a note is saved as a PDF. */
export const savedPdfText = (done: Pick<Exported, "name" | "size">) =>
  `Saved ${done.name} · ${sizeText(done.size)}`;

/** The line shown when an import is done. */
export function importedText(done: Imported): string {
  const text = `Imported ${count(done.files, "file")} into "${done.folder}"`;
  return done.links ? `${text} · ${count(done.links, "link")} skipped` : text;
}
