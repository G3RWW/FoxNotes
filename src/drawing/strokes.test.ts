import { describe, expect, it } from "vitest";
import { accepts, drawingName, INKS, widthAt } from "./strokes";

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

  it("names a new drawing by date and time in plain ASCII", () => {
    expect(drawingName(new Date(2026, 11, 8, 9, 5, 3))).toBe("Drawing 2026-12-08 090503");
  });

  it("offers the theme ink plus fixed six-digit colours", () => {
    expect(INKS[0]).toEqual(["Theme", ""]);
    for (const [, color] of INKS.slice(1)) expect(color).toMatch(/^#[0-9A-F]{6}$/);
  });
});
