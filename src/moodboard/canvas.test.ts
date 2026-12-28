import { describe, expect, it } from "vitest";
import {
  bounds,
  type CanvasNode,
  newId,
  parseCanvas,
  pictureName,
  resetRotation,
  rotate,
  rotation,
  scale,
  toCanvasText,
} from "./canvas";

const card = (width = 200, height = 100): CanvasNode => ({
  id: "a",
  type: "text",
  x: 0,
  y: 0,
  width,
  height,
});

describe("JSON Canvas", () => {
  it("round-trips a board and keeps keys FoxNotes does not know", () => {
    const text = toCanvasText({
      nodes: [
        {
          id: "a",
          type: "file",
          file: "pic.png",
          x: 0,
          y: 0,
          width: 200,
          height: 100,
          "x-rotate": 15,
        },
      ],
      edges: [{ id: "e", fromNode: "a", toNode: "a", fromSide: "left" }],
      metadata: { v: 1 },
    });
    const board = parseCanvas(text);
    expect(board.nodes[0]?.["x-rotate"]).toBe(15);
    expect(board.edges[0]?.fromSide).toBe("left");
    expect(toCanvasText(board)).toBe(text);
  });

  it("treats an empty file as an empty board and refuses broken ones", () => {
    expect(parseCanvas("")).toEqual({ nodes: [], edges: [] });
    expect(() => parseCanvas("[]")).toThrow();
    expect(() => parseCanvas('{"nodes":[{"id":"a","type":"text"}]}')).toThrow();
  });

  it("makes 16-character hex ids", () => {
    expect(newId()).toMatch(/^[0-9a-f]{16}$/);
  });

  it("names pictures in plain ASCII and refuses other files", () => {
    expect(pictureName("Sky 1.PNG")).toEqual(["Sky 1", "png"]);
    expect(pictureName("Žolė (copy).jpeg")).toEqual(["ol- -copy", "jpeg"]);
    expect(pictureName("ė.webp")).toEqual(["Picture", "webp"]);
    expect(pictureName("notes.md")).toBeNull();
  });
});

describe("card scale and rotation", () => {
  it("keeps the angle in (-180, 180] and drops the key at 0", () => {
    const n = card();
    rotate(n, 195);
    expect(n["foxnotes-rotation"]).toBe(-165);
    rotate(n, -15);
    expect(rotation(n)).toBe(180);
    rotate(n, 180);
    expect("foxnotes-rotation" in n).toBe(false);
    rotate(n, 15);
    resetRotation(n);
    expect("foxnotes-rotation" in n).toBe(false);
  });

  it("reads a broken angle as 0", () => {
    for (const v of ["15", Number.NaN, Number.POSITIVE_INFINITY, null])
      expect(rotation({ ...card(), "foxnotes-rotation": v })).toBe(0);
  });

  it("scales about the centre and keeps the shape", () => {
    const n = card();
    scale(n, 1.1);
    expect(n).toMatchObject({ x: -10, y: -5, width: 220, height: 110 });
  });

  it("stops at the size limits without going the other way", () => {
    const small = card();
    scale(small, 0.1);
    expect(small).toMatchObject({ width: 80, height: 40 });
    const big = card();
    scale(big, 100);
    expect(big).toMatchObject({ width: 4000, height: 2000 });
    const tiny = card(60, 20);
    scale(tiny, 0.5);
    expect(tiny).toMatchObject({ width: 60, height: 20 });
    const huge = card(5000, 100);
    scale(huge, 1.1);
    expect(huge).toMatchObject({ width: 5000, height: 100 });
  });

  it("boxes a rotated card", () => {
    const n = card();
    rotate(n, 90);
    const b = bounds(n);
    expect([b.x, b.y, b.width, b.height].map(Math.round)).toEqual([50, -50, 100, 200]);
  });
});
