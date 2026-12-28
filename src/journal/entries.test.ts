import { describe, expect, it } from "vitest";
import { dailyEntries, dayName, onThisDay, preview, shiftDay } from "./entries";

const note = (path: string) => ({
  path,
  name: path.replace(/^.*\//, "").replace(/\.md$/, ""),
  size: 1,
  modifiedMs: 1,
});

describe("journal entries", () => {
  it("keeps daily notes only, newest first", () => {
    const list = dailyEntries([
      note("2026-12-17.md"),
      note("Plan.md"),
      note("Days/2026-12-18.md"),
      note("2026-1-1.md"),
    ]);
    expect(list.map((e) => e.name)).toEqual(["2026-12-18", "2026-12-17"]);
    expect(list[0].date.getDate()).toBe(18);
  });
  it("steps between days across months and years", () => {
    expect(shiftDay("2026-12-31", 1)).toBe("2027-01-01");
    expect(shiftDay("2026-03-01", -1)).toBe("2026-02-28");
    expect(shiftDay("Plan", 1)).toBeNull();
    expect(dayName(new Date(2026, 0, 5))).toBe("2026-01-05");
  });
  it("finds the same day in past months and years", () => {
    const list = dailyEntries(
      ["2026-12-18.md", "2026-11-18.md", "2025-12-18.md", "2024-06-18.md", "2026-11-17.md"].map(
        note,
      ),
    );
    const found = onThisDay(list, new Date(2026, 11, 18));
    expect(found.map((e) => [e.name, e.ago])).toEqual([
      ["2026-11-18", "1 month ago"],
      ["2025-12-18", "1 year ago"],
      ["2024-06-18", "30 months ago"],
    ]);
  });
  it("previews text without frontmatter", () => {
    const dates = "---\r\ncreated: 2026-12-28T14:03:00\r\nupdated: 2026-12-28T14:03:00\r\n---\r\n";
    expect(preview(dates)).toBe("");
    expect(preview(`\ufeff${dates}Tea`)).toBe("Tea");
    expect(preview("---\nmood: good\n---\nHad  coffee\nwith Ana")).toBe("Had coffee with Ana");
    expect(preview("x".repeat(300)).length).toBe(280);
  });
});
