// How a note's two dates are worded, under its title and in Note info. Which dates these are is
// decided in src-tauri/src/dates.rs.
import { shortMonth } from "../calendar/days";

/** `at` is local time as `YYYY-MM-DDTHH:MM:SS`, or `YYYY-MM-DD` when only the day is known.
 * `about`: why it is only about right; null when it is the note's own date. */
export type NoteDate = { at: string; about: "file" | "changed" | null };
export type NoteDates = { created: NoteDate | null; edited: NoteDate | null };

/** The local time of a date in one of the two forms of `NoteDate.at`. */
export function parseDate(at: string) {
  const [year, month, day, hour = 0, minute = 0, second = 0] = at.split(/[-T:]/).map(Number);
  return new Date(year, month - 1, day, hour, minute, second);
}

const sameDay = (a: Date, b: Date) => a.toDateString() === b.toDateString();

/** Day before month, with the short month name of the user's locale. */
function date(when: Date, year: boolean, locale?: string) {
  const day = `${when.getDate()} ${shortMonth(when, locale)}`;
  return year ? `${day} ${when.getFullYear()}` : day;
}

/** "just now", "5 min ago", "2h ago", "yesterday", "16 Dec" or "16 Dec 2025". A time more than a
 * minute ahead is its plain date. */
export function ago(at: string, now: Date, locale?: string) {
  const when = parseDate(at);
  const timed = at.includes("T");
  const seconds = (now.getTime() - when.getTime()) / 1000;
  const plain = () => date(when, when.getFullYear() !== now.getFullYear(), locale);
  if (seconds < -60) return plain();
  if (timed && seconds < 60) return "just now";
  if (timed && seconds < 3600) return `${Math.floor(seconds / 60)} min ago`;
  if (sameDay(when, now)) return timed ? `${Math.floor(seconds / 3600)}h ago` : "today";
  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
  return sameDay(when, yesterday) ? "yesterday" : plain();
}

/** The full date and time, "about" first when it is only that. */
export function fullDate({ at, about }: NoteDate, locale?: string) {
  const when = parseDate(at);
  const time = at.includes("T")
    ? `, ${new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit" }).format(when)}`
    : "";
  return `${about ? "about " : ""}${date(when, true, locale)}${time}`;
}

function line(dates: NoteDates, word: (date: NoteDate) => string) {
  return [
    dates.created && `Created ${word(dates.created)}`,
    dates.edited && `Edited ${word(dates.edited)}`,
  ]
    .filter(Boolean)
    .join(" · ");
}

/** The line under the title: "Created 16 Dec · Edited 2h ago". */
export const dateLine = (dates: NoteDates, now: Date, locale?: string) =>
  line(dates, ({ at, about }) => {
    const text = ago(at, now, locale);
    return about && text !== "just now" ? `about ${text}` : text;
  });

export const fullDateLine = (dates: NoteDates, locale?: string) =>
  line(dates, (d) => fullDate(d, locale));

/** Why a date is only about right, or nothing when both are the note's own. */
export function aboutNote({ created, edited }: NoteDates) {
  const why = [created?.about, edited?.about];
  const file = why.includes("file");
  const changed = why.includes("changed");
  if (!file && !changed) return "";
  const reason =
    file && changed
      ? "the note's own date is missing or older than the file"
      : changed
        ? "the file changed after the note's own date"
        : "the note has no date of its own";
  return `About: taken from the file, because ${reason}.`;
}
