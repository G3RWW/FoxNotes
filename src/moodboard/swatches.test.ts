import { describe, expect, it } from "vitest";
import { inkOn, palette, swatchColour } from "./swatches";

const picture = (...runs: [number, number, number, number, number?][]) =>
  new Uint8ClampedArray(
    runs.flatMap(([n, r, g, b, a = 255]) => Array.from({ length: n }, () => [r, g, b, a]).flat()),
  );

describe("palette", () => {
  it("returns the biggest colours first, uppercase", () => {
    const p = picture([1, 0, 0, 255], [3, 181, 89, 61]);
    expect(palette([p])).toEqual(["#B5593D", "#0000FF"]);
  });
  it("averages a group and skips colours close to a picked one", () => {
    expect(palette([picture([1, 16, 16, 16], [1, 18, 18, 18])])).toEqual(["#111111"]);
    expect(palette([picture([3, 100, 100, 100], [2, 120, 100, 100])])).toEqual(["#646464"]);
  });
  it("drops slivers such as blurred edges", () => {
    expect(palette([picture([100, 255, 0, 0], [2, 0, 0, 255])])).toEqual(["#FF0000"]);
    expect(palette([picture([100, 255, 0, 0], [5, 0, 0, 255])])).toEqual(["#FF0000", "#0000FF"]);
  });
  it("weighs every picture equally", () => {
    const big = picture([100, 255, 0, 0]);
    const small = picture([1, 0, 255, 0]);
    const other = picture([1, 0, 255, 0]);
    expect(palette([big, small, other])).toEqual(["#00FF00", "#FF0000"]);
  });
  it("ignores see-through pixels and limits the count", () => {
    expect(palette([picture([5, 255, 0, 0, 127])])).toEqual([]);
    expect(palette([])).toEqual([]);
    const p = picture([2, 255, 0, 0], [1, 0, 0, 255]);
    expect(palette([p], 1)).toEqual(["#FF0000"]);
  });
});

describe("inkOn", () => {
  it("picks the ink with more contrast", () => {
    expect(inkOn("#FFFFFF")).toBe("#000000");
    expect(inkOn("#000000")).toBe("#FFFFFF");
    expect(inkOn("#ffff00")).toBe("#000000");
    expect(inkOn("#0000FF")).toBe("#FFFFFF");
  });
});

describe("swatchColour", () => {
  it("accepts only a text card holding its own hex colour", () => {
    expect(swatchColour({ type: "text", text: "#b5593d", color: "#B5593D" })).toBe("#B5593D");
    expect(swatchColour({ type: "text", text: "clay", color: "#B5593D" })).toBeNull();
    expect(swatchColour({ type: "text", text: "1", color: "1" })).toBeNull();
    expect(swatchColour({ type: "file", text: "#B5593D", color: "#B5593D" })).toBeNull();
  });
});
