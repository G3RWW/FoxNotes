// Which wikilink, if any, sits at a spot in a line: `[[Target|shown]]` gives "Target".
// In a table the `|` is written `\|`. Same rules as src-tauri/src/links.rs, so following a link and backlinks agree.
export function linkAt(line: string, offset: number): string | null {
  const start = line.lastIndexOf("[[", offset);
  if (start < 0) return null;
  const end = line.indexOf("]]", start);
  if (end < 0 || offset > end + 2) return null;
  const target = line
    .slice(start + 2, end)
    .split(/\\*\||#/)[0]
    .trim();
  return target || null;
}

/** The note a link target names: last part of the target, any case. */
export function resolveLink<T extends { name: string }>(notes: T[], target: string): T | undefined {
  const name = target.slice(target.lastIndexOf("/") + 1).toLowerCase();
  return notes.find((n) => n.name.toLowerCase() === name);
}
