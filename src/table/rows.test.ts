import { describe, expect, it } from "vitest";
import { columns, type Row, sortRows } from "./rows";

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
});
