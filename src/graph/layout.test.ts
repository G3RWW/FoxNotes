import { describe, expect, it } from "vitest";
import { layout } from "./layout";

const dist = (a: { x: number; y: number }, b: { x: number; y: number }) =>
  Math.hypot(a.x - b.x, a.y - b.y);

describe("graph layout", () => {
  it("puts linked notes closer than unlinked ones, the same way every time", () => {
    const paths = ["a.md", "b.md", "c.md", "d.md"];
    const edges: [string, string][] = [["a.md", "b.md"]];
    const [a, b, c] = layout(paths, edges);
    if (!a || !b || !c) throw new Error("missing nodes");
    expect(dist(a, b)).toBeLessThan(dist(a, c));
    expect(layout(paths, edges)).toEqual(layout(paths, edges));
  });
});
