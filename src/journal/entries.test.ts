import { describe, expect, it } from "vitest";
import { dailyEntries, preview } from "./entries";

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
  it("previews text without frontmatter", () => {
    expect(preview("---\nmood: good\n---\nHad  coffee\nwith Ana")).toBe("Had coffee with Ana");
    expect(preview("x".repeat(300)).length).toBe(280);
  });
});
