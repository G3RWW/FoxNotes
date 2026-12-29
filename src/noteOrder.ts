// The orders of the sidebar's note list, and the headings of the two that go by date. Which date a
// note has is decided in src-tauri/src/dates.rs.
import { longMonth } from "./calendar/days";
import { parseDate } from "./editor/noteDates";

export type NoteOrder = "name" | "edited" | "created";
export type DateOrder = Exclude<NoteOrder, "name">;

const KEY = "foxnotes.noteOrder";

/** This device's chosen order, by name until another is. */
export function savedOrder(): NoteOrder {
  const order = localStorage.getItem(KEY);
  return order === "edited" || order === "created" ? order : "name";
}

export const saveOrder = (order: NoteOrder) => localStorage.setItem(KEY, order);

export type NoteGroup = { id: string; label: string; paths: string[] };

const DAY_MS = 86_400_000;
/** Counted without clock changes, so that two days are always a whole number apart. */
const dayNumber = (d: Date) => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / DAY_MS;

function heading(at: string | null, now: Date, locale?: string) {
  if (!at) return { id: "none", label: "No date" };
  const when = parseDate(at);
  const ahead = when.getTime() - now.getTime() > DAY_MS;
  const ago = dayNumber(now) - dayNumber(when);
  if (!ahead && ago <= 0) return { id: "today", label: "Today" };
  if (!ahead && ago === 1) return { id: "yesterday", label: "Yesterday" };
  if (!ahead && ago <= 6) return { id: "week", label: "Last 7 days" };
  const month = longMonth(when, locale);
  const year = when.getFullYear();
  return {
    // A month can be both above "Today" and below it.
    id: `${ahead ? "ahead-" : ""}${year}-${when.getMonth() + 1}`,
    label: year === now.getFullYear() ? month : `${month} ${year}`,
  };
}

const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

/** The notes under their headings, newest first. A note whose date isn't known yet is left out. */
export function groupNotes(
  notes: { path: string; name: string }[],
  dates: ReadonlyMap<string, string | null>,
  now: Date,
  locale?: string,
) {
  const names = new Intl.Collator(locale);
  const sorted = notes
    .filter((note) => dates.has(note.path))
    .map((note) => ({ ...note, at: dates.get(note.path) ?? null }))
    // As text, a day alone is before every time of that day, and no date is before every date.
    .sort(
      (a, b) =>
        compare(b.at ?? "", a.at ?? "") || names.compare(a.name, b.name) || compare(a.path, b.path),
    );
  const groups: NoteGroup[] = [];
  for (const { path, at } of sorted) {
    const { id, label } = heading(at, now, locale);
    const last = groups.at(-1);
    if (last?.id === id) last.paths.push(path);
    else groups.push({ id, label, paths: [path] });
  }
  return groups;
}

/** Whether two arrangements look the same, so that the list can be left alone. */
export const sameGroups = (a: NoteGroup[] | null, b: NoteGroup[] | null) =>
  JSON.stringify(a) === JSON.stringify(b);
