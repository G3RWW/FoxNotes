import { describe, expect, it } from "vitest";
import type { OldDatesPreview } from "../vault";
import { addedLines, addedText, previewLines, removedLines, toAdd } from "./oldDates";

const none = { count: 0, paths: [] };
const preview = (found: Partial<OldDatesPreview>): OldDatesPreview => ({
  both: 0,
  edited: 0,
  created: 0,
  have: 0,
  templates: 0,
  left: none,
  ...found,
});

describe("adding dates to old notes", () => {
  it("says what each note gets", () => {
    const found = preview({
      both: 130,
      edited: 11,
      created: 1,
      have: 1,
      left: { count: 7, paths: ["a.md", "in/b.MD", "c.md", "d.md", "e.md"] },
    });
    expect(toAdd(found)).toBe(142);
    expect(previewLines(found)).toEqual([
      "130 notes get both dates.",
      "11 notes get only the edited date.",
      "1 note gets only the created date.",
      "1 note already has dates.",
      "7 notes are left alone, because the top of the note is unclear or the file can't be read or written: a, in/b, c, d, e and 2 more.",
    ]);
  });
  it("says that templates get none", () => {
    expect(previewLines(preview({ both: 1, templates: 1 }))).toEqual([
      "1 note gets both dates.",
      "1 note in a templates folder is left alone, so that new notes don't copy the dates.",
    ]);
  });
  it("says so when there is nothing to do", () => {
    expect(previewLines(preview({}))).toEqual(["There are no dates to add."]);
    const found = preview({ have: 3, left: { count: 1, paths: ["a.md"] } });
    expect(toAdd(found)).toBe(0);
    expect(previewLines(found)).toEqual([
      "There are no dates to add.",
      "3 notes already have dates.",
      "1 note is left alone, because the top of the note is unclear or the file can't be read or written: a.",
    ]);
  });
  it("says what was added", () => {
    expect(addedText(142)).toBe("Dates added to 142 notes.");
    expect(addedText(1)).toBe("Dates added to 1 note.");
    expect(addedLines({ added: 2, failed: none })).toEqual([]);
    expect(addedLines({ added: 0, failed: { count: 1, paths: ["a.md"] } })).toEqual([
      "No dates were added.",
      "1 note couldn't be read or written: a.",
    ]);
  });
  it("says what was removed", () => {
    expect(removedLines({ removed: 140, changed: 2, failed: none })).toEqual([
      "Dates removed from 140 notes. 2 were changed since and were left as they are.",
    ]);
    expect(removedLines({ removed: 1, changed: 1, failed: none })).toEqual([
      "Dates removed from 1 note. 1 was changed since and was left as it is.",
    ]);
    expect(removedLines({ removed: 0, changed: 0, failed: { count: 1, paths: ["a.md"] } })).toEqual(
      [
        "Dates removed from 0 notes.",
        "1 note couldn't be read or written: a. Press Undo to try again.",
      ],
    );
  });
});
