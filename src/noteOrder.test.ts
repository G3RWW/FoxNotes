import { expect, it } from "vitest";
import { groupNotes, sameGroups } from "./noteOrder";

const NOW = new Date(2026, 11, 29, 14, 0, 0);

function group(dates: Record<string, string | null>, now = NOW, locale = "en-GB") {
  const notes = Object.keys(dates).map((path) => ({ path, name: path }));
  return groupNotes(notes, new Map(Object.entries(dates)), now, locale);
}
const shown = (...args: Parameters<typeof group>) =>
  group(...args).map((g) => `${g.label}: ${g.paths.join(" ")}`);

it("puts notes under headings, newest first", () => {
  expect(
    shown({
      none: null,
      nov25: "2025-11-30T10:00:00",
      week: "2026-12-23T00:00:00",
      older: "2026-12-22T23:59:59",
      yesterday: "2026-12-28T23:59:59",
      today: "2026-12-29T00:00:00",
      early: "2026-12-28T00:00:00",
      nov: "2026-11-01T10:00:00",
    }),
  ).toEqual([
    "Today: today",
    "Yesterday: yesterday early",
    "Last 7 days: week",
    "December: older",
    "November: nov",
    "November 2025: nov25",
    "No date: none",
  ]);
});

it("goes by the calendar day just after midnight and over a month and a year", () => {
  const now = new Date(2027, 0, 1, 0, 0, 30);
  expect(
    shown(
      {
        a: "2027-01-01T00:00:00",
        b: "2026-12-31T23:59:59",
        c: "2026-12-26T12:00:00",
        d: "2026-12-25T12:00:00",
      },
      now,
    ),
  ).toEqual(["Today: a", "Yesterday: b", "Last 7 days: c", "December 2026: d"]);
});

it("puts a date more than a day ahead under its month, above today", () => {
  const all = group({
    soon: "2026-12-30T13:00:00",
    ahead: "2026-12-31T09:00:00",
    next: "2027-02-01",
    past: "2026-12-01",
  });
  expect(all.map((g) => g.label)).toEqual(["February 2027", "December", "Today", "December"]);
  expect(new Set(all.map((g) => g.id)).size).toBe(4);
});

it("puts a day without a time after the times of that day, and the same date by name", () => {
  expect(
    shown({
      day: "2026-12-29",
      b: "2026-12-29T00:00:00",
      a: "2026-12-29T00:00:00",
      y: "2026-12-28",
      z: "2026-12-28T08:00:00",
    }),
  ).toEqual(["Today: a b day", "Yesterday: z y"]);
});

it("names months in the user's language, in English where it has only numbers", () => {
  const dates = { a: "2026-11-05" };
  expect(shown(dates, NOW, "de")).toEqual(["November: a"]);
  expect(shown(dates, NOW, "fr")).toEqual(["novembre: a"]);
  expect(shown(dates, NOW, "lt")).toEqual(["November: a"]);
});

it("leaves out a note with no answer yet, and knows an unchanged list", () => {
  const notes = [
    { path: "a.md", name: "a" },
    { path: "new.md", name: "new" },
  ];
  const at = (time: string) => groupNotes(notes, new Map([["a.md", time]]), NOW, "en-GB");
  expect(at("2026-12-29T10:00:00")[0].paths).toEqual(["a.md"]);
  expect(sameGroups(at("2026-12-29T10:00:00"), at("2026-12-29T11:00:00"))).toBe(true);
  expect(sameGroups(at("2026-12-29T10:00:00"), at("2026-12-28T10:00:00"))).toBe(false);
});
