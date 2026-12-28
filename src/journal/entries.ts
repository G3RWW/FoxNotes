import type { NoteEntry } from "../vault";

const DAILY = /^(\d{4})-(\d{2})-(\d{2})$/;

/** Daily notes (named YYYY-MM-DD), newest first, with their date. */
export function dailyEntries(notes: NoteEntry[]) {
  return notes
    .flatMap((n) => {
      const m = DAILY.exec(n.name);
      return m ? [{ path: n.path, name: n.name, date: new Date(+m[1], +m[2] - 1, +m[3]) }] : [];
    })
    .sort((a, b) => (a.name < b.name ? 1 : a.name > b.name ? -1 : 0));
}

/** The start of a note's text for the feed: frontmatter dropped, lines joined, cut to 280 characters. */
export function preview(text: string) {
  const body = text.replace(/^\ufeff?---\r?\n[\s\S]*?\r?\n---\r?\n?/, "");
  const flat = body.replace(/\s+/g, " ").trim();
  return flat.length > 280 ? `${flat.slice(0, 279)}…` : flat;
}

/** A date as a daily-note name, YYYY-MM-DD, in local time. */
export function dayName(d: Date) {
  const two = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

/** The daily-note name `days` away from `name`, or null when `name` is not a date. */
export function shiftDay(name: string, days: number) {
  const m = DAILY.exec(name);
  return m ? dayName(new Date(+m[1], +m[2] - 1, +m[3] + days)) : null;
}

/** Entries from the same day of the month as `today` in earlier months and years, newest first. */
export function onThisDay<T extends { date: Date }>(entries: T[], today: Date) {
  return entries.flatMap((e) => {
    const months =
      (today.getFullYear() - e.date.getFullYear()) * 12 + today.getMonth() - e.date.getMonth();
    if (months <= 0 || e.date.getDate() !== today.getDate()) return [];
    const [n, unit] = months % 12 ? [months, "month"] : [months / 12, "year"];
    return [{ ...e, ago: `${n} ${unit}${n === 1 ? "" : "s"} ago` }];
  });
}
