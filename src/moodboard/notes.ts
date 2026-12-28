import type { NoteEntry } from "../vault";

// The notes `text` can mean, ignoring case: the one with that path, or else every note with that
// name (no folder, no .md).
export function findNote(notes: NoteEntry[], text: string): NoteEntry[] {
  const wanted = text.trim().toLowerCase();
  const byPath = notes.filter((n) => n.path.toLowerCase() === wanted);
  return byPath.length ? byPath : notes.filter((n) => n.name.toLowerCase() === wanted);
}
