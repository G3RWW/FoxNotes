import { dayName, shiftDay } from "../journal/entries";
import type { CalendarEvent } from "../vault";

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

/** What a screen reader says for a day: "Wed 16 Dec, journal entry, 2 events". */
export function dayLabel(day: string, journal: boolean, events: number, locale?: string) {
  const parts = new Intl.DateTimeFormat(locale, {
    weekday: "short",
    day: "numeric",
    month: "short",
  }).formatToParts(dayDate(day));
  const part = (type: string) => parts.find((p) => p.type === type)?.value ?? "";
  const label = [`${part("weekday")} ${part("day")} ${part("month")}`];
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
