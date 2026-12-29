import { describe, expect, it } from "vitest";
import type { CalendarEvent, NoteEntry } from "../vault";
import {
  type AllProperties,
  dayLabel,
  eventsByDay,
  firstRows,
  meetingNoteOf,
  meetingNotes,
  moveDay,
  moveMonth,
  notesByDay,
  shortMonth,
  timeText,
} from "./days";

const event = (start: string, end: string): CalendarEvent => ({
  title: "Plan",
  calendar: "Work",
  allDay: start.length === 10,
  start,
  end,
  eventProperty: "Plan",
});

const days = ["2026-12-30", "2026-12-31", "2027-01-01", "2027-01-02"];
const covered = (e: CalendarEvent) =>
  [...eventsByDay([e], days)].filter(([, list]) => list.length).map(([day]) => day);

describe("calendar days", () => {
  it("shows an event on each of its days", () => {
    expect(covered(event("2026-12-31", "2027-01-02"))).toEqual(["2026-12-31", "2027-01-01"]);
    expect(covered(event("2026-12-31T09:30", "2026-12-31T10:30"))).toEqual(["2026-12-31"]);
    expect(covered(event("2026-12-31T22:00", "2027-01-01T00:00"))).toEqual(["2026-12-31"]);
    expect(covered(event("2026-12-31T22:00", "2027-01-01T00:30"))).toEqual(days.slice(1, 3));
    expect(covered(event("2026-12-31T00:00", "2026-12-31T00:00"))).toEqual(["2026-12-31"]);
    // Starts before the grid and ends after it.
    expect(covered(event("2026-01-01", "2028-01-01"))).toEqual(days);
    // The clocks went back during it.
    expect(covered(event("2026-12-31T03:30", "2026-12-31T03:15"))).toEqual(["2026-12-31"]);
  });
  it("says when an event is on a day", () => {
    expect(timeText(event("2026-12-31", "2027-01-01"), "2026-12-31")).toBe("All day");
    expect(timeText(event("2026-12-31T09:30", "2026-12-31T10:30"), days[1])).toBe("09:30–10:30");
    expect(timeText(event("2026-12-31T09:30", "2026-12-31T09:30"), days[1])).toBe("09:30");
    expect(timeText(event("2026-12-31T22:00", "2027-01-01T00:00"), days[1])).toBe("22:00–00:00");
    const long = event("2026-12-30T09:30", "2027-01-01T17:00");
    expect(days.slice(0, 3).map((day) => timeText(long, day))).toEqual([
      "From 09:30",
      "All day",
      "Until 17:00",
    ]);
    expect(timeText(event("2026-12-30T09:30", "2027-01-01T00:00"), days[1])).toBe("Until 24:00");
  });
  it("names a day for screen readers", () => {
    expect(dayLabel("2026-12-16", true, 2, "en-GB")).toBe("Wed 16 Dec, journal entry, 2 events");
    expect(dayLabel("2026-12-16", false, 1, "en-US")).toBe("Wed 16 Dec, 1 event");
    expect(dayLabel("2026-12-16", false, 0, "en")).toBe("Wed 16 Dec");
  });
  it("moves by days and months", () => {
    expect(moveDay("2026-12-31", "ArrowRight")).toBe("2027-01-01");
    expect(moveDay("2026-12-01", "ArrowLeft")).toBe("2026-11-30");
    expect(moveDay("2026-12-28", "ArrowDown")).toBe("2027-01-04");
    expect(moveDay("2026-12-03", "ArrowUp")).toBe("2026-11-26");
    expect(moveDay("2026-12-03", "Enter")).toBeNull();
    expect(moveMonth("2026-12-31", 2)).toBe("2027-02-28");
    expect(moveMonth("2026-01-15", -1)).toBe("2025-12-15");
  });
});

describe("notes of a day", () => {
  const note = (path: string, modified?: Date): NoteEntry => ({
    path,
    name: path.replace(".md", ""),
    size: 1,
    modifiedMs: modified ? +modified : 0,
  });
  const shown = (
    notes: NoteEntry[],
    all: AllProperties = [],
    journal: [string, string][] = [],
    names = ["created", "date created", "creation date"],
  ) =>
    Object.fromEntries(
      [...notesByDay(notes, all, new Map(journal), names)].map(([day, { created, edited }]) => [
        day,
        [created.map((n) => n.name), edited.map((n) => n.name)],
      ]),
    );

  it("splits days at local midnight, last change first", () => {
    const notes = [
      note("before.md", new Date(2026, 11, 15, 23, 59, 59, 999)),
      note("first.md", new Date(2026, 11, 16, 0, 0)),
      note("last.md", new Date(2026, 11, 16, 23, 59, 59, 999)),
      note("after.md", new Date(2026, 11, 17, 0, 0)),
      note("unknown.md"),
    ];
    expect(shown(notes)).toEqual({
      "2026-12-15": [[], ["before"]],
      "2026-12-16": [[], ["last", "first"]],
      "2026-12-17": [[], ["after"]],
    });
  });
  it("reads the creation date under every known name, the chosen one first", () => {
    const all: AllProperties = [
      ["a.md", { "Date Created": "2026-12-01" }],
      ["b.md", { '"creation date"': "2026-12-02" }],
      ["c.md", { created: "2026-12-03", Made: "2026-12-04" }],
      ["d.md", { created: "2026-12-05", Created: "2026-12-06" }],
      ["e.md", { created: "2026-12-07", made: "soon" }],
      ["f.md", { updated: "2026-12-08" }],
    ];
    const notes = all.map(([path]) => note(path));
    const names = ["made", "created", "date created", "creation date"];
    expect(shown(notes, all, [], names)).toEqual({
      "2026-12-01": [["a"], []],
      "2026-12-02": [["b"], []],
      "2026-12-04": [["c"], []],
    });
    expect(Object.keys(shown(notes, all))).toEqual([
      "2026-12-01",
      "2026-12-02",
      "2026-12-03",
      "2026-12-07",
    ]);
  });
  it("reads the created property only when it is a date", () => {
    const evening = new Date(2026, 11, 16, 23, 30);
    const values = {
      day: "2026-12-16",
      time: "2026-12-16T23:59:00",
      space: "2026-12-16 08:00",
      zone: evening.toISOString(),
      text: "16 December 2026",
      late: "2026-12-16 or so",
      none: "",
    };
    const names = Object.keys(values);
    const all: AllProperties = Object.entries(values).map(([n, created]) => [
      `${n}.md`,
      { created },
    ]);
    expect(
      shown(
        names.map((n) => note(`${n}.md`)),
        all,
      ),
    ).toEqual({
      "2026-12-16": [["day", "time", "space", "zone"], []],
    });
  });
  it("shows a note once a day, and never the journal entry", () => {
    const day = new Date(2026, 11, 16, 12);
    const notes = ["both.md", "2026-12-16.md", "2026-12-15.md", "old.md"].map((p) => note(p, day));
    const all: AllProperties = [
      ["both.md", { created: "2026-12-16" }],
      ["2026-12-16.md", { created: "2026-12-16" }],
      ["old.md", { created: "2026-12-01" }],
    ];
    const journal: [string, string][] = [
      ["2026-12-16", "2026-12-16.md"],
      ["2026-12-15", "2026-12-15.md"],
    ];
    expect(shown(notes, all, journal)).toEqual({
      "2026-12-01": [["old"], []],
      "2026-12-16": [["both"], ["2026-12-15", "old"]],
    });
  });
  it("shows 20 rows at most", () => {
    expect(firstRows([])).toEqual({ shown: [], more: 0 });
    expect(firstRows(Array(20).fill("a")).more).toBe(0);
    const many = firstRows(Array(23).fill("a"));
    expect([many.shown.length, many.more]).toEqual([20, 3]);
  });
});

describe("notes of events", () => {
  const at = event("2026-12-16T09:30", "2026-12-16T10:30");
  const allDay = event("2026-12-16", "2026-12-17");
  const found = (all: AllProperties, e: CalendarEvent) => meetingNoteOf(meetingNotes(all), e);

  it("finds a note by the event and its start", () => {
    const all: AllProperties = [
      ["Other.md", { event: "Plan", start: "2026-12-09T09:30:00" }],
      ["Work/Renamed.md", { event: "Plan", start: "2026-12-16T09:30:00", end: "x" }],
      ["Z.md", { event: "Plan", start: "2026-12-16T09:30:00" }],
      ["Day.md", { event: "Plan", start: "2026-12-16" }],
    ];
    expect(found(all, at)).toBe("Work/Renamed.md");
    expect(found(all, allDay)).toBe("Day.md");
    expect(found(all, event("2026-12-17", "2026-12-18"))).toBeUndefined();
    expect(found(all, { ...at, eventProperty: "plan" })).toBeUndefined();
  });
  it("compares the cleaned title, also an empty one", () => {
    const odd = { ...at, title: "a\nb", eventProperty: "a b" };
    expect(found([["a.md", { event: "a b", start: "2026-12-16T09:30:00" }]], odd)).toBe("a.md");
    const nameless = { ...at, title: "", eventProperty: "" };
    expect(found([["a.md", { event: "", start: "2026-12-16T09:30:00" }]], nameless)).toBe("a.md");
    expect(found([["a.md", { start: "2026-12-16T09:30:00" }]], nameless)).toBeUndefined();
  });
});

it("a month without a short name of its own gets the English one", () => {
  const day = new Date(2026, 11, 16);
  expect(shortMonth(day, "en-US")).toBe("Dec");
  expect(shortMonth(day, "de")).toBe("Dez.");
  expect(shortMonth(day, "lt")).toBe("Dec");
});
