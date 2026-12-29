import { describe, expect, it } from "vitest";
import { countLinks, countWords } from "./noteCounts";

describe("counting a note", () => {
  it("counts words as they are read", () => {
    expect(countWords("")).toBe(0);
    expect(countWords("# Ąžuolas and a fox\n\n- [ ] don't stop, 3.14 🦊 ---")).toBe(7);
    expect(countWords("[[Plans/Winter|cold days]] [the site](https://a.example/b) [[One]]")).toBe(
      5,
    );
  });

  it("counts links to notes only", () => {
    expect(countLinks("[[One]] [[Two|2]] ![[Three#Part]] [[v1.2 plan]]")).toBe(4);
    expect(countLinks('[a](Note.md) [b](<My note.md#x>) [c](dir/Note%202.MD "t")')).toBe(3);
    expect(countLinks("[[#Part]] [[pic.png]] [x](https://a.example/x.md) [y](a.pdf) [[")).toBe(0);
    expect(countLinks("`[[a]]`\n```\n[[b]]\n```\n[[c]]\n~~~\n[[d]]")).toBe(1);
  });
});
