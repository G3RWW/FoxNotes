import { describe, expect, it } from "vitest";
import { aboutNote, ago, dateLine, fullDate, fullDateLine, type NoteDate } from "./noteDates";

const now = new Date(2026, 11, 16, 18, 41, 0);
const word = (at: string, from = now) => ago(at, from, "en-GB");
const own = (at: string): NoteDate => ({ at, about: null });

describe("how long ago", () => {
  it("words times of today", () => {
    expect(word("2026-12-16T18:41:00")).toBe("just now");
    expect(word("2026-12-16T18:40:01")).toBe("just now");
    expect(word("2026-12-16T18:40:00")).toBe("1 min ago");
    expect(word("2026-12-16T18:36:00")).toBe("5 min ago");
    expect(word("2026-12-16T17:42:00")).toBe("59 min ago");
    expect(word("2026-12-16T16:41:00")).toBe("2h ago");
    expect(word("2026-12-16T00:00:00")).toBe("18h ago");
  });

  it("goes by the calendar day from an hour on", () => {
    const midnight = new Date(2026, 11, 16, 0, 10);
    expect(word("2026-12-15T23:50:00", midnight)).toBe("20 min ago");
    expect(word("2026-12-15T23:00:00", midnight)).toBe("yesterday");
    expect(word("2026-12-15T00:00:00")).toBe("yesterday");
    expect(word("2026-12-14T23:59:00")).toBe("14 Dec");
    expect(word("2025-12-16T10:00:00")).toBe("16 Dec 2025");
  });

  it("knows the new year", () => {
    const newYear = new Date(2027, 0, 1, 0, 5);
    expect(word("2026-12-31T23:58:00", newYear)).toBe("7 min ago");
    expect(word("2026-12-31T12:00:00", newYear)).toBe("yesterday");
    expect(word("2026-12-30T12:00:00", newYear)).toBe("30 Dec 2026");
  });

  it("words a day without a time", () => {
    expect(word("2026-12-16")).toBe("today");
    expect(word("2026-12-15")).toBe("yesterday");
    expect(word("2026-12-01")).toBe("1 Dec");
    expect(word("2025-12-01")).toBe("1 Dec 2025");
  });

  it("gives a date ahead as it is", () => {
    expect(word("2026-12-16T18:42:00")).toBe("just now");
    expect(word("2026-12-16T21:41:00")).toBe("16 Dec");
    expect(word("2026-12-17")).toBe("17 Dec");
    expect(word("2027-01-02T10:00:00")).toBe("2 Jan 2027");
  });
});

describe("the lines", () => {
  const dates = { created: own("2026-12-01"), edited: own("2026-12-16T16:41:00") };

  it("writes the line under the title", () => {
    expect(dateLine(dates, now, "en-GB")).toBe("Created 1 Dec · Edited 2h ago");
    const file = { at: "2026-12-01T09:05:00", about: "file" as const };
    expect(dateLine({ created: file, edited: null }, now, "en-GB")).toBe("Created about 1 Dec");
    const fresh = { at: "2026-12-16T18:41:00", about: "changed" as const };
    expect(dateLine({ created: null, edited: fresh }, now, "en-GB")).toBe("Edited just now");
  });

  it("writes full dates", () => {
    expect(fullDate(own("2026-12-16T14:03:00"), "en-GB")).toBe("16 Dec 2026, 14:03");
    expect(fullDate({ at: "2026-12-16", about: "file" }, "en-GB")).toBe("about 16 Dec 2026");
    expect(fullDateLine(dates, "en-GB")).toBe("Created 1 Dec 2026 · Edited 16 Dec 2026, 16:41");
  });

  it("says why a date is about", () => {
    const file = { at: "2026-12-01", about: "file" as const };
    const changed = { at: "2026-12-01", about: "changed" as const };
    expect(aboutNote(dates)).toBe("");
    expect(aboutNote({ created: file, edited: file })).toMatch(/has no date of its own/);
    expect(aboutNote({ created: dates.created, edited: changed })).toMatch(/file changed after/);
    expect(aboutNote({ created: file, edited: changed })).toMatch(/missing or older/);
  });
});
