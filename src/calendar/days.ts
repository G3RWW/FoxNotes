import { dayName, shiftDay } from "../journal/entries";
import type { CalendarEvent, NoteEntry } from "../vault";

// Days are daily-note names, YYYY-MM-DD: they sort and compare as text.

/** A day name as a local date. */
export const dayDate = (day: string) =>
  new Date(+day.slice(0, 4), +day.slice(5, 7) - 1, +day.slice(8, 10));

/** The first and last day an event is on. */
function span(event: CalendarEvent): [string, string] {
  const first = event.start.slice(0, 10);
  const end = event.end.slice(0, 10);
  // An all-day event's end is the day after it. One that ends at midnight isn't on the next day.
  const before = event.allDay || event.end.endsWith("T00:00");
  const last = before ? (shiftDay(end, -1) ?? first) : end;
  // Never before the start, whatever the clocks did.
  return last < first ? [first, first] : [first, last];
}

/** The events of each day in `days` (in order), in the order they came. */
export function eventsByDay(events: CalendarEvent[], days: string[]) {
  const byDay = new Map<string, CalendarEvent[]>(days.map((day) => [day, []]));
  for (const event of events) {
    const [first, last] = span(event);
    for (const [day, list] of byDay) if (first <= day && day <= last) list.push(event);
  }
  return byDay;
}

/** When an event is on `day`: "09:30–10:30", "All day", or its part of an event over several days. */
export function timeText(event: CalendarEvent, day: string) {
  const [first, last] = span(event);
  const [from, to] = [event.start.slice(11), event.end.slice(11)];
  if (event.allDay || (first < day && day < last)) return "All day";
  if (first === last) return event.start === event.end ? from : `${from}–${to}`;
  return day === first ? `From ${from}` : `Until ${to === "00:00" ? "24:00" : to}`;
}

/** The short name of a month. Some languages, such as Lithuanian, have only a number for it; next
 * to a day that says nothing, so then it is the English name. */
export function shortMonth(when: Date, locale?: string) {
  const own = shortName(when, locale);
  return /\p{L}/u.test(own) ? own : shortName(when, "en-GB");
}

const shortName = (when: Date, locale?: string) =>
  new Intl.DateTimeFormat(locale, { day: "numeric", month: "short" })
    .formatToParts(when)
    .find((p) => p.type === "month")?.value ?? "";

/** The full name of a month, in English where `shortMonth` is. */
export function longMonth(when: Date, locale?: string) {
  const own = /\p{L}/u.test(shortName(when, locale));
  return new Intl.DateTimeFormat(own ? locale : "en-GB", { month: "long" }).format(when);
}

/** What a screen reader says for a day: "Wed 16 Dec, journal entry, 2 events". */
export function dayLabel(day: string, journal: boolean, events: number, locale?: string) {
  const date = dayDate(day);
  const weekday = new Intl.DateTimeFormat(locale, { weekday: "short" }).format(date);
  const label = [`${weekday} ${date.getDate()} ${shortMonth(date, locale)}`];
  if (journal) label.push("journal entry");
  if (events) label.push(events === 1 ? "1 event" : `${events} events`);
  return label.join(", ");
}

const STEPS: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 };

/** The day an arrow key moves to, or null for any other key. */
export function moveDay(day: string, key: string) {
  const step = STEPS[key];
  return step ? shiftDay(day, step) : null;
}

/** The same day `by` months away, or that month's last day when it is shorter. */
export function moveMonth(day: string, by: number) {
  const date = dayDate(day);
  const last = new Date(date.getFullYear(), date.getMonth() + by + 1, 0);
  last.setDate(Math.min(date.getDate(), last.getDate()));
  return dayName(last);
}

/** Every note's properties, as `noteProperties` gives them. */
export type AllProperties = [path: string, properties: Record<string, string>][];

const meetingKey = (event: string, start: string) => `${start} ${event}`;

/** The notes made for events: those with the properties `event` and `start`. */
export function meetingNotes(all: AllProperties) {
  const notes = new Map<string, string>();
  for (const [path, { event, start }] of all) {
    if (event === undefined || !start) continue;
    const key = meetingKey(event, start);
    // Of two, the first one, as Rust does.
    if (!notes.has(key)) notes.set(key, path);
  }
  return notes;
}

/** The path of the note made for `event`, if there is one. */
export const meetingNoteOf = (notes: Map<string, string>, event: CalendarEvent) =>
  notes.get(meetingKey(event.eventProperty, event.allDay ? event.start : `${event.start}:00`));

const CREATED =
  /^(\d{4}-\d{2}-\d{2})(?:[T ]\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?(Z|[+-]\d{2}:?\d{2})?)?$/;

/** The note's creation date: its value under the first of `names` it has, read as dates.rs does.
 * Twice the same name is broken, and no one can say which of them counts. */
function createdValue(properties: Record<string, string> | undefined, names: string[]) {
  if (!properties) return undefined;
  const plain = (key: string) => key.replace(/^(["'])(.*)\1$/, "$2").toLowerCase();
  const all = Object.entries(properties).map(([key, value]) => [plain(key), value]);
  for (const name of names) {
    const same = all.filter(([key]) => key === name);
    if (same.length) return same.length === 1 ? same[0][1] : undefined;
  }
  return undefined;
}

/** The day in such a property: a date, or a date and time. */
function createdDay(value: string | undefined) {
  const match = CREATED.exec(value ?? "");
  if (!match) return null;
  // Only a time with its time zone can be on another day here.
  const moment = match[2] ? new Date(match[0].replace(" ", "T")) : null;
  return moment && !Number.isNaN(+moment) ? dayName(moment) : match[1];
}

export type DayNotes = { created: NoteEntry[]; edited: NoteEntry[] };

/** For each day the notes created on it and, last change first, the others last edited on it.
 * `journal` has each day's journal entry, which is left out of that day. `createdNames` are the
 * names of the creation date, in lower case. */
export function notesByDay(
  notes: NoteEntry[],
  all: AllProperties,
  journal: Map<string, string>,
  createdNames: string[],
): Map<string, DayNotes> {
  const byDay = new Map<string, DayNotes>();
  const add = (day: string, list: keyof DayNotes, note: NoteEntry) => {
    if (journal.get(day) === note.path) return;
    let found = byDay.get(day);
    if (!found) {
      found = { created: [], edited: [] };
      byDay.set(day, found);
    }
    found[list].push(note);
  };
  const properties = new Map(all);
  for (const note of notes) {
    const created = createdDay(createdValue(properties.get(note.path), createdNames));
    if (created) add(created, "created", note);
    // 0 means that the system couldn't say.
    const edited = note.modifiedMs ? dayName(new Date(note.modifiedMs)) : null;
    if (edited && edited !== created) add(edited, "edited", note);
  }
  for (const { edited } of byDay.values()) edited.sort((a, b) => b.modifiedMs - a.modifiedMs);
  return byDay;
}

const ROWS = 20;

/** The rows shown of a list, and how many more there are. */
export const firstRows = <T>(list: T[]) => ({
  shown: list.slice(0, ROWS),
  more: Math.max(0, list.length - ROWS),
});
