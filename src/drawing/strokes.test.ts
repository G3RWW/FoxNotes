import { describe, expect, it } from "vitest";
import { accepts, widthAt } from "./strokes";

describe("drawing strokes", () => {
  it("follows pen pressure, keeps a mouse near the set size, and can ignore pressure", () => {
    expect(widthAt(1, 8, true)).toBe(16);
    expect(widthAt(0.5, 8, true)).toBe(8);
    expect(widthAt(0, 8, true)).toBe(0.5);
    expect(widthAt(0.1, 8, false)).toBe(8);
  });

  it("ignores finger touches only while the pen is down", () => {
    expect(accepts("touch", true)).toBe(false);
    expect(accepts("touch", false)).toBe(true);
    expect(accepts("pen", true)).toBe(true);
  });
});
