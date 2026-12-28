import { describe, expect, it } from "vitest";
import { linkAt, resolveLink } from "./links";

describe("wikilinks in the editor", () => {
  const line = "see [[Tauri notes|stack]] and [[Plan#Goals]] here";
  it("finds the link under the cursor, without alias or heading", () => {
    expect(linkAt(line, 8)).toBe("Tauri notes");
    expect(linkAt(line, 35)).toBe("Plan");
  });
  it("finds a link in a table, where the bar is escaped", () => {
    expect(linkAt("| [[Plan\\|the plan]] |", 6)).toBe("Plan");
  });
  it("finds nothing outside a link", () => {
    expect(linkAt(line, 1)).toBeNull();
    expect(linkAt(line, line.length - 1)).toBeNull();
    expect(linkAt("[[unclosed", 4)).toBeNull();
  });
  it("resolves by the last part of the name, any case", () => {
    const notes = [{ name: "Plan" }, { name: "Tauri notes" }];
    expect(resolveLink(notes, "projects/plan")).toBe(notes[0]);
    expect(resolveLink(notes, "Missing")).toBeUndefined();
  });
});
