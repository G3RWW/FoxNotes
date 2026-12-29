import { describe, expect, it } from "vitest";
import { accepts, drawingName, INKS, isOwnName, toDrawing, widthAt } from "./strokes";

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

  it("knows its own names, in any folder", () => {
    const own = `${drawingName(new Date(2026, 11, 8, 9, 5, 3))}.psd`;
    expect(isOwnName(own)).toBe(true);
    expect(isOwnName(`Art/Žiema/${own}`)).toBe(true);
    for (const name of ["Logo.psd", "Drawing 1.psd", `x ${own}`, `${own}.psd`, own.toUpperCase()]) {
      expect(isOwnName(name), name).toBe(false);
    }
  });

  it("finds the pointer in the drawing's own pixels, however small it is shown", () => {
    const size = { width: 2000, height: 1000 };
    const at = (clientX: number, clientY: number, width: number) =>
      toDrawing({ clientX, clientY }, { left: 100, top: 50, width, height: width / 2 }, size);
    expect(at(600, 300, 1000)).toEqual({ x: 1000, y: 500 });
    expect(at(350, 175, 500)).toEqual({ x: 1000, y: 500 });
    expect(at(100, 50, 333)).toEqual({ x: 0, y: 0 });
  });

  it("offers the theme ink plus fixed six-digit colours", () => {
    expect(INKS[0]).toEqual(["Theme", ""]);
    for (const [, color] of INKS.slice(1)) expect(color).toMatch(/^#[0-9A-F]{6}$/);
  });
});
