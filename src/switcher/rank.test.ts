import { describe, expect, it } from "vitest";
import { rank } from "./rank";

const names = ["FoxNotes roadmap", "Tauri notes", "Sync ideas", "2026-12-16", "Inbox"];
const top = (q: string) => rank(names, q).map((i) => names[i]);

describe("quick switcher ranking", () => {
  it("keeps the given order for an empty query", () => {
    expect(top("")).toEqual(names);
  });
  it("finds by part of a word, any case", () => {
    expect(top("road")[0]).toBe("FoxNotes roadmap");
    expect(top("TAURI")[0]).toBe("Tauri notes");
  });
  it("forgives a typo and words out of order", () => {
    expect(top("roadmpa")).toContain("FoxNotes roadmap");
    expect(top("notes tauri")[0]).toBe("Tauri notes");
  });
  it("returns nothing for no match", () => {
    expect(top("zzzz")).toEqual([]);
  });
});
