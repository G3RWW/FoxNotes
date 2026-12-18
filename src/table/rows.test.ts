import { describe, expect, it } from "vitest";
import { columns, type Row, sortRows, toBase } from "./rows";

const rows: Row[] = [
  { path: "b.md", props: { status: "draft", pages: "10" } },
  { path: "a.md", props: { status: "done", pages: "9" } },
  { path: "c.md", props: {} },
];

describe("table rows", () => {
  it("lists the most used properties first", () => {
    expect(columns([...rows, { path: "d.md", props: { pages: "1", author: "x" } }])).toEqual([
      "pages",
      "status",
      "author",
    ]);
  });

  it("sorts by a column with numbers as numbers and empty values last", () => {
    expect(sortRows(rows, "pages", true).map((r) => r.path)).toEqual(["a.md", "b.md", "c.md"]);
    expect(sortRows(rows, "pages", false).map((r) => r.path)).toEqual(["b.md", "a.md", "c.md"]);
    expect(sortRows(rows, "", true).map((r) => r.path)).toEqual(["a.md", "b.md", "c.md"]);
  });

  it("writes a Bases table view with columns and sort", () => {
    expect(toBase("Books", ["pages", 'say "hi"'], { key: "pages", ascending: false })).toBe(
      'views:\n  - type: table\n    name: "Books"\n    order:\n      - file.name\n      - "pages"\n      - "say \\"hi\\""\n    sort:\n      - property: "pages"\n        direction: DESC\n',
    );
    expect(toBase("All", [], { key: "", ascending: true })).not.toContain("sort:");
  });
});
