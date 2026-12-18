import { describe, expect, it } from "vitest";
import { columns, coverPath, fromBase, groupRows, type Row, sortRows, toBase } from "./rows";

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

  it("reads back the view it writes, and Obsidian's note. prefix", () => {
    const view = { cols: ["pages", 'say "hi"'], sort: { key: "pages", ascending: false } };
    expect(fromBase(toBase("Books", view.cols, view.sort))).toEqual(view);
    const obsidian =
      'filters:\n  and:\n    - file.hasTag("book")\nviews:\n  - type: table\n    name: All\n    order:\n      - file.name\n      - note.status\n  - type: cards\n    order:\n      - other\n';
    expect(fromBase(obsidian)).toEqual({ cols: ["status"], sort: { key: "", ascending: true } });
  });

  it("groups rows into board columns, no value last", () => {
    const groups = groupRows(rows, "status").map(([v, r]) => [v, r.map((x) => x.path)]);
    expect(groups).toEqual([
      ["done", ["a.md"]],
      ["draft", ["b.md"]],
      ["", ["c.md"]],
    ]);
  });

  it("finds a cover image beside the note or from the vault root, never online", () => {
    expect(coverPath("Books/Dune.md", "[[dune.jpg]]")).toBe("Books/dune.jpg");
    expect(coverPath("Dune.md", "![[covers/dune.jpg|200]]")).toBe("covers/dune.jpg");
    expect(coverPath("Books/Dune.md", "img/dune.png")).toBe("img/dune.png");
    expect(coverPath("Dune.md", "https://example.com/a.png")).toBeNull();
    expect(coverPath("Dune.md", undefined)).toBeNull();
  });
});
