import { dayName } from "../journal/entries";

/** Clipboard text with the line breaks a text box uses, so the cursor lands right after it. */
export const plainLines = (text: string) => text.replace(/\r\n?/g, "\n");

/** Local date and time for a picture's file name, `YYYY-MM-DD HHMMSS`. */
export function stampName(d: Date) {
  const time = [d.getHours(), d.getMinutes(), d.getSeconds()];
  return `${dayName(d)} ${time.map((n) => String(n).padStart(2, "0")).join("")}`;
}

/** `text` with a link to the picture at `path` on its own line at `at`, and where the cursor goes. */
export function withPicture(text: string, at: number, path: string) {
  let before = text.slice(0, at).replace(/[ \t]+$/, "");
  let after = text.slice(at).replace(/^[ \t]+/, "");
  if (!before.trim()) before = "";
  if (!after.trim()) after = "";
  if (before && !before.endsWith("\n")) before += "\n";
  if (!after.startsWith("\n")) after = `\n${after}`;
  const start = `${before}![[${path}]]`;
  // The cursor goes to the line after the link, ready to type on.
  return { text: start + after, cursor: start.length + 1 };
}
