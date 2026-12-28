import { describe, expect, it } from "vitest";
import type { CalendarEvent } from "../vault";
import { dayLabel, eventsByDay, moveDay, moveMonth, timeText } from "./days";

const event = (start: string, end: string): CalendarEvent => ({
  title: "Plan",
  calendar: "Work",
  allDay: start.length === 10,
  start,
  end,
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
