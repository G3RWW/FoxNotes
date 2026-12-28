import { describe, expect, it } from "vitest";
import { findNote } from "./notes";

const note = (path: string) => ({
  path,
  name: (path.split("/").pop() ?? "").replace(/\.md$/i, ""),
  size: 0,
  modifiedMs: 0,
});
const notes = ["Plan.md", "Work/Plan.md", "Work/Roadmap.md", "Home/Roadmap.md", "Ideas/Fox.md"].map(
  note,
);
const paths = (text: string) => findNote(notes, text).map((n) => n.path);

describe("findNote", () => {
  it("finds a note by its path or name, ignoring case", () => {
    expect(paths("work/ROADMAP.md")).toEqual(["Work/Roadmap.md"]);
    expect(paths(" fox ")).toEqual(["Ideas/Fox.md"]);
  });
  it("prefers an exact path over a shared name", () => {
    expect(paths("plan.md")).toEqual(["Plan.md"]);
  });
  it("returns every note that shares a name, and none for unknown or empty text", () => {
    expect(paths("roadmap")).toEqual(["Work/Roadmap.md", "Home/Roadmap.md"]);
    expect(paths("Wolf")).toEqual([]);
    expect(paths("")).toEqual([]);
  });
});
