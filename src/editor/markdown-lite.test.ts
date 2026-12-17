import { describe, expect, it } from "vitest";
import { markdownLanguage } from "./markdown-lite";

describe("markdown-lite", () => {
  it("parses GFM task lists and tables", () => {
    const tree = markdownLanguage.parser.parse("- [x] done\n\n| a | b |\n| - | - |\n| 1 | 2 |\n");
    const names = new Set<string>();
    tree.iterate({ enter: (n) => void names.add(n.name) });
    expect(names.has("Task")).toBe(true);
    expect(names.has("Table")).toBe(true);
  });
});
